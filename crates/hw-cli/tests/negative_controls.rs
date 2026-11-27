// SPDX-License-Identifier: Apache-2.0

//! Negative controls: for every assertion id, run the scenario behind a `Tamper` that
//! alters the one value that assertion reads, and check the scenario fails naming
//! exactly that id.

mod common;

use common::{Rules, run_tampered};
use hw_cli::demo::env::Who;
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

/// The scenario must fail, its verdict line must name `id`, and `id` must be the only
/// assertion that did not hold.
fn assert_control(scenario: &str, id: &str, rules: Rules) {
    let run = run_tampered(scenario, rules);
    assert!(!run.passed, "{scenario} still passes with {id} tampered");
    let verdict = run.lines.last().unwrap();
    assert!(
        verdict.starts_with(&format!("[{scenario}] FAIL {id}")),
        "verdict: {verdict}"
    );
    let failed: BTreeSet<&str> = run.failed.iter().map(String::as_str).collect();
    assert_eq!(failed, BTreeSet::from([id]), "{:#?}", run.lines);
}

#[test]
fn untampered_wrapper_changes_nothing() {
    let run = run_tampered("S1", Rules::default());
    assert!(run.passed, "{:#?}", run.lines);
    assert!(run.failed.is_empty());
    let verdict = run.lines.last().unwrap();
    assert!(verdict.starts_with("[S1] PASS"), "{verdict}");
}

#[test]
fn negative_s1_e1() {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if matches!(e.envelope, Envelope::PartyRegistration(_)) {
                    e.outcome = Outcome::Rejected(Reject::Malformed).to_u8();
                }
            }
        }
    }));
    assert_control("S1", "S1-E1", rules);
}

#[test]
fn negative_s1_e2() {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if let Envelope::Submission(s) = &mut e.envelope {
                    for a in s.authorizations.iter_mut() {
                        a.sig.push(0);
                    }
                }
            }
        }
    }));
    assert_control("S1", "S1-E2", rules);
}

#[test]
fn negative_s1_e3() {
    let mut rules = Rules::default();
    rules.health.push(Box::new(|who, h| {
        if who == Who::C {
            h.state_digest[0] ^= 1;
        }
    }));
    assert_control("S1", "S1-E3", rules);
}

#[test]
fn negative_s1_e4() {
    let mut rules = Rules::default();
    rules
        .lanes
        .push(Box::new(|_, listing| listing.root_signatures += 1));
    assert_control("S1", "S1-E4", rules);
}
