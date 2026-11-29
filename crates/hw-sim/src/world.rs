// SPDX-License-Identifier: Apache-2.0

//! The in-memory network of one sequencer and one participant per party, all built
//! from one seed.

use crate::faults::{Fault, FeedHold, Held, LinkControl, SharedControl};
use crate::rng::SimRng;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::Applier;
use hw_participant::{Entropy, InMemoryLink, NodeError, Participant, SequencerLink};
use hw_sequencer::log::{BatchLog, read_batches};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::batch::Batch;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::records::Envelope;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Record time the world's clock starts at, in microseconds (2025-12-01, UTC).
pub const START_MICROS: u64 = 1_764_612_000_000_000;
/// Microseconds per millisecond.
const MICROS_PER_MS: u64 = 1_000;
/// The first stream a restarted participant draws its fresh entropy from.
const RESTART_STREAM_BASE: u64 = 2_000_000;
/// The stream the world's own keys come from.
const WORLD_STREAM: u64 = 0;
/// Participant `i` draws from stream `NODE_STREAM_BASE + i`.
pub const NODE_STREAM_BASE: u64 = 1;

/// A participant's link to the sequencer. It passes traffic through unless its
/// control says otherwise: that is how the network faults are carried out.
pub struct SimLink {
    inner: InMemoryLink,
    control: SharedControl,
}

impl SimLink {
    pub fn new(inner: InMemoryLink, control: SharedControl) -> SimLink {
        SimLink { inner, control }
    }

    fn locked(&self) -> Result<std::sync::MutexGuard<'_, LinkControl>, String> {
        self.control
            .lock()
            .map_err(|_| "link control poisoned".to_string())
    }
}

impl SequencerLink for SimLink {
    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        self.inner.genesis()
    }

    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        let fault = {
            let mut c = self.locked()?;
            if c.gate { c.armed.pop_front() } else { None }
        };
        let Some(fault) = fault else {
            return self.inner.submit(body, sealed);
        };
        let mut c = self.locked()?;
        c.applied.push(fault);
        match fault {
            Fault::Drop => Ok([0; 16]),
            Fault::Duplicate => {
                drop(c);
                let first = self.inner.submit(body, sealed)?;
                // The second delivery may be refused outright; that is the point.
                let _ = self.inner.submit(body, sealed);
                Ok(first)
            }
            Fault::HoldLate { steps } => {
                let release_at = c.step.saturating_add(steps);
                c.held.push(Held {
                    release_at,
                    body: body.to_vec(),
                    sealed,
                });
                Ok([0; 16])
            }
            // Not link faults: they are never armed here.
            Fault::FeedDelay { .. } | Fault::RestartParticipant | Fault::RestartSequencer => {
                drop(c);
                self.inner.submit(body, sealed)
            }
        }
    }

    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<Batch>, String> {
        let all = self.inner.batches(from, wait_ms)?;
        Ok(self.locked()?.filter_feed(all))
    }
}

pub struct World {
    config: Config,
    clock: Arc<TestClock>,
    seq: Arc<Mutex<Sequencer>>,
    log: BatchLog,
    log_path: PathBuf,
    nodes: Vec<Participant>,
    controls: Vec<SharedControl>,
    governance: Vec<KeyPair>,
    genesis: Genesis,
    seed: u64,
    ordering_seed: [u8; 32],
    seal_seed: [u8; 96],
    applier: Arc<dyn Applier>,
    dir: PathBuf,
    restarts: u64,
}

fn node_error(e: NodeError) -> String {
    e.to_string()
}

impl World {
    /// Build a world from `seed`: the ordering, seal and governance keys, the genesis,
    /// a clock, a sequencer that logs every batch under `dir/sequencer`, and
    /// `parties` participants with data directories `dir/p<i>`. The world runs its own
    /// copy of `config` with `ML-DSA-65` roots, because SLH-DSA is too slow to simulate.
    pub fn new(
        seed: u64,
        config: Config,
        parties: usize,
        applier: Arc<dyn Applier>,
        dir: &Path,
    ) -> Result<World, String> {
        let mut config = config;
        config.algs.root = AlgId::MlDsa65.name().to_string();

        let mut keys = SimRng::new(seed, WORLD_STREAM);
        let mut ordering_seed = [0u8; 32];
        keys.fill(&mut ordering_seed);
        let attestor = MlDsa65Attestor::from_seed(&ordering_seed);
        let mut seal_seed = [0u8; 96];
        keys.fill(&mut seal_seed);
        let seal_keys = seal().keygen(&seal_seed);
        let applier_kept = applier.clone();
        let scheme = root_scheme(AlgId::MlDsa65).ok_or("no ML-DSA-65 scheme")?;
        let mut governance = Vec::new();
        for _ in 0..config.governance.members {
            let mut member_seed = vec![0u8; scheme.seed_len()];
            keys.fill(&mut member_seed);
            governance.push(
                scheme
                    .keygen(&member_seed)
                    .ok_or("governance keygen failed")?,
            );
        }
        let genesis = make_genesis(
            &config,
            &attestor.public_key(),
            &seal_keys,
            governance.iter().map(|k| k.pk.clone()).collect(),
            START_MICROS,
        );
        let clock = Arc::new(TestClock::new(START_MICROS));
        let seq = Arc::new(Mutex::new(Sequencer::with_applier(
            genesis.clone(),
            config.clone(),
            Box::new(MlDsa65Attestor::from_seed(&ordering_seed)),
            seal_keys,
            clock.clone(),
            applier.clone(),
        )));
        let log_dir = dir.join("sequencer");
        std::fs::create_dir_all(&log_dir)
            .map_err(|e| format!("create {}: {e}", log_dir.display()))?;
        let log_path = log_dir.join("batches.log");
        let log = BatchLog::open(&log_path)?;

        let mut nodes = Vec::new();
        let mut controls = Vec::new();
        for i in 0..parties {
            let mut rng = SimRng::new(seed, NODE_STREAM_BASE + i as u64);
            let entropy: Entropy = Box::new(move |buf: &mut [u8]| rng.fill(buf));
            let control: SharedControl = Arc::new(Mutex::new(LinkControl::default()));
            controls.push(control.clone());
            let node = Participant::with_applier(
                Box::new(SimLink::new(InMemoryLink::new(seq.clone()), control)),
                config.clone(),
                Some(dir.join(format!("p{i}"))),
                clock.clone(),
                entropy,
                applier.clone(),
            )
            .map_err(node_error)?;
            nodes.push(node);
        }
        Ok(World {
            config,
            clock,
            seq,
            log,
            log_path,
            nodes,
            controls,
            governance,
            genesis,
            seed,
            ordering_seed,
            seal_seed,
            applier: applier_kept,
            dir: dir.to_path_buf(),
            restarts: 0,
        })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn genesis(&self) -> &Genesis {
        &self.genesis
    }

    /// The sequencer's batch log on disk.
    pub fn log_path(&self) -> &Path {
        &self.log_path
    }

    /// The sequencer orders what is queued; the batch, if any, is logged.
    pub fn tick(&mut self) -> Result<Option<Batch>, String> {
        let batch = self
            .seq
            .lock()
            .map_err(|_| "sequencer lock poisoned".to_string())?
            .tick();
        if let Some(b) = &batch {
            self.log.append(b)?;
        }
        Ok(batch)
    }

    /// Participant `i` fetches and replays what the sequencer has ordered.
    pub fn sync(&mut self, i: usize) -> Result<usize, NodeError> {
        self.nodes[i].sync(0)
    }

    pub fn sync_all(&mut self) -> Result<(), NodeError> {
        for node in &mut self.nodes {
            node.sync(0)?;
        }
        Ok(())
    }

    /// Let `ms` milliseconds of simulated time pass.
    pub fn advance_ms(&mut self, ms: u64) {
        self.clock.advance(ms.saturating_mul(MICROS_PER_MS));
    }

    pub fn node(&mut self, i: usize) -> &mut Participant {
        &mut self.nodes[i]
    }

    fn control(&self, i: usize) -> Result<std::sync::MutexGuard<'_, LinkControl>, String> {
        self.controls
            .get(i)
            .ok_or_else(|| format!("no participant {i}"))?
            .lock()
            .map_err(|_| "link control poisoned".to_string())
    }

    /// Open or close the gate of participant `i`'s link: faults apply only while open.
    pub fn set_gate(&self, i: usize, open: bool) -> Result<(), String> {
        self.control(i)?.gate = open;
        Ok(())
    }

    /// Queue a link fault for participant `i`'s next gated submission, or start a feed
    /// delay at once. The restart faults are the runner's business.
    pub fn inject(&self, i: usize, fault: Fault) -> Result<(), String> {
        match fault {
            Fault::Drop | Fault::Duplicate | Fault::HoldLate { .. } => {
                self.control(i)?.armed.push_back(fault);
            }
            Fault::FeedDelay { batches } => {
                let head = self.batches().len() as u64;
                self.control(i)?.feed_hold = Some(FeedHold {
                    visible: head,
                    until_head: head.saturating_add(batches),
                });
                self.control(i)?.applied.push(fault);
            }
            Fault::RestartParticipant | Fault::RestartSequencer => {}
        }
        Ok(())
    }

    /// The faults participant `i`'s link has carried out since the last call.
    pub fn take_applied(&self, i: usize) -> Result<Vec<Fault>, String> {
        Ok(std::mem::take(&mut self.control(i)?.applied))
    }

    /// Deliver every held submission due at `step` (all of them when `all`), to the
    /// sequencer, as if the network had finally brought them. A refusal is normal.
    pub fn release_due(&self, step: u64, all: bool) -> Result<usize, String> {
        let mut sent = 0;
        for i in 0..self.controls.len() {
            let due: Vec<Held> = {
                let mut c = self.control(i)?;
                c.step = step;
                let (due, keep): (Vec<Held>, Vec<Held>) = std::mem::take(&mut c.held)
                    .into_iter()
                    .partition(|h| all || h.release_at <= step);
                c.held = keep;
                due
            };
            let mut link = InMemoryLink::new(self.seq.clone());
            for h in due {
                let _ = link.submit(&h.body, h.sealed);
                sent += 1;
            }
        }
        Ok(sent)
    }

    /// Discard participant `i`'s memory and build a new one on the same data directory,
    /// with the same link control, the same applier and a fresh entropy stream. It replays
    /// its own `batches.log`; whatever it had in flight is gone.
    pub fn restart_participant(&mut self, i: usize) -> Result<(), String> {
        let control = self
            .controls
            .get(i)
            .ok_or_else(|| format!("no participant {i}"))?
            .clone();
        self.restarts += 1;
        let mut rng = SimRng::new(self.seed, RESTART_STREAM_BASE + self.restarts);
        let entropy: Entropy = Box::new(move |buf: &mut [u8]| rng.fill(buf));
        let node = Participant::with_applier(
            Box::new(SimLink::new(InMemoryLink::new(self.seq.clone()), control)),
            self.config.clone(),
            Some(self.dir.join(format!("p{i}"))),
            self.clock.clone(),
            entropy,
            self.applier.clone(),
        )
        .map_err(node_error)?;
        self.nodes[i] = node;
        Ok(())
    }

    /// The envelopes waiting in the sequencer's queue.
    pub fn queued(&self) -> Vec<Envelope> {
        self.seq
            .lock()
            .map(|s| s.queue_snapshot())
            .unwrap_or_default()
    }

    /// Rebuild the sequencer from its batch log, with the same keys and applier. Its queue
    /// is lost; the number of envelopes that were in it is returned.
    pub fn restart_sequencer(&mut self) -> Result<usize, String> {
        let batches = read_batches(&self.log_path)?;
        let attestor = MlDsa65Attestor::from_seed(&self.ordering_seed);
        let restored = Sequencer::restore_with_applier(
            self.genesis.clone(),
            self.config.clone(),
            Box::new(attestor),
            seal().keygen(&self.seal_seed),
            self.clock.clone(),
            batches,
            self.applier.clone(),
        )?;
        let mut guard = self
            .seq
            .lock()
            .map_err(|_| "sequencer lock poisoned".to_string())?;
        let lost = guard.queue_snapshot().len();
        *guard = restored;
        Ok(lost)
    }

    /// Whether participant `i`'s feed is being withheld right now.
    pub fn feed_held(&self, i: usize) -> bool {
        self.control(i)
            .map(|c| c.feed_hold.is_some())
            .unwrap_or(false)
    }

    /// Whether any participant's feed is still withheld or any submission still held.
    pub fn faults_pending(&self) -> bool {
        self.controls.iter().any(|c| {
            c.lock()
                .map(|c| c.feed_hold.is_some() || !c.held.is_empty())
                .unwrap_or(false)
        })
    }

    pub fn parties(&self) -> usize {
        self.nodes.len()
    }

    pub fn sequencer(&self) -> &Arc<Mutex<Sequencer>> {
        &self.seq
    }

    /// Every batch the sequencer has built, in order.
    pub fn batches(&self) -> Vec<Batch> {
        self.seq
            .lock()
            .map(|s| s.batches_from(1))
            .unwrap_or_default()
    }

    /// The governance members' keys, whose public halves are in the genesis.
    pub fn governance(&self) -> &[KeyPair] {
        &self.governance
    }
}
