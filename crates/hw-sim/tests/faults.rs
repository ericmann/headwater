// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_ledger::Canonical;
use hw_participant::{LaneKind, LaneRequest};
use hw_sim::faults::HOLD_MAX_STEPS;
use hw_sim::{AssignFault, Fault, FaultPlan, Params, RunResult, World, run};
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::{Outcome, Reject};
use std::sync::Arc;

fn go(seed: u64, steps: u64, rate: u32) -> RunResult {
    let dir = tempfile::tempdir().unwrap();
    run(
        seed,
        &Params {
            steps,
            parties: 4,
            fault_rate_ppm: rate,
            domains: 1,
            genesis_version: 1,
        },
        &Config::default(),
        Arc::new(Canonical),
        dir.path(),
    )
}

/// The outcomes of every entry that carries submission `id`, in log order.
fn outcomes_of(world: &World, id: &SubmissionId) -> Vec<Outcome> {
    world
        .batches()
        .iter()
        .flat_map(|b| b.entries.iter())
        .filter(|e| matches!(&e.envelope, Envelope::Submission(s) if s.submission_id == *id))
        .map(|e| e.outcome().unwrap())
        .collect()
}

/// A world whose participant 0 has one registered party and one open chain lane.
fn ready_world(parties: usize) -> (World, PartyId, DelegationId, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut w = World::new(
        3,
        Config::default(),
        parties,
        Arc::new(Canonical),
        dir.path(),
    )
    .unwrap();
    let party = w.node(0).create_party("a").unwrap();
    w.advance_ms(10);
    w.tick().unwrap();
    w.sync_all().unwrap();
    let lanes = w
        .node(0)
        .create_lanes(
            party,
            LaneRequest {
                count: 1,
                kind: Some(LaneKind::Chain),
                ..LaneRequest::default()
            },
        )
        .unwrap();
    w.advance_ms(10);
    w.tick().unwrap();
    w.sync_all().unwrap();
    (w, party, lanes[0], dir)
}

fn iou(party: PartyId, amount: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: party,
            owner: party,
            amount,
        }
        .to_bytes(),
    }
}

/// Submit one command on `lane` with participant 0's link open to faults.
fn submit(w: &mut World, party: PartyId, lane: DelegationId, amount: u64) -> SubmissionId {
    w.set_gate(0, true).unwrap();
    let sid = w
        .node(0)
        .submit_command(party, iou(party, amount), Vec::new(), None, Some(lane))
        .unwrap();
    w.set_gate(0, false).unwrap();
    sid
}

#[test]
fn zero_rate_injects_nothing() {
    let mut plan = FaultPlan::new(5, 0, 4, 8);
    for _ in 0..5_000 {
        assert!(plan.roll().is_empty());
    }
    let r = go(6, 40, 0);
    assert!(r.violations.is_empty(), "{:?}", r.violations);
    assert!(r.faults.is_empty());
    // A world with nothing injected passes everything through.
    let (mut w, party, lane, _dir) = ready_world(2);
    let sid = submit(&mut w, party, lane, 5);
    assert!(w.take_applied(0).unwrap().is_empty());
    w.tick().unwrap();
    assert_eq!(outcomes_of(&w, &sid), vec![Outcome::Accepted]);
}

#[test]
fn fault_rolls_are_deterministic_for_a_seed() {
    let rolls = |seed: u64| -> Vec<Vec<hw_sim::Planned>> {
        let mut p = FaultPlan::new(seed, 100_000, 4, 8);
        (0..3_000).map(|_| p.roll()).collect()
    };
    assert_eq!(rolls(9), rolls(9));
    assert_ne!(rolls(9), rolls(10));
    let all: Vec<_> = rolls(9).into_iter().flatten().collect();
    let names: std::collections::BTreeSet<&str> = all.iter().map(|p| p.fault.name()).collect();
    assert_eq!(names.len(), Fault::KINDS, "{names:?}");
    for p in &all {
        assert!(p.participant < 4);
        match p.fault {
            Fault::HoldLate { steps } => assert!((1..=HOLD_MAX_STEPS).contains(&steps)),
            Fault::FeedDelay { batches } => assert!((1..=8).contains(&batches)),
            _ => {}
        }
    }
    // About a tenth of the steps roll a given kind.
    let drops = all.iter().filter(|p| p.fault == Fault::Drop).count();
    assert!((150..450).contains(&drops), "{drops}");
}

#[test]
fn a_dropped_submission_is_recovered_or_recorded() {
    let (mut w, party, lane, _dir) = ready_world(2);
    w.inject(0, Fault::Drop).unwrap();
    let sid = submit(&mut w, party, lane, 5);
    assert_eq!(w.take_applied(0).unwrap(), vec![Fault::Drop]);
    w.tick().unwrap();
    assert!(
        outcomes_of(&w, &sid).is_empty(),
        "the sequencer never saw it"
    );

    // In whole runs every drop is in the fault log, with the submission it discarded, and
    // that submission is in no batch.
    let mut dropped = 0;
    for seed in 0..4 {
        let r = go(seed, 120, 120_000);
        assert!(r.violations.is_empty(), "seed {seed}: {:?}", r.violations);
        for f in r.faults.iter().filter(|f| f.kind == "drop") {
            dropped += 1;
            let intent = r.intents.iter().find(|i| i.step_no == f.step_no).unwrap();
            for sid in &intent.submissions {
                let seen = r.batches.iter().flat_map(|b| b.entries.iter()).any(
                    |e| matches!(&e.envelope, Envelope::Submission(s) if s.submission_id == *sid),
                );
                assert!(!seen, "a dropped submission was sequenced");
            }
        }
    }
    assert!(dropped > 0, "no run dropped anything");
}

#[test]
fn a_duplicate_delivery_is_never_accepted_twice() {
    let (mut w, party, lane, _dir) = ready_world(2);
    w.inject(0, Fault::Duplicate).unwrap();
    let sid = submit(&mut w, party, lane, 5);
    assert_eq!(w.take_applied(0).unwrap(), vec![Fault::Duplicate]);
    w.tick().unwrap();
    let got = outcomes_of(&w, &sid);
    assert_eq!(got.len(), 2, "delivered twice: {got:?}");
    assert_eq!(
        got.iter().filter(|o| **o == Outcome::Accepted).count(),
        1,
        "{got:?}"
    );

    // And across whole runs no submission id is accepted twice.
    for seed in 0..4 {
        let r = go(seed, 120, 120_000);
        assert!(r.violations.is_empty(), "seed {seed}: {:?}", r.violations);
        let mut accepted = std::collections::BTreeMap::new();
        for e in r.batches.iter().flat_map(|b| b.entries.iter()) {
            if let Envelope::Submission(s) = &e.envelope
                && e.outcome() == Some(Outcome::Accepted)
            {
                *accepted.entry(s.submission_id).or_insert(0) += 1;
            }
        }
        assert!(accepted.values().all(|n| *n == 1), "seed {seed}");
    }
}

#[test]
fn a_late_delivery_after_supersession_is_rejected() {
    let (mut w, party, lane, _dir) = ready_world(2);
    w.inject(0, Fault::HoldLate { steps: 3 }).unwrap();
    let sid = submit(&mut w, party, lane, 5);
    assert_eq!(w.take_applied(0).unwrap().len(), 1);
    // Not delivered yet: the lane is revoked first.
    assert_eq!(w.release_due(1, false).unwrap(), 0);
    w.node(0).revoke(party, lane).unwrap();
    w.advance_ms(10);
    w.tick().unwrap();
    w.sync_all().unwrap();
    assert!(outcomes_of(&w, &sid).is_empty());
    // Now the network delivers it.
    assert_eq!(w.release_due(3, false).unwrap(), 1);
    w.tick().unwrap();
    assert_eq!(
        outcomes_of(&w, &sid),
        vec![Outcome::Rejected(Reject::Revoked)]
    );
}

#[test]
fn a_participant_with_a_delayed_feed_catches_up_to_the_header_digest() {
    let (mut w, _party, _lane, _dir) = ready_world(3);
    w.sync_all().unwrap();
    let before = w.node(1).height();
    w.inject(1, Fault::FeedDelay { batches: 3 }).unwrap();
    assert_eq!(w.take_applied(1).unwrap().len(), 1);
    // Participant 0 keeps making batches.
    let mut saw_lag = false;
    for round in 0..5 {
        w.node(0).create_party(&format!("x{round}")).unwrap();
        w.advance_ms(10);
        w.tick().unwrap();
        w.sync_all().unwrap();
        let head = w.batches().len() as u64;
        if round < 2 {
            assert_eq!(w.node(1).height(), before, "round {round}");
            saw_lag = true;
        }
        assert_eq!(w.node(0).height(), head);
    }
    assert!(saw_lag);
    let batches = w.batches();
    let head = batches.last().unwrap();
    assert_eq!(w.node(1).height(), head.header.height);
    assert_eq!(w.node(1).health().1, head.header.state_digest);
    assert!(!w.faults_pending());
}

#[test]
fn seeds_with_network_faults_hold_every_invariant() {
    let seeds: Vec<u64> = (0..8).collect();
    let results: Vec<RunResult> = std::thread::scope(|s| {
        let handles: Vec<_> = seeds
            .iter()
            .map(|seed| s.spawn(|| go(*seed, 250, 100_000)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut kinds = std::collections::BTreeSet::new();
    for r in &results {
        assert!(
            r.violations.is_empty(),
            "seed {}: {:?}",
            r.seed,
            r.violations
        );
        kinds.extend(r.faults.iter().map(|f| f.kind.clone()));
    }
    for kind in ["drop", "duplicate", "hold-late", "feed-delay"] {
        assert!(kinds.contains(kind), "no {kind} was injected: {kinds:?}");
    }
}

// ---- the assign faults, over runs of three domains --------------------------------------

/// A rate high enough that every kind fires within a few seeds.
const ASSIGN_FAULT_PPM: u32 = 60_000;

fn network_runs() -> &'static [RunResult] {
    static RUNS: std::sync::OnceLock<Vec<RunResult>> = std::sync::OnceLock::new();
    RUNS.get_or_init(|| {
        let threads: Vec<_> = [2u64, 3, 5, 8, 13, 21, 34, 55]
            .into_iter()
            .map(|seed| {
                std::thread::spawn(move || {
                    let dir = tempfile::tempdir().unwrap();
                    let params = Params {
                        steps: 450,
                        parties: 3,
                        fault_rate_ppm: ASSIGN_FAULT_PPM,
                        domains: 3,
                        genesis_version: 1,
                    };
                    run(
                        seed,
                        &params,
                        &Config::default(),
                        Arc::new(Canonical),
                        dir.path(),
                    )
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    })
}

/// The intents a fault of this name was recorded against, with the outcomes of their
/// submissions in the logs.
fn hit(name: &str) -> Vec<(&'static RunResult, &'static hw_sim::Intent, Vec<u8>)> {
    let mut out = Vec::new();
    for r in network_runs() {
        for f in r.faults.iter().filter(|f| f.kind == name) {
            let intent = &r.intents[(f.step_no - 1) as usize];
            let outcomes = r
                .batches
                .iter()
                .flat_map(|b| &b.entries)
                .filter(|e| match &e.envelope {
                    Envelope::Submission(s) => intent.submissions.contains(&s.submission_id),
                    _ => false,
                })
                .map(|e| e.outcome)
                .collect();
            out.push((r, intent, outcomes));
        }
    }
    out
}

#[test]
fn every_reassignment_fault_fires_over_the_multi_domain_seeds() {
    for r in network_runs() {
        assert!(
            r.violations.is_empty(),
            "seed {}: {:?}",
            r.seed,
            r.violations
        );
    }
    for fault in AssignFault::ALL {
        assert!(
            !hit(fault.name()).is_empty(),
            "{} never fired",
            fault.name()
        );
    }
}

#[test]
fn an_assign_to_the_wrong_domain_is_not_accepted() {
    let mut sequenced = 0;
    for (_, intent, outcomes) in hit(AssignFault::WrongDomain.name()) {
        assert!(!outcomes.contains(&0), "{:?}", intent.step);
        sequenced += outcomes.len();
    }
    assert!(sequenced > 0);
}

#[test]
fn a_crash_between_unassign_and_assign_loses_nothing() {
    let mut accepted = 0;
    for (r, intent, outcomes) in hit(AssignFault::CrashBefore.name()) {
        // Another fault on the same step (a drop, a withheld feed) is its own story.
        let other = r.faults.iter().any(|f| {
            f.step_no == intent.step_no
                && f.kind != AssignFault::CrashBefore.name()
                && f.kind != "restart-participant"
        });
        if intent.expect == hw_sim::Expect::Accepted && !other {
            assert_eq!(
                outcomes.iter().filter(|o| **o == 0).count(),
                1,
                "seed {}: {:?}",
                r.seed,
                intent.step
            );
            accepted += 1;
        }
    }
    assert!(accepted > 0);
}

#[test]
fn a_quantum_day_between_refuses_a_classical_assign() {
    let refused = Outcome::Rejected(Reject::QuantumDay).to_u8();
    let mut seen = 0;
    for (_, intent, outcomes) in hit(AssignFault::QuantumDayBetween.name()) {
        if intent.expect == hw_sim::Expect::Rejected(Reject::QuantumDay) {
            assert!(!outcomes.contains(&0), "{:?}", intent.step);
            seen += usize::from(outcomes.contains(&refused));
        }
    }
    assert!(seen > 0);
}
