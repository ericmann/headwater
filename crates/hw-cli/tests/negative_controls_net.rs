// SPDX-License-Identifier: Apache-2.0

//! Negative controls of the network scenarios: for every assertion id, run the scenario
//! behind a `NetTamper` that alters the one value that assertion reads, and check the
//! scenario fails naming exactly that id.

mod common;

use common::net::{NetRules, run_net_tampered};
use hw_cli::client::ContractView;
use hw_cli::demo::env::Who;
use hw_cli::demo::net_env::Domain;
use hw_cli::demo::s17::{self, Observations};
use hw_cli::demo::transcript::Transcript;
use hw_contracts::iou::IouArgs;
use hw_types::batch::Entry;
use hw_types::ids::{ContractId, PartyId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

/// The scenario must fail, its verdict line must name `id`, and `id` must be the only
/// assertion that did not hold.
fn assert_control(scenario: &str, id: &str, rules: NetRules) {
    let run = run_net_tampered(scenario, rules);
    assert!(!run.passed, "{scenario} still passes with {id} tampered");
    let verdict = run.lines.last().unwrap();
    assert!(
        verdict.starts_with(&format!("[{scenario}] FAIL {id}")),
        "verdict: {verdict}"
    );
    let failed: BTreeSet<&str> = run.failed.iter().map(String::as_str).collect();
    assert_eq!(failed, BTreeSet::from([id]), "{:#?}", run.lines);
}

/// Rules that report `becomes` for the entries of `domain` that `pick` chooses.
fn rewritten(domain: Domain, pick: fn(&Entry) -> bool, becomes: Outcome) -> NetRules {
    let mut rules = NetRules::default();
    rules.batches.push(Box::new(move |d, batches| {
        if d != domain {
            return;
        }
        for batch in batches.iter_mut() {
            for entry in batch.entries.iter_mut() {
                if pick(entry) {
                    entry.outcome = becomes.to_u8();
                }
            }
        }
    }));
    rules
}

fn rejected(entry: &Entry, code: Reject) -> bool {
    entry.outcome() == Some(Outcome::Rejected(code))
}

#[test]
fn untampered_network_wrapper_changes_nothing() {
    let run = run_net_tampered("S13", NetRules::default());
    assert!(run.passed, "{:#?}", run.lines);
    assert!(run.failed.is_empty());
    assert!(run.lines.last().unwrap().starts_with("[S13] PASS"));
}

#[test]
fn negative_s13_e1() {
    let rules = rewritten(
        Domain::Main,
        |e| matches!(e.envelope, Envelope::PartyRegistration(_)),
        Outcome::Rejected(Reject::Duplicate),
    );
    assert_control("S13", "S13-E1", rules);
}

#[test]
fn negative_s13_e2() {
    let mut rules = NetRules::default();
    rules
        .lanes
        .push(Box::new(|_, _, listing| listing.root_signatures += 1));
    assert_control("S13", "S13-E2", rules);
}

#[test]
fn negative_s13_e3() {
    let rules = rewritten(
        Domain::Main,
        |e| matches!(e.envelope, Envelope::Delegation(_)) && rejected(e, Reject::WrongDomain),
        Outcome::Accepted,
    );
    assert_control("S13", "S13-E3", rules);
}

#[test]
fn negative_s13_e4() {
    let rules = rewritten(
        Domain::Main,
        |e| matches!(e.envelope, Envelope::Submission(_)) && rejected(e, Reject::WrongDomain),
        Outcome::Accepted,
    );
    assert_control("S13", "S13-E4", rules);
}

#[test]
fn negative_s13_e5() {
    let rules = rewritten(
        Domain::Main,
        |e| rejected(e, Reject::CommitmentMismatch),
        Outcome::Accepted,
    );
    assert_control("S13", "S13-E5", rules);
}

#[test]
fn negative_s14_e1() {
    let rules = rewritten(
        Domain::Coop,
        |e| rejected(e, Reject::Governance),
        Outcome::Accepted,
    );
    assert_control("S14", "S14-E1", rules);
}

#[test]
fn negative_s14_e2() {
    let mut rules = NetRules::default();
    rules.links.push(Box::new(|_, _, links| {
        for link in links.iter_mut() {
            link.active = false;
        }
    }));
    assert_control("S14", "S14-E2", rules);
}

#[test]
fn negative_s14_e3() {
    let rules = rewritten(
        Domain::Coop,
        |e| rejected(e, Reject::Duplicate),
        Outcome::Accepted,
    );
    assert_control("S14", "S14-E3", rules);
}

#[test]
fn negative_s14_e4() {
    let rules = rewritten(
        Domain::Coop,
        |e| rejected(e, Reject::BadArgs),
        Outcome::Accepted,
    );
    assert_control("S14", "S14-E4", rules);
}

#[test]
fn negative_s14_e5() {
    let rules = rewritten(
        Domain::Coop,
        |e| matches!(e.envelope, Envelope::Submission(_)) && rejected(e, Reject::UnknownDomain),
        Outcome::Accepted,
    );
    assert_control("S14", "S14-E5", rules);
}

#[test]
fn negative_s14_e6() {
    let rules = rewritten(
        Domain::Main,
        |e| rejected(e, Reject::UnknownDomain),
        Outcome::Accepted,
    );
    assert_control("S14", "S14-E6", rules);
}

#[test]
fn negative_s15_e1() {
    let mut rules = NetRules::default();
    rules
        .reassignments
        .push(Box::new(|_, _, seen| seen.outbound.clear()));
    assert_control("S15", "S15-E1", rules);
}

#[test]
fn negative_s15_e2() {
    let mut rules = NetRules::default();
    rules.health.push(Box::new(|who, domain, health| {
        if who == Who::C && domain == "main" {
            health.state_digest[0] ^= 1;
        }
    }));
    assert_control("S15", "S15-E2", rules);
}

#[test]
fn negative_s15_e3() {
    // The bundle the participant hands out is made larger than the assign that carried it.
    let mut rules = NetRules::default();
    rules.evidence.push(Box::new(|_, _, bundle| {
        if let Some(bundle) = bundle {
            bundle.path.resize(1000, [0; 32]);
        }
    }));
    assert_control("S15", "S15-E3", rules);
}

#[test]
fn negative_s15_e4() {
    // One bit of the attestation inside the bundle the target was given.
    let mut rules = NetRules::default();
    rules.batches.push(Box::new(|domain, batches| {
        if domain != Domain::Main {
            return;
        }
        for entry in batches.iter_mut().flat_map(|b| b.entries.iter_mut()) {
            if let Envelope::Submission(s) = &mut entry.envelope
                && let Command::Assign { evidence, .. } = &mut s.command
            {
                evidence.attestation[0] ^= 1;
            }
        }
    }));
    assert_control("S15", "S15-E4", rules);
}

#[test]
fn negative_s15_e5() {
    let rules = rewritten(
        Domain::Main,
        |e| {
            matches!(&e.envelope, Envelope::Submission(s)
                if matches!(s.command, Command::Exercise { .. }))
        },
        Outcome::Rejected(Reject::ContractNotActive),
    );
    assert_control("S15", "S15-E5", rules);
}

/// Rules that report `becomes` for the `n`-th entry (from 0) of `domain` that `pick`
/// chooses.
fn rewritten_nth(domain: Domain, n: usize, pick: fn(&Entry) -> bool, becomes: Outcome) -> NetRules {
    let mut rules = NetRules::default();
    rules.batches.push(Box::new(move |d, batches| {
        if d != domain {
            return;
        }
        if let Some(entry) = batches
            .iter_mut()
            .flat_map(|b| b.entries.iter_mut())
            .filter(|e| pick(e))
            .nth(n)
        {
            entry.outcome = becomes.to_u8();
        }
    }));
    rules
}

fn bad_evidence(entry: &Entry) -> bool {
    rejected(entry, Reject::BadEvidence)
}

fn is_assign(entry: &Entry) -> bool {
    matches!(&entry.envelope, Envelope::Submission(s)
        if matches!(s.command, Command::Assign { .. }))
}

#[test]
fn negative_s16_e1() {
    let rules = rewritten(
        Domain::Coop,
        |e| rejected(e, Reject::ContractNotActive),
        Outcome::Accepted,
    );
    assert_control("S16", "S16-E1", rules);
}

#[test]
fn negative_s16_e2() {
    let rules = rewritten_nth(Domain::Main, 0, bad_evidence, Outcome::Accepted);
    assert_control("S16", "S16-E2", rules);
}

#[test]
fn negative_s16_e3() {
    let rules = rewritten_nth(Domain::Main, 2, bad_evidence, Outcome::Accepted);
    assert_control("S16", "S16-E3", rules);
}

#[test]
fn negative_s16_e4() {
    let rules = rewritten_nth(Domain::Main, 3, bad_evidence, Outcome::Accepted);
    assert_control("S16", "S16-E4", rules);
}

#[test]
fn negative_s16_e5() {
    let rules = rewritten_nth(Domain::Main, 4, bad_evidence, Outcome::Accepted);
    assert_control("S16", "S16-E5", rules);
}

#[test]
fn negative_s16_e6() {
    let rules = rewritten(
        Domain::Main,
        |e| rejected(e, Reject::Authorization),
        Outcome::Accepted,
    );
    assert_control("S16", "S16-E6", rules);
}

#[test]
fn negative_s16_e7() {
    let accepted = |e: &Entry| is_assign(e) && e.outcome() == Some(Outcome::Accepted);
    let rules = rewritten_nth(
        Domain::Main,
        0,
        accepted,
        Outcome::Rejected(Reject::BadEvidence),
    );
    assert_control("S16", "S16-E7", rules);
}

#[test]
fn negative_s16_e8() {
    let rules = rewritten(
        Domain::Main,
        |e| rejected(e, Reject::Replay),
        Outcome::Accepted,
    );
    assert_control("S16", "S16-E8", rules);
}

#[test]
fn negative_s16_e9() {
    // The first such rejection is the unassign whose evidence E4 uses; this is the second.
    let rules = rewritten_nth(
        Domain::Coop,
        1,
        |e| rejected(e, Reject::Authorization),
        Outcome::Accepted,
    );
    assert_control("S16", "S16-E9", rules);
}

#[test]
fn negative_s16_e10() {
    let rules = rewritten(
        Domain::Coop,
        |e| rejected(e, Reject::NotReassignable),
        Outcome::Accepted,
    );
    assert_control("S16", "S16-E10", rules);
}

#[test]
fn negative_s16_e11() {
    let rules = rewritten(
        Domain::Main,
        |e| rejected(e, Reject::UnknownParty),
        Outcome::Accepted,
    );
    assert_control("S16", "S16-E11", rules);
}

fn accepted_assign(entry: &Entry) -> bool {
    is_assign(entry) && entry.outcome() == Some(Outcome::Accepted)
}

fn is_settle(entry: &Entry) -> bool {
    matches!(&entry.envelope, Envelope::Submission(s)
        if matches!(&s.command, Command::Exercise { choice, .. } if choice == "Settle"))
}

#[test]
fn negative_s18_e1() {
    let rules = rewritten(
        Domain::Coop,
        |e| rejected(e, Reject::UnknownDomain),
        Outcome::Accepted,
    );
    assert_control("S18", "S18-E1", rules);
}

#[test]
fn negative_s18_e2() {
    let rules = rewritten_nth(
        Domain::Main,
        0,
        accepted_assign,
        Outcome::Rejected(Reject::BadEvidence),
    );
    assert_control("S18", "S18-E2", rules);
}

#[test]
fn negative_s18_e3() {
    let rules = rewritten_nth(
        Domain::Main,
        0,
        is_settle,
        Outcome::Rejected(Reject::ChoiceFailed),
    );
    assert_control("S18", "S18-E3", rules);
}

#[test]
fn negative_s18_e4() {
    let rules = rewritten_nth(
        Domain::Coop,
        0,
        accepted_assign,
        Outcome::Rejected(Reject::BadEvidence),
    );
    assert_control("S18", "S18-E4", rules);
}

#[test]
fn negative_s18_e5() {
    // `bank` is made to show an Iou nobody issued.
    let mut rules = NetRules::default();
    rules.contracts.push(Box::new(|_, domain, list| {
        if domain != "bank" {
            return;
        }
        if let Some(mut extra) = list.first().cloned() {
            extra.id = ContractId([9; 32]);
            list.push(extra);
        } else {
            list.push(ContractView {
                id: ContractId([9; 32]),
                template: "Iou".into(),
                args: IouArgs {
                    issuer: PartyId([1; 32]),
                    owner: PartyId([1; 32]),
                    amount: 1,
                }
                .to_bytes(),
                signatories: Vec::new(),
                observers: Vec::new(),
                created_at: 0,
            });
        }
    }));
    assert_control("S18", "S18-E5", rules);
}

#[test]
fn negative_s18_e6() {
    let rules = rewritten(
        Domain::Main,
        |e| is_settle(e) && rejected(e, Reject::ChoiceFailed),
        Outcome::Accepted,
    );
    assert_control("S18", "S18-E6", rules);
}

fn refused_assign(entry: &Entry) -> bool {
    is_assign(entry) && rejected(entry, Reject::QuantumDay)
}

fn accepted_unassign(entry: &Entry) -> bool {
    matches!(&entry.envelope, Envelope::Submission(s)
        if matches!(s.command, Command::Unassign { .. }))
        && entry.outcome() == Some(Outcome::Accepted)
}

/// The `nth` health answer (from 1) `who` gives for `domain` is altered.
fn health_altered(who: Who, domain: &'static str, nth: u32) -> NetRules {
    let mut rules = NetRules::default();
    let mut seen = 0;
    rules.health.push(Box::new(move |asked, of, health| {
        if asked == who && of == domain {
            seen += 1;
            if seen == nth {
                health.state_digest[0] ^= 1;
            }
        }
    }));
    rules
}

#[test]
fn negative_s19_e1() {
    let rules = rewritten_nth(Domain::Main, 0, refused_assign, Outcome::Accepted);
    assert_control("S19", "S19-E1", rules);
}

#[test]
fn negative_s19_e2() {
    let rules = rewritten(
        Domain::Main,
        |e| rejected(e, Reject::Replay),
        Outcome::Accepted,
    );
    assert_control("S19", "S19-E2", rules);
}

#[test]
fn negative_s19_e3() {
    // The digest of `coop` after the reclaim.
    assert_control("S19", "S19-E3", health_altered(Who::A, "coop", 2));
}

#[test]
fn negative_s19_e4() {
    let rules = rewritten(
        Domain::Coop,
        |e| rejected(e, Reject::ContractNotActive),
        Outcome::Accepted,
    );
    assert_control("S19", "S19-E4", rules);
}

#[test]
fn negative_s19_e5() {
    // The third unassign `coop` accepts is the post-quantum one of the first contract.
    let rules = rewritten_nth(
        Domain::Coop,
        2,
        accepted_unassign,
        Outcome::Rejected(Reject::QuantumDay),
    );
    assert_control("S19", "S19-E5", rules);
}

#[test]
fn negative_s19_e6() {
    let rules = rewritten_nth(Domain::Main, 1, refused_assign, Outcome::Accepted);
    assert_control("S19", "S19-E6", rules);
}

#[test]
fn negative_s19_e7() {
    let mut rules = NetRules::default();
    rules.quantum_day.push(Box::new(|domain, outcome| {
        if domain == Domain::Coop {
            *outcome = Outcome::Rejected(Reject::Governance);
        }
    }));
    assert_control("S19", "S19-E7", rules);
}

#[test]
fn negative_s19_e8() {
    // The digest of `main` after its day took effect.
    assert_control("S19", "S19-E8", health_altered(Who::C, "main", 2));
}

#[test]
fn negative_s21_e1() {
    let mut rules = NetRules::default();
    rules
        .reassignments
        .push(Box::new(|_, _, seen| seen.outbound.clear()));
    assert_control("S21", "S21-E1", rules);
}

#[test]
fn negative_s21_e2() {
    let rules = rewritten(
        Domain::Coop,
        |e| rejected(e, Reject::BadEvidence),
        Outcome::Accepted,
    );
    assert_control("S21", "S21-E2", rules);
}

#[test]
fn negative_s21_e3() {
    let rules = rewritten_nth(
        Domain::Main,
        0,
        accepted_assign,
        Outcome::Rejected(Reject::UnknownDomain),
    );
    assert_control("S21", "S21-E3", rules);
}

/// S17 runs over compose only. Its judgement is a function of what it observed, so its
/// controls alter a recording of a real run.
fn judged(alter: impl FnOnce(&mut Observations)) -> Vec<String> {
    let recording = include_str!("fixtures/S17.observations.json");
    let mut observed = Observations::from_json(recording).unwrap();
    alter(&mut observed);
    let mut t = Transcript::with_title("S17", s17::TITLE);
    t.register_assertions(s17::ASSERTIONS);
    s17::judge(&observed, &mut t);
    let passed = t.finish();
    let dir = tempfile::tempdir().unwrap();
    t.write_to(dir.path()).unwrap();
    let run = common::tampered("S17", dir.path(), passed);
    assert_eq!(run.passed, run.failed.is_empty());
    run.failed
}

#[test]
fn negative_s17_e1() {
    assert!(judged(|_| ()).is_empty(), "the recording passes untouched");
    // A second assign, as a resume that did not look would send.
    let failed = judged(|o| o.assign_outcomes.push(Outcome::Accepted.to_u8()));
    assert_eq!(failed, ["S17-E1"]);
    // No restart: nothing was shown.
    assert_eq!(judged(|o| o.reanchors = 0), ["S17-E1"]);
}

#[test]
fn negative_s17_e2() {
    let failed = judged(|o| o.active_on.push("coop".to_string()));
    assert_eq!(failed, ["S17-E2"]);
}

// ---- S26: a tributary on one profile, a confluence on another -----------------------------

#[test]
fn negative_s26_e1() {
    // `main` is reported to have refused M's registration.
    let rules = rewritten(
        Domain::Main,
        |e| matches!(&e.envelope, Envelope::PartyRegistration(r) if r.label == "M"),
        Outcome::Rejected(Reject::Duplicate),
    );
    assert_control("S26", "S26-E1", rules);
}

#[test]
fn negative_s26_e2() {
    let mut rules = NetRules::default();
    rules.links.push(Box::new(|_, domain, links| {
        if domain == "main" {
            for link in links.iter_mut() {
                link.ordering_alg.push('x');
            }
        }
    }));
    assert_control("S26", "S26-E2", rules);
}

#[test]
fn negative_s26_e3() {
    // The assignment of M's contract is reported refused.
    let rules = rewritten(
        Domain::Main,
        |e| {
            e.outcome() == Some(Outcome::Accepted)
                && matches!(&e.envelope, Envelope::Submission(s)
                    if matches!(s.command, Command::Assign { .. }))
        },
        Outcome::Rejected(Reject::Duplicate),
    );
    assert_control("S26", "S26-E3", rules);
}

#[test]
fn negative_s26_e4() {
    // `main` is reported to have taken the root it does not accept.
    let rules = rewritten(
        Domain::Main,
        |e| matches!(e.envelope, Envelope::PartyRegistration(_)) && rejected(e, Reject::Algorithm),
        Outcome::Accepted,
    );
    assert_control("S26", "S26-E4", rules);
}
