// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_ledger::Canonical;
use hw_participant::{LaneKind, LaneRequest, SubmissionStatus, SubmitError};
use hw_sim::{Params, RunResult, World, run};
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::Outcome;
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

fn step(w: &mut World) {
    w.advance_ms(10);
    w.tick().unwrap();
    w.sync_all().unwrap();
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
    step(&mut w);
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
    step(&mut w);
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

fn outcomes_of(w: &World, id: &SubmissionId) -> Vec<Outcome> {
    w.batches()
        .iter()
        .flat_map(|b| b.entries.iter())
        .filter(|e| matches!(&e.envelope, Envelope::Submission(s) if s.submission_id == *id))
        .map(|e| e.outcome().unwrap())
        .collect()
}

#[test]
fn a_restarted_participant_reports_the_header_digest_at_every_height() {
    let (mut w, party, lane, _dir) = ready_world(2);
    for amount in 1..=5u64 {
        w.node(0)
            .submit_command(party, iou(party, amount), Vec::new(), None, Some(lane))
            .unwrap();
        step(&mut w);
        let batches = w.batches();
        let height = batches.len() as u64;
        for i in 0..2 {
            w.restart_participant(i).unwrap();
            let (h, digest) = w.node(i).health();
            assert_eq!(h, height, "participant {i}");
            assert_eq!(
                digest,
                batches[height as usize - 1].header.state_digest,
                "participant {i} at height {height}"
            );
        }
    }
    // The digest covers contracts: it is not the empty store's.
    let last = w.batches().last().unwrap().header.state_digest;
    let first = w.batches()[0].header.state_digest;
    assert_ne!(last, first);
}

#[test]
fn a_restarted_participant_can_submit_again() {
    let (mut w, party, lane, _dir) = ready_world(2);
    w.node(0)
        .submit_command(party, iou(party, 1), Vec::new(), None, Some(lane))
        .unwrap();
    step(&mut w);
    w.restart_participant(0).unwrap();
    // It supersedes its open chain lane at the next sync, then uses the new one.
    let mut sid = None;
    for _ in 0..8 {
        step(&mut w);
        match w
            .node(0)
            .submit_command(party, iou(party, 2), Vec::new(), None, None)
        {
            Ok(id) => {
                sid = Some(id);
                break;
            }
            Err(SubmitError::Busy) => continue,
            Err(e) => panic!("{e}"),
        }
    }
    let sid = sid.expect("the restarted participant never found a lane");
    step(&mut w);
    assert_eq!(outcomes_of(&w, &sid), vec![Outcome::Accepted]);
    assert!(matches!(
        w.node(0).submission(&sid),
        SubmissionStatus::Done {
            outcome: Outcome::Accepted,
            ..
        }
    ));
}

#[test]
fn a_restarted_sequencer_continues_without_a_gap_or_a_duplicate_height() {
    let (mut w, party, lane, _dir) = ready_world(2);
    for round in 0..3 {
        w.node(0)
            .submit_command(party, iou(party, round + 1), Vec::new(), None, Some(lane))
            .unwrap();
        step(&mut w);
        w.restart_sequencer().unwrap();
    }
    step(&mut w);
    let batches = w.batches();
    assert!(batches.len() >= 5);
    for (i, b) in batches.iter().enumerate() {
        assert_eq!(b.header.height, i as u64 + 1, "heights are consecutive");
    }
    // The log on disk is the same list, and the participants kept up.
    assert_eq!(
        hw_sequencer::log::read_batches(w.log_path()).unwrap(),
        batches
    );
    for i in 0..2 {
        assert_eq!(w.node(i).height(), batches.len() as u64);
    }
}

#[test]
fn record_time_stays_increasing_across_a_sequencer_restart() {
    let (mut w, party, lane, _dir) = ready_world(2);
    w.node(0)
        .submit_command(party, iou(party, 1), Vec::new(), None, Some(lane))
        .unwrap();
    w.advance_ms(10);
    w.tick().unwrap();
    // The clock does not move across the restart.
    w.restart_sequencer().unwrap();
    w.node(0).create_party("again").unwrap();
    w.tick().unwrap().expect("a batch after the restart");
    w.sync_all().unwrap();
    let times: Vec<u64> = w
        .batches()
        .iter()
        .flat_map(|b| b.entries.iter().map(|e| e.record_time))
        .collect();
    assert!(times.len() >= 4);
    assert!(
        times.windows(2).all(|p| p[0] < p[1]),
        "record times are strictly increasing: {times:?}"
    );
}

#[test]
fn a_queue_lost_at_a_sequencer_restart_is_recovered_or_recorded() {
    let (mut w, party, lane, _dir) = ready_world(2);
    // Left to the participant to place, so the holder rule applies to it.
    let _ = lane;
    let sid = w
        .node(0)
        .submit_command(party, iou(party, 7), Vec::new(), None, None)
        .unwrap();
    // The command is in the queue; the restart loses it, and says so.
    let lost = w.restart_sequencer().unwrap();
    assert!(lost >= 1, "the queue held the command");
    assert!(w.queued().is_empty());
    assert!(w.tick().unwrap().is_none());
    assert!(outcomes_of(&w, &sid).is_empty());

    // The participant sees its command go stale and signs it again on a new lane.
    let window = w.config().submit.max_sequencing_ms;
    w.advance_ms(window + 100);
    let mut recovered = None;
    for round in 0..12 {
        w.node(1).create_party(&format!("tick{round}")).unwrap();
        step(&mut w);
        if let Some(next) = w.node(0).resubmitted_as(&sid) {
            step(&mut w);
            if outcomes_of(&w, &next) == vec![Outcome::Accepted] {
                recovered = Some(next);
                break;
            }
        }
    }
    assert!(
        recovered.is_some(),
        "the holder rule did not recover the lost command"
    );
}

#[test]
fn no_accepted_submission_is_lost_across_restarts() {
    let (mut w, party, lane, _dir) = ready_world(2);
    let mut accepted = Vec::new();
    for amount in 1..=4u64 {
        let sid = w
            .node(0)
            .submit_command(party, iou(party, amount), Vec::new(), None, Some(lane))
            .unwrap();
        step(&mut w);
        accepted.push(sid);
        if amount % 2 == 0 {
            w.restart_sequencer().unwrap();
        } else {
            w.restart_participant(0).unwrap();
            w.restart_participant(1).unwrap();
        }
    }
    step(&mut w);
    for sid in &accepted {
        assert_eq!(outcomes_of(&w, sid), vec![Outcome::Accepted]);
    }
    // And across a whole run with restarts, the log is whole.
    let r = go(5, 150, 100_000);
    assert!(r.violations.is_empty(), "{:?}", r.violations);
    assert!(
        r.faults.iter().any(|f| f.kind == "restart-sequencer"),
        "the run restarted the sequencer"
    );
    for (i, b) in r.batches.iter().enumerate() {
        assert_eq!(b.header.height, i as u64 + 1);
    }
}

#[test]
fn seeds_with_every_fault_hold_every_invariant() {
    let seeds: Vec<u64> = (0..8).collect();
    let results: Vec<RunResult> = std::thread::scope(|s| {
        let handles: Vec<_> = seeds
            .iter()
            .map(|seed| s.spawn(move || go(*seed, 250, 100_000)))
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
    for kind in [
        "drop",
        "duplicate",
        "hold-late",
        "feed-delay",
        "restart-participant",
        "restart-sequencer",
    ] {
        assert!(kinds.contains(kind), "no {kind} was injected: {kinds:?}");
    }
}
