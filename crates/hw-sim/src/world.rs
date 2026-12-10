// SPDX-License-Identifier: Apache-2.0

//! The in-memory network, all built from one seed: one or more domains, each with its
//! own sequencer, genesis, governance and clock, and a set of nodes each following
//! every domain with one participant per domain over one keystore. The methods without
//! a domain act on the first.

use crate::faults::{Fault, FeedHold, Held, LinkControl, SharedControl};
use crate::rng::SimRng;
use hw_crypto::registry::{attestor, governance_scheme, seal, seal2};
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::Applier;
use hw_ledger::hashes::{batch_hash, genesis_id, leaf_hash};
use hw_ledger::merkle::merkle_root;
use hw_participant::{
    Entropy, InMemoryLink, Keystore, NodeError, NodeParts, Participant, SequencerLink,
};
use hw_sequencer::log::{BatchLog, read_batches};
use hw_sequencer::{Clock, SealKeys, Sequencer, TestClock, make_domain_genesis, make_genesis};
use hw_types::alg::{self, AlgId, Role};
use hw_types::batch::{Batch, BatchHeader, Entry, Evidence};
use hw_types::config::Config;
use hw_types::genesis::{DomainGenesis, SealedForm};
use hw_types::records::Envelope;
use hw_types::reject::Outcome;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Record time the world's clock starts at, in microseconds (2025-12-01, UTC).
pub const START_MICROS: u64 = 1_764_612_000_000_000;
/// Domain `k`'s clock starts `k` of these after the first's, so that any rule comparing
/// two domains' record times would show.
pub const YEAR_MICROS: u64 = 31_536_000_000_000;
/// Added `k` times to a node's or restart's stream for domain `k`.
const DOMAIN_STREAM_STRIDE: u64 = 10_000_000;
/// The keys of domain `k > 0` come from this stream plus `k`.
const DOMAIN_KEYS_STREAM: u64 = 3_000_000;
/// Microseconds per millisecond.
const MICROS_PER_MS: u64 = 1_000;
/// The first stream a restarted participant draws its fresh entropy from.
const RESTART_STREAM_BASE: u64 = 2_000_000;
/// The stream the world's own keys come from.
const WORLD_STREAM: u64 = 0;
/// Participant `i` draws from stream `NODE_STREAM_BASE + i`.
pub const NODE_STREAM_BASE: u64 = 1;
/// The stream a version-2 world's algorithm choices come from: this one for the choice the
/// whole run shares, this one plus `k + 1` for domain `k`.
const ALGS_STREAM: u64 = 4_000_000;
/// Chance, in parts per million, that a version-2 domain takes an optional row.
const OPTIONAL_ROW_PPM: u32 = 500_000;

/// What a version-2 domain of a simulated world accepts. The rules: roots are a non-empty
/// subset of the root rows that are quick to sign, always holding the run's `shared_root`
/// (a party registers with it on every domain); `Chain` lanes any subset of their rows,
/// possibly none; `Static` lanes a non-empty subset of theirs; ordering, governance and
/// sealing either row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimAlgs {
    pub shared_root: AlgId,
    pub roots: Vec<AlgId>,
    pub chains: Vec<AlgId>,
    pub statics: Vec<AlgId>,
    pub ordering: AlgId,
    pub governance: AlgId,
    pub seal: AlgId,
}

/// The rows of one role, in identifier order.
fn rows(role: Role) -> Vec<AlgId> {
    AlgId::ALL
        .into_iter()
        .filter(|a| a.role() == role)
        .collect()
}

/// A non-empty list's member, chosen by `rng`.
fn pick(rng: &mut SimRng, from: &[AlgId]) -> AlgId {
    from[rng.below(from.len() as u64) as usize]
}

/// Each of `from` with an even chance.
fn some_of(rng: &mut SimRng, from: &[AlgId]) -> Vec<AlgId> {
    from.iter()
        .copied()
        .filter(|_| rng.chance_ppm(OPTIONAL_ROW_PPM))
        .collect()
}

/// The algorithm choices of the version-2 world of `seed` with `domains` domains.
pub fn v2_algorithms(seed: u64, domains: usize) -> Vec<SimAlgs> {
    let quick: Vec<AlgId> = rows(Role::Root)
        .into_iter()
        .filter(|a| !a.is_slow_to_sign())
        .collect();
    let shared_root = pick(&mut SimRng::new(seed, ALGS_STREAM), &quick);
    (0..domains.max(1))
        .map(|k| {
            let mut rng = SimRng::new(seed, ALGS_STREAM + 1 + k as u64);
            let roots = quick
                .iter()
                .copied()
                .filter(|a| rng.chance_ppm(OPTIONAL_ROW_PPM) || *a == shared_root)
                .collect();
            let chains = some_of(&mut rng, &rows(Role::ChainLane));
            let mut statics = some_of(&mut rng, &rows(Role::StaticLane));
            if statics.is_empty() {
                statics.push(pick(&mut rng, &rows(Role::StaticLane)));
            }
            SimAlgs {
                shared_root,
                roots,
                chains,
                statics,
                ordering: pick(&mut rng, &rows(Role::Ordering)),
                governance: pick(&mut rng, &rows(Role::Governance)),
                seal: pick(&mut rng, &rows(Role::Seal)),
            }
        })
        .collect()
}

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

    fn genesis_versioned(&mut self) -> Result<(u8, Vec<u8>), String> {
        self.inner.genesis_versioned()
    }

    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        let form = if sealed {
            SealedForm::Sealed
        } else {
            SealedForm::Plain
        };
        self.submit_form(body, form)
    }

    fn submit_form(&mut self, body: &[u8], form: SealedForm) -> Result<[u8; 16], String> {
        let fault = {
            let mut c = self.locked()?;
            if c.gate { c.armed.pop_front() } else { None }
        };
        let Some(fault) = fault else {
            return self.inner.submit_form(body, form);
        };
        let mut c = self.locked()?;
        c.applied.push(fault);
        match fault {
            Fault::Drop => Ok([0; 16]),
            Fault::Duplicate => {
                drop(c);
                let first = self.inner.submit_form(body, form)?;
                // The second delivery may be refused outright; that is the point.
                let _ = self.inner.submit_form(body, form);
                Ok(first)
            }
            Fault::HoldLate { steps } => {
                let release_at = c.step.saturating_add(steps);
                c.held.push(Held {
                    release_at,
                    body: body.to_vec(),
                    form,
                });
                Ok([0; 16])
            }
            // Not link faults: they are never armed here.
            Fault::FeedDelay { .. } | Fault::RestartParticipant | Fault::RestartSequencer => {
                drop(c);
                self.inner.submit_form(body, form)
            }
        }
    }

    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<Batch>, String> {
        let all = self.inner.batches(from, wait_ms)?;
        Ok(self.locked()?.filter_feed(all))
    }
}

/// One domain: its ordering service and what it was built from.
struct DomainWorld {
    clock: Arc<TestClock>,
    seq: Arc<Mutex<Sequencer>>,
    log: BatchLog,
    log_path: PathBuf,
    governance: Vec<KeyPair>,
    genesis: DomainGenesis,
    ordering_alg: AlgId,
    ordering_seed: [u8; 32],
    seal_alg: AlgId,
    seal_seed: Vec<u8>,
    /// What the participants on this domain are configured with.
    participant_config: Config,
}

pub struct World {
    config: Config,
    domains: Vec<DomainWorld>,
    /// `nodes[i][d]` is node `i`'s participant on domain `d`.
    nodes: Vec<Vec<Participant>>,
    controls: Vec<Vec<SharedControl>>,
    seed: u64,
    applier: Arc<dyn Applier>,
    dir: PathBuf,
    restarts: u64,
}

/// The ordering key signer of a domain, from its row and seed.
fn ordering_attestor(row: AlgId, seed: &[u8; 32]) -> Result<Box<dyn Attestor + Send>, String> {
    attestor(row, seed).ok_or_else(|| "no scheme for the ordering row".to_string())
}

/// The sealing keys of a domain of genesis `version` from its seed.
fn seal_keys(version: u8, row: AlgId, seed: &[u8]) -> Result<SealKeys, String> {
    if version == 1 {
        let seed: &[u8; 96] = seed.try_into().map_err(|_| "bad seal seed")?;
        return Ok(SealKeys::V1(seal().keygen(seed)));
    }
    let scheme = seal2(row).ok_or("no scheme for the sealing row")?;
    Ok(SealKeys::V2(
        scheme.keygen(seed).ok_or("sealing keygen failed")?,
    ))
}

/// Rows as the comma-separated list a `genesis.*_algs` key holds.
fn names(rows: &[AlgId]) -> String {
    rows.iter().map(|a| a.name()).collect::<Vec<_>>().join(",")
}

/// The root row the simulation uses: the first version-1 row that is not slow to sign.
fn sim_root_alg() -> AlgId {
    alg::V1_ROOT_ALGS
        .iter()
        .copied()
        .find(|a| !a.is_slow_to_sign())
        .unwrap_or(alg::V1_ROOT_ALGS[0])
}

fn node_error(e: NodeError) -> String {
    e.to_string()
}

/// Build domain `k` of `count`, with a version-2 genesis when `algs` is given. A
/// one-domain world keeps the configured label and log directory; in a larger one domain
/// `k` is `d<k>`.
fn domain(
    seed: u64,
    config: &Config,
    k: usize,
    count: usize,
    algs: Option<&SimAlgs>,
    applier: Arc<dyn Applier>,
    dir: &Path,
) -> Result<DomainWorld, String> {
    let mut participant_config = config.clone();
    let mut config = config.clone();
    if let Some(a) = algs {
        // A participant chooses, by default, among what the domain accepts. A domain
        // that accepts no `Chain` row is never asked for such a lane.
        participant_config.algs.root = a.shared_root.name().to_string();
        participant_config.algs.static_lane = a.statics[0].name().to_string();
        if let Some(chain) = a.chains.first() {
            participant_config.algs.lane = chain.name().to_string();
        }
        config.genesis.version = 2;
        config.algs.ordering = a.ordering.name().to_string();
        config.algs.governance = a.governance.name().to_string();
        config.algs.seal = a.seal.name().to_string();
        config.genesis.root_algs = names(&a.roots);
        config.genesis.chain_algs = names(&a.chains);
        config.genesis.static_algs = names(&a.statics);
    }
    let version = if algs.is_some() { 2 } else { 1 };
    let ordering_alg = algs.map_or(alg::V1_ORDERING, |a| a.ordering);
    let governance_alg = algs.map_or(alg::V1_GOVERNANCE, |a| a.governance);
    let seal_alg = algs.map_or(alg::V1_SEAL, |a| a.seal);
    if count > 1 {
        config.domain.label = format!("d{k}");
    }
    let stream = if k == 0 {
        WORLD_STREAM
    } else {
        DOMAIN_KEYS_STREAM + k as u64
    };
    let mut keys = SimRng::new(seed, stream);
    let mut ordering_seed = [0u8; 32];
    keys.fill(&mut ordering_seed);
    let attestor = ordering_attestor(ordering_alg, &ordering_seed)?;
    let seal_len = match version {
        1 => 96,
        _ => seal2(seal_alg)
            .ok_or("no scheme for the sealing row")?
            .seed_len(),
    };
    let mut seal_seed = vec![0u8; seal_len];
    keys.fill(&mut seal_seed);
    let sealing = seal_keys(version, seal_alg, &seal_seed)?;
    let scheme = governance_scheme(governance_alg).ok_or("no governance scheme")?;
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
    let start = START_MICROS + k as u64 * YEAR_MICROS;
    let members: Vec<Vec<u8>> = governance.iter().map(|k| k.pk.clone()).collect();
    let clock = Arc::new(TestClock::new(start));
    let signer = ordering_attestor(ordering_alg, &ordering_seed)?;
    let (genesis, sequencer) = match sealing {
        SealKeys::V1(v1_keys) => {
            let genesis = make_genesis(&config, &attestor.public_key(), &v1_keys, members, start);
            let sequencer = Sequencer::with_applier(
                genesis.clone(),
                config.clone(),
                signer,
                v1_keys,
                clock.clone(),
                applier,
            );
            (DomainGenesis::V1(genesis), sequencer)
        }
        sealing @ SealKeys::V2(_) => {
            let genesis =
                make_domain_genesis(&config, &attestor.public_key(), &sealing, members, start)?;
            let sequencer = Sequencer::with_domain(
                genesis.clone(),
                config.clone(),
                signer,
                sealing,
                clock.clone(),
                applier,
            )?;
            (genesis, sequencer)
        }
    };
    let seq = Arc::new(Mutex::new(sequencer));
    let log_dir = if k == 0 {
        dir.join("sequencer")
    } else {
        dir.join(format!("sequencer-d{k}"))
    };
    std::fs::create_dir_all(&log_dir).map_err(|e| format!("create {}: {e}", log_dir.display()))?;
    let log_path = log_dir.join("batches.log");
    let log = BatchLog::open(&log_path)?;
    Ok(DomainWorld {
        clock,
        seq,
        log,
        log_path,
        governance,
        genesis,
        ordering_alg,
        ordering_seed,
        seal_alg,
        seal_seed,
        participant_config,
    })
}

impl World {
    /// A one-domain world: see [`World::with_domains`].
    pub fn new(
        seed: u64,
        config: Config,
        parties: usize,
        applier: Arc<dyn Applier>,
        dir: &Path,
    ) -> Result<World, String> {
        World::with_domains(seed, config, parties, 1, applier, dir)
    }

    /// Build a world from `seed`: for each domain the ordering, seal and governance
    /// keys, the genesis, a clock and a sequencer that logs every batch under `dir`;
    /// and `parties` nodes with data directories `dir/p<i>`, each with one participant
    /// per domain over one keystore. The world runs its own copy of `config` with
    /// roots of the first version-1 row that is quick to sign (the hash-based row is too slow to simulate).
    pub fn with_domains(
        seed: u64,
        config: Config,
        parties: usize,
        domains: usize,
        applier: Arc<dyn Applier>,
        dir: &Path,
    ) -> Result<World, String> {
        World::with_version(seed, config, parties, domains, 1, applier, dir)
    }

    /// `with_domains` at a genesis version: 1, or 2 with each domain's algorithms chosen
    /// by `v2_algorithms`. The participants open on a genesis of either version through
    /// the same calls any participant uses.
    pub fn with_version(
        seed: u64,
        config: Config,
        parties: usize,
        domains: usize,
        genesis_version: u8,
        applier: Arc<dyn Applier>,
        dir: &Path,
    ) -> Result<World, String> {
        let mut config = config;
        config.algs.root = sim_root_alg().name().to_string();
        let count = domains.max(1);
        let algs = match genesis_version {
            1 => None,
            2 => Some(v2_algorithms(seed, count)),
            v => return Err(format!("unknown genesis version {v}")),
        };
        let domains = (0..count)
            .map(|k| {
                let algs = algs.as_ref().map(|a| &a[k]);
                domain(seed, &config, k, count, algs, applier.clone(), dir)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut world = World {
            config,
            domains,
            nodes: Vec::new(),
            controls: Vec::new(),
            seed,
            applier,
            dir: dir.to_path_buf(),
            restarts: 0,
        };
        for i in 0..parties {
            let controls: Vec<SharedControl> = (0..count)
                .map(|_| Arc::new(Mutex::new(LinkControl::default())))
                .collect();
            world.controls.push(controls);
            let node = world.open_node(i, NODE_STREAM_BASE + i as u64)?;
            world.nodes.push(node);
        }
        Ok(world)
    }

    /// Node `i`'s participants, one per domain, over the keystore in its data
    /// directory, drawing from `stream` (offset per domain).
    fn open_node(&self, i: usize, stream: u64) -> Result<Vec<Participant>, String> {
        let data = self.dir.join(format!("p{i}"));
        let keystore = Keystore::open(Some(data.join("keystore")))?;
        let mut out = Vec::new();
        for (d, domain) in self.domains.iter().enumerate() {
            let mut rng = SimRng::new(self.seed, stream + d as u64 * DOMAIN_STREAM_STRIDE);
            let entropy: Entropy = Box::new(move |buf: &mut [u8]| rng.fill(buf));
            let domain_dir = if self.domains.len() == 1 {
                data.clone()
            } else {
                data.join(format!("d{d}"))
            };
            let link = SimLink::new(
                InMemoryLink::new(domain.seq.clone()),
                self.controls[i][d].clone(),
            );
            let participant = Participant::open_with_applier(
                Box::new(link),
                domain.participant_config.clone(),
                NodeParts {
                    keystore: keystore.clone(),
                    domain_dir: Some(domain_dir),
                    data_dir: Some(data.clone()),
                },
                domain.clock.clone(),
                entropy,
                self.applier.clone(),
            )
            .map_err(node_error)?;
            out.push(participant);
        }
        Ok(out)
    }

    /// How many domains the world has.
    pub fn domains(&self) -> usize {
        self.domains.len()
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn genesis(&self) -> &DomainGenesis {
        self.genesis_of(0)
    }

    pub fn genesis_of(&self, d: usize) -> &DomainGenesis {
        &self.domains[d].genesis
    }

    /// The first domain's batch log on disk.
    pub fn log_path(&self) -> &Path {
        &self.domains[0].log_path
    }

    /// The sequencer orders what is queued; the batch, if any, is logged.
    pub fn tick(&mut self) -> Result<Option<Batch>, String> {
        self.tick_in(0)
    }

    pub fn tick_in(&mut self, d: usize) -> Result<Option<Batch>, String> {
        let domain = &mut self.domains[d];
        let batch = domain
            .seq
            .lock()
            .map_err(|_| "sequencer lock poisoned".to_string())?
            .tick();
        if let Some(b) = &batch {
            domain.log.append(b)?;
        }
        Ok(batch)
    }

    /// Node `i` fetches and replays what each domain's sequencer has ordered.
    pub fn sync(&mut self, i: usize) -> Result<usize, NodeError> {
        let mut applied = 0;
        for participant in &mut self.nodes[i] {
            applied += participant.sync(0)?;
        }
        Ok(applied)
    }

    pub fn sync_all(&mut self) -> Result<(), NodeError> {
        for i in 0..self.nodes.len() {
            self.sync(i)?;
        }
        Ok(())
    }

    /// Let `ms` milliseconds of simulated time pass on every domain's clock.
    pub fn advance_ms(&mut self, ms: u64) {
        for domain in &self.domains {
            domain.clock.advance(ms.saturating_mul(MICROS_PER_MS));
        }
    }

    pub fn node(&mut self, i: usize) -> &mut Participant {
        self.node_in(i, 0)
    }

    pub fn node_in(&mut self, i: usize, d: usize) -> &mut Participant {
        &mut self.nodes[i][d]
    }

    fn control(
        &self,
        i: usize,
        d: usize,
    ) -> Result<std::sync::MutexGuard<'_, LinkControl>, String> {
        self.controls
            .get(i)
            .and_then(|c| c.get(d))
            .ok_or_else(|| format!("no participant {i} on domain {d}"))?
            .lock()
            .map_err(|_| "link control poisoned".to_string())
    }

    /// Open or close the gate of participant `i`'s link: faults apply only while open.
    pub fn set_gate(&self, i: usize, open: bool) -> Result<(), String> {
        self.set_gate_in(i, 0, open)
    }

    pub fn set_gate_in(&self, i: usize, d: usize, open: bool) -> Result<(), String> {
        self.control(i, d)?.gate = open;
        Ok(())
    }

    /// Queue a link fault for participant `i`'s next gated submission, or start a feed
    /// delay at once. The restart faults are the runner's business.
    pub fn inject(&self, i: usize, fault: Fault) -> Result<(), String> {
        self.inject_in(i, 0, fault)
    }

    pub fn inject_in(&self, i: usize, d: usize, fault: Fault) -> Result<(), String> {
        match fault {
            Fault::Drop | Fault::Duplicate | Fault::HoldLate { .. } => {
                self.control(i, d)?.armed.push_back(fault);
            }
            Fault::FeedDelay { batches } => {
                let head = self.batches_of(d).len() as u64;
                self.control(i, d)?.feed_hold = Some(FeedHold {
                    visible: head,
                    until_head: head.saturating_add(batches),
                });
                self.control(i, d)?.applied.push(fault);
            }
            Fault::RestartParticipant | Fault::RestartSequencer => {}
        }
        Ok(())
    }

    /// The faults participant `i`'s link has carried out since the last call.
    pub fn take_applied(&self, i: usize) -> Result<Vec<Fault>, String> {
        self.take_applied_in(i, 0)
    }

    pub fn take_applied_in(&self, i: usize, d: usize) -> Result<Vec<Fault>, String> {
        Ok(std::mem::take(&mut self.control(i, d)?.applied))
    }

    /// Deliver every held submission due at `step` (all of them when `all`), to the
    /// sequencer, as if the network had finally brought them. A refusal is normal.
    pub fn release_due(&self, step: u64, all: bool) -> Result<usize, String> {
        let mut sent = 0;
        for i in 0..self.controls.len() {
            for (d, domain) in self.domains.iter().enumerate() {
                let due: Vec<Held> = {
                    let mut c = self.control(i, d)?;
                    c.step = step;
                    let (due, keep): (Vec<Held>, Vec<Held>) = std::mem::take(&mut c.held)
                        .into_iter()
                        .partition(|h| all || h.release_at <= step);
                    c.held = keep;
                    due
                };
                let mut link = InMemoryLink::new(domain.seq.clone());
                for h in due {
                    let _ = link.submit_form(&h.body, h.form);
                    sent += 1;
                }
            }
        }
        Ok(sent)
    }

    /// Discard node `i`'s memory and build it again on the same data directory, with the
    /// same link controls, the same applier and fresh entropy streams. Its participants
    /// replay their own `batches.log`; whatever they had in flight is gone.
    pub fn restart_participant(&mut self, i: usize) -> Result<(), String> {
        if i >= self.nodes.len() {
            return Err(format!("no participant {i}"));
        }
        self.restarts += 1;
        self.nodes[i] = self.open_node(i, RESTART_STREAM_BASE + self.restarts)?;
        Ok(())
    }

    /// The envelopes waiting in the sequencer's queue.
    pub fn queued(&self) -> Vec<Envelope> {
        self.queued_of(0)
    }

    pub fn queued_of(&self, d: usize) -> Vec<Envelope> {
        self.domains[d]
            .seq
            .lock()
            .map(|s| s.queue_snapshot())
            .unwrap_or_default()
    }

    /// Rebuild the sequencer from its batch log, with the same keys and applier. Its queue
    /// is lost; the number of envelopes that were in it is returned.
    pub fn restart_sequencer(&mut self) -> Result<usize, String> {
        self.restart_sequencer_of(0)
    }

    pub fn restart_sequencer_of(&mut self, d: usize) -> Result<usize, String> {
        let domain = &self.domains[d];
        let batches = read_batches(&domain.log_path)?;
        let attestor = ordering_attestor(domain.ordering_alg, &domain.ordering_seed)?;
        let mut config = self.config.clone();
        config.domain.label = domain.genesis.label().to_string();
        let restored = Sequencer::restore_domain(
            domain.genesis.clone(),
            config,
            attestor,
            seal_keys(domain.genesis.version(), domain.seal_alg, &domain.seal_seed)?,
            domain.clock.clone(),
            batches,
            self.applier.clone(),
        )?;
        let mut guard = domain
            .seq
            .lock()
            .map_err(|_| "sequencer lock poisoned".to_string())?;
        let lost = guard.queue_snapshot().len();
        *guard = restored;
        Ok(lost)
    }

    /// Whether participant `i`'s feed is being withheld right now.
    pub fn feed_held(&self, i: usize) -> bool {
        self.feed_held_in(i, 0)
    }

    pub fn feed_held_in(&self, i: usize, d: usize) -> bool {
        self.control(i, d)
            .map(|c| c.feed_hold.is_some())
            .unwrap_or(false)
    }

    /// Whether any participant's feed is still withheld or any submission still held.
    pub fn faults_pending(&self) -> bool {
        self.controls.iter().flatten().any(|c| {
            c.lock()
                .map(|c| c.feed_hold.is_some() || !c.held.is_empty())
                .unwrap_or(false)
        })
    }

    /// How many nodes the world has.
    pub fn parties(&self) -> usize {
        self.nodes.len()
    }

    pub fn sequencer(&self) -> &Arc<Mutex<Sequencer>> {
        self.sequencer_of(0)
    }

    pub fn sequencer_of(&self, d: usize) -> &Arc<Mutex<Sequencer>> {
        &self.domains[d].seq
    }

    /// Every batch the sequencer has built, in order.
    pub fn batches(&self) -> Vec<Batch> {
        self.batches_of(0)
    }

    pub fn batches_of(&self, d: usize) -> Vec<Batch> {
        self.domains[d]
            .seq
            .lock()
            .map(|s| s.batches_from(1))
            .unwrap_or_default()
    }

    /// A one-entry batch of domain `d` attested with its ordering key, holding
    /// `envelope` as accepted, which its sequencer never ordered: what a dishonest
    /// operator can sign (PROTO 14.3).
    pub fn attest_forgery(&self, d: usize, envelope: Envelope) -> Evidence {
        let domain = &self.domains[d];
        let record_time = domain.clock.now_micros();
        let entry = Entry {
            record_time,
            envelope,
            outcome: Outcome::Accepted.to_u8(),
        };
        let header = BatchHeader {
            domain: genesis_id(&domain.genesis),
            height: 1,
            prev_hash: [0; 32],
            first_time: record_time,
            last_time: record_time,
            entry_root: merkle_root(&[leaf_hash(&entry)]).unwrap_or_default(),
            state_digest: [0; 32],
            count: 1,
        };
        let attestor = ordering_attestor(domain.ordering_alg, &domain.ordering_seed)
            .expect("the ordering row has a scheme");
        let attestation = attestor.attest(&batch_hash(&header));
        Evidence {
            entry,
            index: 0,
            path: Vec::new(),
            header,
            attestation,
        }
    }

    /// The governance members' keys, whose public halves are in the genesis.
    pub fn governance(&self) -> &[KeyPair] {
        self.governance_of(0)
    }

    pub fn governance_of(&self, d: usize) -> &[KeyPair] {
        &self.domains[d].governance
    }
}
