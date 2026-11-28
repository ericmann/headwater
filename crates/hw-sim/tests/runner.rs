// SPDX-License-Identifier: Apache-2.0

use hw_ledger::state::State;
use hw_ledger::{Applier, Canonical};
use hw_sim::{Expect, Params, RunResult, run};
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::records::Envelope;
use hw_types::reject::Outcome;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

fn params(steps: u64) -> Params {
    Params {
        steps,
        parties: 3,
        fault_rate_ppm: 0,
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
    assert!(v.message.contains("panicked"), "{v:?}");
    assert!(v.step_no.is_some() || v.message.contains("drain"), "{v:?}");
}
