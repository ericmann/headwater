// SPDX-License-Identifier: Apache-2.0

//! The in-process environment: an in-memory sequencer, a `TestClock` and three
//! participants, all in this process.

use super::adversary_api::{AdversaryApi, LocalAdversary};
use super::env::{DemoEnv, Who};
use crate::client::{LocalParticipant, ParticipantApi};
use crate::governance;
use hw_adversary::{EscrowReader, Observed, Source};
use hw_crypto::random::os_random;
use hw_crypto::registry::{attestor as make_attestor, seal, seal2};
use hw_crypto::traits::KeyPair;
use hw_participant::{DebugHooks, EscrowSink, InMemoryLink, Participant, SequencerLink};
use hw_sequencer::{
    Clock, SealKeys, Sequencer, TestClock, genesis_version, key_rows, make_domain_genesis,
};
use hw_types::alg::{AlgId, Role};
use hw_types::batch::Batch;
use hw_types::config::Config;
use hw_types::genesis::{DomainGenesis, Genesis, SealedForm};
use hw_types::reject::Outcome;
use std::sync::{Arc, Mutex};

/// Microseconds at which the in-process clock starts (2025-12-01, UTC).
const START_MICROS: u64 = 1_764_612_000_000_000;
const MICROS_PER_MS: u64 = 1_000;

/// A participant's link with the adversary's tap in front of it: every submit body
/// that passes is noted before it reaches the sequencer.
struct TapLink {
    inner: InMemoryLink,
    observed: Arc<Mutex<Observed>>,
    clock: Arc<TestClock>,
}

impl SequencerLink for TapLink {
    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        self.inner.genesis()
    }

    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        if let Ok(mut o) = self.observed.lock() {
            o.observe_body(body, sealed, Source::Tap, self.clock.now_micros());
        }
        self.inner.submit(body, sealed)
    }

    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<Batch>, String> {
        self.inner.batches(from, wait_ms)
    }
}

/// The in-process stand-in for the sequencer's batch timer: time passes in steps, and
/// the sequencer ticks each time a whole `batch.interval_ms` has elapsed since its
/// last tick (a settle also counts as a tick).
pub(super) struct Pacer {
    pub(super) seq: Arc<Mutex<Sequencer>>,
    pub(super) clock: Arc<TestClock>,
    pub(super) interval_micros: u64,
    pub(super) since_tick: Mutex<u64>,
}

impl Pacer {
    pub(super) fn tick(&self) {
        if let Ok(mut s) = self.seq.lock() {
            s.tick();
        }
        if let Ok(mut since) = self.since_tick.lock() {
            *since = 0;
        }
    }

    pub(super) fn pass(&self, micros: u64) {
        let mut remaining = micros;
        while remaining > 0 {
            let due = {
                let Ok(mut since) = self.since_tick.lock() else {
                    return;
                };
                let step = remaining.min(self.interval_micros.saturating_sub(*since).max(1));
                self.clock.advance(step);
                *since += step;
                remaining -= step;
                *since >= self.interval_micros
            };
            if due {
                self.tick();
            }
        }
    }
}

pub struct InProcEnv {
    config: Config,
    seq: Arc<Mutex<Sequencer>>,
    clock: Arc<TestClock>,
    nodes: [Arc<Mutex<Participant>>; 3],
    apis: [LocalParticipant; 3],
    escrow: Arc<Mutex<Vec<String>>>,
    governance: Vec<KeyPair>,
    adversary: Option<LocalAdversary>,
    pacer: Arc<Pacer>,
    /// `HW_DEBUG_QUEUE` was set in the settings.
    pub debug_queue: bool,
}

fn setting<'a>(settings: &'a [(String, String)], name: &str) -> Option<&'a str> {
    settings
        .iter()
        .rev()
        .find(|(k, v)| k == name && !v.is_empty())
        .map(|(_, v)| v.as_str())
}

impl InProcEnv {
    /// Build from `HW_*` pairs: configuration overrides go through
    /// `Config::apply_overrides`; the debug variables go to the hooks.
    pub fn new(settings: &[(String, String)]) -> Result<InProcEnv, String> {
        // The profile (`HW_ALGS_PROFILE`) first, then the settings: the same layering every
        // binary uses.
        let config = Config::layered(None, settings.iter().cloned()).map_err(|e| e.to_string())?;
        let version = genesis_version(&config)?;
        let (ordering_row, seal_row) = key_rows(&config)?;
        let governance_row =
            AlgId::by_role(Role::Governance, &config.algs.governance).ok_or_else(|| {
                format!(
                    "algs.governance: {:?} is not a governance algorithm",
                    config.algs.governance
                )
            })?;
        let attestor = make_attestor(ordering_row, &seed(1))
            .ok_or("algs.ordering names no ordering scheme")?;
        let seal_keys = if version == 1 {
            SealKeys::V1(seal().keygen(&seed96(2)))
        } else {
            let scheme = seal2(seal_row).ok_or("algs.seal names no sealing scheme")?;
            SealKeys::V2(
                scheme
                    .keygen(&vec![2; scheme.seed_len()])
                    .ok_or("the sealing keys cannot be made from the seed")?,
            )
        };
        let governance: Vec<KeyPair> = governance::generate_members_for(
            governance_row,
            config.governance.members,
            &mut |b: &mut [u8]| os_random(b),
        )
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(_, keys)| keys)
        .collect();
        let genesis = make_domain_genesis(
            &config,
            &attestor.public_key(),
            &seal_keys,
            governance.iter().map(|k| k.pk.clone()).collect(),
            START_MICROS,
        )?;
        let clock = Arc::new(TestClock::new(START_MICROS));
        let seq = Arc::new(Mutex::new(Sequencer::with_domain(
            genesis,
            config.clone(),
            make_attestor(ordering_row, &seed(1))
                .ok_or("algs.ordering names no ordering scheme")?,
            seal_keys,
            clock.clone(),
            Arc::new(hw_ledger::Canonical),
        )?));
        let pacer = Arc::new(Pacer {
            seq: seq.clone(),
            clock: clock.clone(),
            interval_micros: config
                .batch
                .interval_ms
                .max(1)
                .saturating_mul(MICROS_PER_MS),
            since_tick: Mutex::new(0),
        });
        let escrow = Arc::new(Mutex::new(Vec::new()));
        let hooks = DebugHooks::parse(setting(settings, "HW_DEBUG_DROP"))?;
        let observed = Arc::new(Mutex::new(Observed::new()));
        // Participants go through the adversary's tap when the settings route them there.
        let tapped = setting(settings, "HW_PARTICIPANT_SEQUENCER_URL").is_some();
        let make = |i: usize| -> Result<Arc<Mutex<Participant>>, String> {
            let clock_dyn: Arc<dyn Clock> = clock.clone();
            let mut node_config = config.clone();
            // Participant b may submit unsealed while the others stay sealed.
            if i == 1
                && let Some(v) = setting(settings, "HW_B_SUBMIT_SEALED")
            {
                node_config
                    .set("submit.sealed", v)
                    .map_err(|e| e.to_string())?;
            }
            let link: Box<dyn SequencerLink> = if tapped {
                Box::new(TapLink {
                    inner: InMemoryLink::new(seq.clone()),
                    observed: observed.clone(),
                    clock: clock.clone(),
                })
            } else {
                Box::new(InMemoryLink::new(seq.clone()))
            };
            let mut p = Participant::new(
                link,
                node_config,
                None,
                clock_dyn,
                Box::new(|b: &mut [u8]| os_random(b)),
            )
            .map_err(|e| e.to_string())?;
            if config.adversary.escrow {
                p.set_escrow_sink(EscrowSink::Memory(escrow.clone()));
            }
            // The drop hook belongs to participant A, the one scenario S7 drives.
            if i == 0 {
                p.set_debug_hooks(hooks.clone());
            }
            Ok(Arc::new(Mutex::new(p)))
        };
        let nodes = [make(0)?, make(1)?, make(2)?];
        let apis = [
            LocalParticipant::new(nodes[0].clone()),
            LocalParticipant::new(nodes[1].clone()),
            LocalParticipant::new(nodes[2].clone()),
        ];
        let debug_queue = setting(settings, "HW_DEBUG_QUEUE") == Some("1");
        let adversary = config.adversary.escrow.then(|| {
            let passing = pacer.clone();
            LocalAdversary::new(
                config.clone(),
                EscrowReader::in_memory(escrow.clone()),
                observed.clone(),
                seq.clone(),
                clock.clone(),
                Arc::new(move |micros| passing.pass(micros)),
                debug_queue,
            )
        });
        Ok(InProcEnv {
            config,
            seq,
            clock,
            nodes,
            apis,
            escrow,
            governance,
            adversary,
            pacer,
            debug_queue,
        })
    }

    fn schedule_quantum_day_with(
        &mut self,
        effective: u64,
        signers: &[u32],
        affected: Option<Vec<u8>>,
    ) -> Outcome {
        let mut nonce = [0u8; 16];
        os_random(&mut nonce);
        let keys = self.governance.clone();
        // The sequencer only orders on a tick: settle ticks it and syncs the nodes.
        governance::schedule_for(
            self,
            &keys,
            effective,
            signers,
            nonce,
            affected,
            &mut |env| {
                env.settle();
            },
        )
    }

    pub fn sequencer(&self) -> Arc<Mutex<Sequencer>> {
        self.seq.clone()
    }

    pub fn node(&self, who: Who) -> Arc<Mutex<Participant>> {
        self.nodes[index(who)].clone()
    }

    fn all_synced(&self) -> bool {
        let seq_height = self.seq.lock().map(|s| s.height()).unwrap_or(0);
        let queued = self
            .seq
            .lock()
            .map(|s| s.queue_snapshot().len())
            .unwrap_or(0);
        queued == 0
            && self
                .nodes
                .iter()
                .all(|n| n.lock().map(|n| n.height()).unwrap_or(0) == seq_height)
    }
}

fn seed(tag: u8) -> [u8; 32] {
    [tag; 32]
}

fn seed96(tag: u8) -> [u8; 96] {
    [tag; 96]
}

fn index(who: Who) -> usize {
    match who {
        Who::A => 0,
        Who::B => 1,
        Who::C => 2,
    }
}

impl DemoEnv for InProcEnv {
    fn participant(&mut self, who: Who) -> &mut dyn ParticipantApi {
        &mut self.apis[index(who)]
    }

    fn settle(&mut self) {
        // Bounded by the scenario time budget: one round per millisecond of it.
        let rounds = self.config.demo.max_scenario_secs.saturating_mul(1000);
        for _ in 0..rounds {
            self.pacer.tick();
            for n in &self.nodes {
                if let Ok(mut n) = n.lock() {
                    // A divergence halts the node; the scenario's expectations will show it.
                    let _ = n.sync(0);
                }
            }
            if self.all_synced() {
                return;
            }
        }
    }

    fn wait_ms(&mut self, ms: u64) {
        self.pacer.pass(ms.saturating_mul(MICROS_PER_MS));
    }

    fn now_micros(&mut self) -> u64 {
        self.clock.now_micros()
    }

    fn batches(&mut self, from: u64) -> Vec<Batch> {
        self.seq
            .lock()
            .map(|s| s.batches_from(from))
            .unwrap_or_default()
    }

    fn genesis(&mut self) -> Genesis {
        self.seq
            .lock()
            .map(|s| s.domain_genesis().v1().cloned())
            .expect("sequencer lock")
            // The scenarios S1 to S21 run on version-1 domains; a version-2 one is read
            // with `domain_genesis()`.
            .expect("version-2 domain: use domain_genesis()")
    }

    fn domain_genesis(&mut self) -> DomainGenesis {
        self.seq
            .lock()
            .map(|s| s.domain_genesis().clone())
            .expect("sequencer lock")
    }

    fn submit_sealed_raw(&mut self, form: SealedForm, bytes: &[u8]) -> Result<(), String> {
        self.seq
            .lock()
            .map_err(|_| "sequencer lock poisoned".to_string())?
            .submit_form(bytes, form)
            .map(|_| ())
            .map_err(|r| r.as_str().to_string())
    }

    fn submit_raw(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.seq
            .lock()
            .map_err(|_| "sequencer lock poisoned".to_string())?
            .submit_bytes(bytes, false)
            .map(|_| ())
            .map_err(|r| r.as_str().to_string())
    }

    fn escrow_secret(&mut self, pk: &[u8]) -> Option<Vec<u8>> {
        let want = format!("\"pk_hex\":\"{}\"", hw_types::hexfmt::encode(pk));
        let lines = self.escrow.lock().ok()?;
        let line = lines.iter().find(|l| l.contains(&want))?;
        let sk = line.split("\"sk_hex\":\"").nth(1)?.split('"').next()?;
        hw_types::hexfmt::decode(sk)
    }

    fn config(&self) -> &Config {
        &self.config
    }

    fn adversary(&mut self) -> Option<&mut dyn AdversaryApi> {
        self.adversary.as_mut().map(|a| a as &mut dyn AdversaryApi)
    }

    fn schedule_quantum_day(&mut self, effective: u64, signers: &[u32]) -> Outcome {
        self.schedule_quantum_day_with(effective, signers, None)
    }

    fn schedule_quantum_day_for(
        &mut self,
        effective: u64,
        signers: &[u32],
        affected: &[u8],
    ) -> Outcome {
        self.schedule_quantum_day_with(effective, signers, Some(affected.to_vec()))
    }
}
