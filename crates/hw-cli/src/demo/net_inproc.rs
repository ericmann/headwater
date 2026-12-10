// SPDX-License-Identifier: Apache-2.0

//! The network in this process: three sequencers, each with its own governance and
//! clock, and three participants that follow the domains of `docs/scenarios.md`.

use super::adversary_api::AdversaryApi;
use super::env::Who;
use super::inproc::Pacer;
use super::net_env::{Domain, NetEnv};
use super::{Scenario, domain_settings, parse_settings, settings_of};
use crate::client::{DomainsParticipant, ParticipantApi};
use crate::governance;
use hw_crypto::random::os_random;
use hw_crypto::registry::{attestor as make_attestor, seal, seal2};
use hw_crypto::traits::KeyPair;
use hw_participant::{DomainSpec, Domains, EscrowSink, InMemoryLink};
use hw_sequencer::{
    Clock, SealKeys, Sequencer, TestClock, genesis_version, key_rows, make_domain_genesis,
};
use hw_types::alg::{AlgId, Role};
use hw_types::batch::Batch;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::genesis::{DomainGenesis, Genesis};
use hw_types::reject::{Outcome, Reject};
use std::sync::{Arc, Mutex};

/// Microseconds at which `coop`'s clock starts (2025-12-01, UTC).
const START_MICROS: u64 = 1_764_612_000_000_000;
/// How far each domain's clock starts ahead of the one before it: no two domains share a
/// record time, so nothing can lean on their being equal.
const CLOCK_OFFSET_MICROS: u64 = 1_300_017;
const MICROS_PER_MS: u64 = 1_000;

struct Site {
    pacer: Pacer,
    governance: Vec<KeyPair>,
}

pub struct NetInProcEnv {
    config: Config,
    /// In the order of `Domain::ALL`.
    sites: Vec<Site>,
    participants: [Arc<Mutex<Domains>>; 3],
    apis: [DomainsParticipant; 3],
    escrow: Arc<Mutex<Vec<String>>>,
}

fn site_index(domain: Domain) -> usize {
    match domain {
        Domain::Coop => 0,
        Domain::Bank => 1,
        Domain::Main => 2,
    }
}

fn index(who: Who) -> usize {
    match who {
        Who::A => 0,
        Who::B => 1,
        Who::C => 2,
    }
}

fn site(domain: Domain, config: &Config) -> Result<Site, String> {
    let mut config = config.clone();
    config.domain.label = domain.label().to_string();
    let tag = site_index(domain) as u8 + 1;
    let version = genesis_version(&config)?;
    let (ordering_row, seal_row) = key_rows(&config)?;
    let governance_row = AlgId::by_role(Role::Governance, &config.algs.governance)
        .ok_or("algs.governance names no governance algorithm")?;
    let new_attestor =
        || make_attestor(ordering_row, &[tag; 32]).ok_or("algs.ordering names no ordering scheme");
    let attestor = new_attestor()?;
    let seal_keys = if version == 1 {
        SealKeys::V1(seal().keygen(&[tag + 10; 96]))
    } else {
        let scheme = seal2(seal_row).ok_or("algs.seal names no sealing scheme")?;
        SealKeys::V2(
            scheme
                .keygen(&vec![tag + 10; scheme.seed_len()])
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
    let start = START_MICROS + site_index(domain) as u64 * CLOCK_OFFSET_MICROS;
    let genesis = make_domain_genesis(
        &config,
        &attestor.public_key(),
        &seal_keys,
        governance.iter().map(|k| k.pk.clone()).collect(),
        start,
    )?;
    let clock = Arc::new(TestClock::new(start));
    let interval = config.batch.interval_ms.max(1);
    let seq = Sequencer::with_domain(
        genesis,
        config,
        new_attestor()?,
        seal_keys,
        clock.clone(),
        Arc::new(hw_ledger::Canonical),
    )?;
    Ok(Site {
        pacer: Pacer {
            seq: Arc::new(Mutex::new(seq)),
            clock,
            interval_micros: interval.saturating_mul(MICROS_PER_MS),
            since_tick: Mutex::new(0),
        },
        governance,
    })
}

impl NetInProcEnv {
    /// Build from `HW_*` pairs, as `InProcEnv` is, with every domain alike.
    pub fn new(settings: &[(String, String)]) -> Result<NetInProcEnv, String> {
        NetInProcEnv::with_domain_settings(settings, &[])
    }

    /// The environment of one scenario: its settings, and each domain's own on top.
    pub fn for_scenario(sc: &Scenario) -> Result<NetInProcEnv, String> {
        NetInProcEnv::with_domain_settings(&settings_of(sc), domain_settings(sc.id))
    }

    /// `new`, with the lines `domains` gives a label added to that domain's ordering
    /// service alone. The participants run on the shared settings and read what each
    /// domain accepts from its genesis.
    pub fn with_domain_settings(
        settings: &[(String, String)],
        domains: &[(&str, &[&str])],
    ) -> Result<NetInProcEnv, String> {
        let layered = |extra: Vec<(String, String)>| {
            let all = settings.iter().cloned().chain(extra);
            Config::layered(None, all).map_err(|e| e.to_string())
        };
        let config = layered(Vec::new())?;
        for (label, _) in domains {
            if !Domain::ALL.iter().any(|d| d.label() == *label) {
                return Err(format!("settings for an unknown domain {label}"));
            }
        }
        let sites = Domain::ALL
            .iter()
            .map(|d| {
                let own: Vec<(String, String)> = domains
                    .iter()
                    .filter(|(label, _)| *label == d.label())
                    .flat_map(|(_, lines)| lines.iter())
                    .flat_map(|line| parse_settings(line))
                    .collect();
                site(*d, &layered(own)?)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let escrow = Arc::new(Mutex::new(Vec::new()));
        let make = |who: Who| -> Result<Arc<Mutex<Domains>>, String> {
            let specs: Vec<DomainSpec> = Domain::followed_by(who)
                .iter()
                .map(|d| DomainSpec {
                    label: d.label().to_string(),
                    url: site_index(*d).to_string(),
                })
                .collect();
            let of = |spec: &DomainSpec| &sites[spec.url.parse::<usize>().unwrap_or(0)];
            let mut domains = Domains::open_with_clocks(
                &specs,
                &config,
                None,
                |spec| of(spec).pacer.clock.clone() as Arc<dyn Clock>,
                |spec| Box::new(InMemoryLink::new(of(spec).pacer.seq.clone())),
                || Box::new(|b: &mut [u8]| os_random(b)),
            )
            .map_err(|e| e.to_string())?;
            if config.adversary.escrow {
                for id in domains.ids() {
                    if let Some(node) = domains.node_mut(&id) {
                        node.set_escrow_sink(EscrowSink::Memory(escrow.clone()));
                    }
                }
            }
            Ok(Arc::new(Mutex::new(domains)))
        };
        let participants = [make(Who::A)?, make(Who::B)?, make(Who::C)?];
        let apis = [0, 1, 2].map(|i| DomainsParticipant::new(participants[i].clone()));
        Ok(NetInProcEnv {
            config,
            sites,
            participants,
            apis,
            escrow,
        })
    }

    /// One participant's domains.
    pub fn domains(&self, who: Who) -> Arc<Mutex<Domains>> {
        self.participants[index(who)].clone()
    }

    /// Nothing is queued anywhere and every node is at its sequencer's height.
    fn quiet(&self) -> bool {
        let idle = self.sites.iter().all(|s| {
            s.pacer
                .seq
                .lock()
                .is_ok_and(|s| s.queue_snapshot().is_empty())
        });
        idle && self.participants.iter().all(|p| {
            let Ok(domains) = p.lock() else { return false };
            domains.summaries().iter().all(|d| {
                Domain::ALL
                    .iter()
                    .find(|x| x.label() == d.label)
                    .and_then(|x| self.sites[site_index(*x)].pacer.seq.lock().ok())
                    .is_some_and(|s| s.height() == d.height)
            })
        })
    }
}

impl NetEnv for NetInProcEnv {
    fn participant(&mut self, who: Who) -> &mut dyn ParticipantApi {
        &mut self.apis[index(who)]
    }

    fn settle(&mut self) {
        // Bounded by the scenario time budget: one round per millisecond of it.
        let rounds = self.config.demo.max_scenario_secs.saturating_mul(1000);
        for _ in 0..rounds {
            for s in &self.sites {
                s.pacer.tick();
            }
            for p in &self.participants {
                let Ok(mut domains) = p.lock() else { return };
                for id in domains.ids() {
                    if let Some(node) = domains.node_mut(&id) {
                        // A divergence halts the node; the expectations will show it.
                        let _ = node.sync(0);
                        node.pump_resubmissions();
                    }
                }
                // A failure leaves the journal where it is; the expectations show it.
                let _ = domains.step_reassignments();
            }
            if self.quiet() {
                return;
            }
        }
    }

    fn wait_ms(&mut self, ms: u64) {
        for s in &self.sites {
            s.pacer.pass(ms.saturating_mul(MICROS_PER_MS));
        }
    }

    fn now_micros(&mut self, domain: Domain) -> u64 {
        self.sites[site_index(domain)].pacer.clock.now_micros()
    }

    fn batches(&mut self, domain: Domain, from: u64) -> Vec<Batch> {
        self.sites[site_index(domain)]
            .pacer
            .seq
            .lock()
            .map(|s| s.batches_from(from))
            .unwrap_or_default()
    }

    fn genesis(&mut self, domain: Domain) -> Genesis {
        self.domain_genesis(domain)
            .v1()
            .cloned()
            .expect("a version-2 domain: use domain_genesis()")
    }

    fn domain_genesis(&mut self, domain: Domain) -> DomainGenesis {
        self.sites[site_index(domain)]
            .pacer
            .seq
            .lock()
            .map(|s| s.domain_genesis().clone())
            .expect("sequencer lock")
    }

    fn submit_raw(&mut self, domain: Domain, bytes: &[u8]) -> Result<(), String> {
        self.sites[site_index(domain)]
            .pacer
            .seq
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

    fn governance_keys(&mut self, domain: Domain) -> Vec<KeyPair> {
        self.sites[site_index(domain)].governance.clone()
    }

    fn schedule_quantum_day(&mut self, domain: Domain, effective: u64, signers: &[u32]) -> Outcome {
        let unsequenced = Outcome::Rejected(Reject::Malformed);
        let mut nonce = [0u8; 16];
        os_random(&mut nonce);
        let id = hw_ledger::hashes::genesis_id(&self.domain_genesis(domain));
        let keys = self.governance_keys(domain);
        let Ok(record) = governance::quantum_day_record(id, &keys, effective, signers, nonce)
        else {
            return unsequenced;
        };
        let bytes = to_bytes(&record);
        if self.submit_raw(domain, &bytes).is_err() {
            return unsequenced;
        }
        self.settle();
        self.outcome_of(domain, &bytes)
            .map_or(unsequenced, |(_, outcome, _)| outcome)
    }

    fn adversary(&mut self) -> Option<&mut dyn AdversaryApi> {
        // The network scenarios use the escrow directly; no service stands in between.
        None
    }
}
