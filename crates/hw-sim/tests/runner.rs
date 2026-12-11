// SPDX-License-Identifier: Apache-2.0

use hw_ledger::state::State;
use hw_ledger::{Applier, Canonical};
use hw_sim::{Expect, Params, RunResult, run};
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::records::{Command, DelegationKind, Envelope};
use hw_types::reject::Outcome;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

fn params(steps: u64) -> Params {
    Params {
        steps,
        parties: 3,
        fault_rate_ppm: 0,
        domains: 1,
        genesis_version: 1,
    }
}

fn go(seed: u64, steps: u64) -> RunResult {
    let dir = tempfile::tempdir().unwrap();
    run(
        seed,
        &params(steps),
        &Config::default(),
        Arc::new(Canonical),
        dir.path(),
    )
}

fn headers(r: &RunResult) -> Vec<Vec<u8>> {
    r.batches.iter().map(|b| to_bytes(&b.header)).collect()
}

#[test]
fn a_run_is_deterministic_for_a_seed() {
    let a = go(11, 30);
    let b = go(11, 30);
    assert!(!a.batches.is_empty());
    assert_eq!(headers(&a), headers(&b));
    assert_ne!(headers(&a), headers(&go(12, 30)));
}

#[test]
fn a_fault_free_run_executes_every_step() {
    let r = go(5, 30);
    assert!(r.violations.is_empty(), "{:?}", r.violations);
    assert!(r.faults.is_empty());
    assert_eq!(r.intents.len(), 30);
    for (i, intent) in r.intents.iter().enumerate() {
        assert_eq!(intent.step_no, i as u64 + 1);
    }
}

#[test]
fn valid_steps_are_accepted_and_invalid_ones_are_not() {
    let r = go(21, 40);
    assert!(r.violations.is_empty(), "{:?}", r.violations);
    let mut outcomes = std::collections::BTreeMap::new();
    for b in &r.batches {
        for e in &b.entries {
            if let Envelope::Submission(s) = &e.envelope {
                outcomes.insert(s.submission_id, e.outcome());
            }
        }
    }
    let mut checked = 0;
    for intent in &r.intents {
        for sid in &intent.submissions {
            let Some(Some(got)) = outcomes.get(sid) else {
                continue;
            };
            checked += 1;
            match &intent.expect {
                Expect::Accepted => assert_eq!(*got, Outcome::Accepted, "{:?}", intent.step),
                Expect::Rejected(why) => {
                    assert_eq!(*got, Outcome::Rejected(*why), "{:?}", intent.step)
                }
                Expect::RefusedAtIntake => panic!("{:?} reached a batch", intent.step),
            }
        }
        if let Some(refused) = intent.refused_at_intake {
            assert!(refused, "{:?}", intent.step);
        }
    }
    assert!(checked > 0);
}

#[test]
fn the_drain_leaves_no_pending_command() {
    let r = go(3, 25);
    assert!(r.violations.is_empty(), "{:?}", r.violations);
    let sequenced: std::collections::BTreeSet<_> = r
        .batches
        .iter()
        .flat_map(|b| b.entries.iter())
        .filter_map(|e| match &e.envelope {
            Envelope::Submission(s) => Some(s.submission_id),
            _ => None,
        })
        .collect();
    for intent in &r.intents {
        assert!(intent.not_submitted.is_none() || intent.submissions.is_empty());
        for sid in &intent.submissions {
            assert!(sequenced.contains(sid), "{:?} never sequenced", intent.step);
        }
    }
}

struct PanicsAt {
    calls: AtomicU64,
    at: u64,
}

impl Applier for PanicsAt {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        if self.calls.fetch_add(1, Ordering::SeqCst) + 1 == self.at {
            panic!("the applier fails on purpose");
        }
        Canonical.apply(state, t, e)
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

#[test]
fn a_panicking_step_is_an_i8_violation() {
    let dir = tempfile::tempdir().unwrap();
    let applier = Arc::new(PanicsAt {
        calls: AtomicU64::new(0),
        at: 12,
    });
    let r = run(4, &params(30), &Config::default(), applier, dir.path());
    let v = r
        .violations
        .iter()
        .find(|v| v.invariant == "I8")
        .expect("an I8 violation");
    assert!(v.detail.contains("panicked"), "{v:?}");
    assert!(v.step.is_some() || v.detail.contains("drain"), "{v:?}");
}

/// Everything a run did, hashed: each intent's step and submissions, each fault and each
/// batch header (which carries the entry root and the state digest).
fn fingerprint(seed: u64, steps: u64, fault_rate_ppm: u32) -> String {
    fingerprint_of(seed, steps, fault_rate_ppm, 1)
}

fn fingerprint_of(seed: u64, steps: u64, fault_rate_ppm: u32, domains: usize) -> String {
    let dir = tempfile::tempdir().unwrap();
    let params = Params {
        steps,
        parties: 3,
        fault_rate_ppm,
        domains,
        genesis_version: 1,
    };
    let r = run(
        seed,
        &params,
        &Config::default(),
        Arc::new(Canonical),
        dir.path(),
    );
    assert!(r.violations.is_empty(), "{:?}", r.violations);
    let mut seen = Vec::new();
    for i in &r.intents {
        seen.extend(
            format!(
                "{} {:?} {:?} {:?} {:?} {:?}\n",
                i.step_no, i.step, i.expect, i.submissions, i.refused_at_intake, i.not_submitted
            )
            .into_bytes(),
        );
    }
    for f in &r.faults {
        seen.extend(format!("{f:?}\n").into_bytes());
    }
    seen.extend(headers(&r).concat());
    hw_types::hexfmt::encode(&hw_crypto::hash::h("sim-fingerprint", &seen))
}

/// The fingerprints of two three-domain runs at genesis version 1, taken before the world
/// could build version-2 domains: intents, faults, and every domain's headers (which
/// carry the final digests).
#[test]
fn version_1_runs_are_unchanged() {
    for (seed, steps, rate, want) in [
        (
            7,
            120,
            0,
            "1ba6b9514e5971f98f4671623305beaa4f6f3c24a9ebee233709f4cabda7c125",
        ),
        (
            8,
            120,
            60_000,
            "9dd162bc8bcba04709e2c0167ba470d74725d50905282507a53ef89ea1ff0f4a",
        ),
    ] {
        assert_eq!(fingerprint_of(seed, steps, rate, 3), want, "seed {seed}");
    }
}

/// The fingerprints of three one-domain runs, taken before the world gained domains.
#[test]
fn one_domain_runs_are_unchanged() {
    for (seed, steps, rate, want) in [
        (
            11,
            150,
            20_000,
            "46869d3407e32d55581765c7f705f40ac96fffbc5b317eb78a1626eeb454ceb4",
        ),
        (
            21,
            150,
            200_000,
            "1d167ea0d8beddcaa48ef1f55605a90c8ccb99d76003d72678f15c2281a0ae42",
        ),
        (
            610,
            120,
            20_000,
            "b06601ba7688935996c82f83219928b60293ab64f57b78f7ca10abdd0dc6f54d",
        ),
    ] {
        assert_eq!(fingerprint(seed, steps, rate), want, "seed {seed}");
    }
}

#[test]
fn i1_to_i8_hold_per_domain_on_a_short_multi_domain_run() {
    for (seed, rate) in [(7, 0), (8, 60_000)] {
        let dir = tempfile::tempdir().unwrap();
        let params = Params {
            steps: 120,
            parties: 3,
            fault_rate_ppm: rate,
            domains: 3,
            genesis_version: 1,
        };
        let r = run(
            seed,
            &params,
            &Config::default(),
            Arc::new(Canonical),
            dir.path(),
        );
        assert!(r.violations.is_empty(), "seed {seed}: {:?}", r.violations);
        assert_eq!(r.logs.len(), 3);
        // Every domain was worked on and has its own log.
        for (d, log) in r.logs.iter().enumerate() {
            assert!(!log.batches.is_empty(), "domain {d}");
            assert!(r.intents.iter().any(|i| i.domain == d), "domain {d}");
        }
        let total: usize = r.logs.iter().map(|l| l.batches.len()).sum();
        assert_eq!(total, r.batches.len());
        // Something was accepted on each domain.
        for log in &r.logs {
            assert!(
                log.batches
                    .iter()
                    .flat_map(|b| &b.entries)
                    .any(|e| { matches!(e.envelope, Envelope::Submission(_)) && e.outcome == 0 })
            );
        }
    }
}

#[test]
fn i1_to_i12_hold_on_a_short_v2_run() {
    let (mut chain_lanes, mut static_lanes) = (BTreeSet::new(), BTreeSet::new());
    let mut moved = 0;
    for (seed, domains, rate) in [
        (3, 1, 0),
        (5, 1, 60_000),
        (7, 3, 0),
        (8, 3, 60_000),
        (13, 3, 20_000),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let params = Params {
            steps: 120,
            parties: 3,
            fault_rate_ppm: rate,
            domains,
            genesis_version: 2,
        };
        let r = run(
            seed,
            &params,
            &Config::default(),
            Arc::new(Canonical),
            dir.path(),
        );
        assert!(r.violations.is_empty(), "seed {seed}: {:?}", r.violations);
        for log in &r.logs {
            let decided = log.genesis.params().unwrap();
            assert_eq!(decided.version, 2);
            let entries: Vec<_> = log.batches.iter().flat_map(|b| &b.entries).collect();
            assert!(
                entries
                    .iter()
                    .any(|e| matches!(e.envelope, Envelope::Submission(_)) && e.outcome == 0),
                "seed {seed}: nothing was accepted"
            );
            for e in &entries {
                match &e.envelope {
                    Envelope::Delegation(d) if e.outcome == 0 => match &d.kind {
                        DelegationKind::Chain { alg, .. } => {
                            chain_lanes.insert(*alg);
                        }
                        DelegationKind::Static { alg, .. } => {
                            static_lanes.insert(*alg);
                        }
                    },
                    // A version-2 peer is linked by a `DomainLink2`.
                    Envelope::DomainLink(_) => panic!("seed {seed}: a DomainLink"),
                    Envelope::Submission(s)
                        if e.outcome == 0 && matches!(s.command, Command::Assign { .. }) =>
                    {
                        moved += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    // The workload used more than the version-1 rows, and contracts still moved.
    assert!(chain_lanes.len() > 1, "{chain_lanes:?}");
    assert!(static_lanes.len() > 1, "{static_lanes:?}");
    assert!(moved > 0);
}

#[test]
fn replay_command_names_the_genesis_version() {
    let mut params = params(10);
    params.genesis_version = 2;
    assert_eq!(
        hw_sim::cli::replay_command(42, &params),
        "hw-sim run --seed 42 --steps 10 --parties 3 --fault-rate-ppm 0 --domains 1 --genesis 2"
    );
}

#[test]
fn replay_command_names_the_domain_count() {
    let params = Params {
        steps: 10,
        parties: 3,
        fault_rate_ppm: 5,
        domains: 3,
        genesis_version: 1,
    };
    assert_eq!(
        hw_sim::cli::replay_command(42, &params),
        "hw-sim run --seed 42 --steps 10 --parties 3 --fault-rate-ppm 5 --domains 3 --genesis 1"
    );
    let config = Config::default();
    assert_eq!(hw_sim::cli::soak_params(4, &config).domains, 1);
    assert_eq!(
        hw_sim::cli::soak_params(5, &config).domains,
        config.sim.domains as usize
    );
}
