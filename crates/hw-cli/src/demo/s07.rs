// SPDX-License-Identifier: Apache-2.0

//! S7: lanes, pipelining and an abandoned submission (`docs/scenarios.md`).

use super::env::{DemoEnv, Who, entries, find_entry, submission_entry};
use super::transcript::Transcript;
use super::{Run, Scenario, Topology, iou_create, new_party};
use crate::client::{ApiError, CommandRequest, SubmissionView};
use hw_contracts::iou::TransferArgs;
use hw_participant::LaneRequest;
use hw_types::canon::from_bytes;
use hw_types::ids::{ContractId, SubmissionId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

pub const ID: &str = "S7";
pub const TITLE: &str = "lanes, pipelining and an abandoned submission";
/// The drop hook: the first lane to sign index 121 (see the file).
pub const SETTINGS: &str = include_str!("../../../../deploy/scenarios/S7.env");
/// One assertion per `Expect:` line of scenarios.md S7, in order.
pub const ASSERTIONS: &[&str] = &["S7-E1", "S7-E2", "S7-E3", "S7-E4", "S7-E5"];

/// scenarios.md S7: A submits 400 creates.
const CREATES: usize = 400;
/// Transfers sent after the hook has fired, so later submissions pile onto the
/// lane whose predecessor was dropped (scenario data, not a tunable).
const SENDS_AFTER_HOLD: usize = 24;
/// Rounds of ordering after the last send, enough for the holder rule to
/// re-anchor and for the re-signed commands to be sequenced.
const FINAL_SETTLES: usize = 3;
const AMOUNT: u64 = 1;

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        topology: Topology::Single,
        run: Run::Single(run),
    }
}

/// Send, ordering first whenever every lane is at its pipeline depth.
fn send(env: &mut dyn DemoEnv, who: Who, req: &CommandRequest) -> Result<SubmissionId, String> {
    loop {
        match env.participant(who).submit_command(req) {
            Ok(sid) => return Ok(sid),
            Err(ApiError::Busy) => env.settle(),
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn outcome_of(env: &mut dyn DemoEnv, sid: SubmissionId) -> Option<Outcome> {
    match env.participant(Who::A).submission(sid) {
        Ok(SubmissionView::Done { outcome, .. }) => Some(outcome),
        _ => None,
    }
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let lanes = env.config().lane.lanes_per_party;
    let a = new_party(env, Who::A, "A")?;
    let b = new_party(env, Who::B, "B")?;
    let lane_ids = env
        .participant(Who::A)
        .create_lanes(
            a,
            &LaneRequest {
                count: lanes,
                ..LaneRequest::default()
            },
        )
        .map_err(|e| e.to_string())?;
    env.settle();
    t.measured_count("lanes", lane_ids.len() as u64);
    t.measured_count(
        "pipeline_depth",
        u64::from(env.config().lane.pipeline_depth),
    );

    // Step 1: 400 creates, as fast as the participant allows.
    let mut creates = Vec::new();
    for _ in 0..CREATES {
        creates.push(send(
            env,
            Who::A,
            &CommandRequest::new(a, iou_create(a, a, AMOUNT)),
        )?);
    }
    env.settle();
    let accepted = creates
        .iter()
        .filter(|s| outcome_of(env, **s) == Some(Outcome::Accepted))
        .count();
    t.measured_text("creates_accepted", &format!("{accepted} of {CREATES}"));
    t.assert_that("S7-E1", accepted == CREATES, "all creates are accepted");
    let listing = env
        .participant(Who::A)
        .lanes(a)
        .map_err(|e| e.to_string())?;
    for l in &listing.lanes {
        t.measured_count("lane_uses", l.uses);
    }
    t.assert_that(
        "S7-E1",
        listing.lanes.len() == lane_ids.len() && listing.lanes.iter().all(|l| l.uses > 0),
        "every lane was used",
    );
    let mut seen = BTreeSet::new();
    let mut duplicate = false;
    for l in entries(env) {
        if let (Envelope::Submission(s), true) = (&l.entry.envelope, l.outcome().is_accepted()) {
            for au in &s.authorizations {
                duplicate |= !seen.insert((au.delegation_id, au.index));
            }
        }
    }
    t.assert_that(
        "S7-E1",
        !duplicate,
        "no lane has two accepted submissions with the same index",
    );

    // Step 2: transfers in pipelined bursts until the hook holds one back, then a
    // few more so later submissions follow it on the same lane.
    let mut owned: Vec<ContractId> = env
        .participant(Who::A)
        .contracts(Some("Iou"), Some(a))
        .map_err(|e| e.to_string())?
        .iter()
        .map(|c| c.id)
        .collect();
    let mut transfers: Vec<SubmissionId> = Vec::new();
    let mut after_hold = 0usize;
    while let Some(contract) = owned.pop() {
        let command = Command::Exercise {
            contract_id: contract,
            choice: "Transfer".into(),
            args: TransferArgs { new_owner: b }.to_bytes(),
        };
        transfers.push(send(env, Who::A, &CommandRequest::new(a, command))?);
        let held = !env
            .participant(Who::A)
            .held()
            .map_err(|e| e.to_string())?
            .is_empty();
        if held {
            after_hold += 1;
            if after_hold >= SENDS_AFTER_HOLD {
                break;
            }
        }
    }
    for _ in 0..FINAL_SETTLES {
        env.settle();
    }
    t.measured_count("transfers_sent", transfers.len() as u64);

    let held = env.participant(Who::A).held().map_err(|e| e.to_string())?;
    t.expect(held.len() == 1, "the hook held back exactly one submission");
    let held_bytes = held.first().ok_or("the hook never fired")?.clone();
    let (held_sid, bad_lane, held_index) =
        match from_bytes::<Envelope>(&held_bytes, u32::MAX).map_err(|e| format!("{e:?}"))? {
            Envelope::Submission(s) => (
                s.submission_id,
                s.authorizations[0].delegation_id,
                s.authorizations[0].index,
            ),
            _ => return Err("the held envelope is not a submission".into()),
        };
    t.measured_count("held_index", held_index);

    // Later submissions on that lane are mismatches.
    let later: Vec<_> = entries(env)
        .into_iter()
        .filter(|l| match &l.entry.envelope {
            Envelope::Submission(s) => s
                .authorizations
                .iter()
                .any(|x| x.delegation_id == bad_lane && x.index > held_index),
            _ => false,
        })
        .collect();
    // How many submissions followed the dropped one on its lane depends on how the
    // batches fell in time, so the lines about them differ between environments.
    t.env_dependent(|t| {
        t.measured_count("later_submissions_on_the_lane", later.len() as u64);
    });
    t.expect(
        !later.is_empty(),
        "submissions followed the dropped one on its lane",
    );
    t.env_dependent(|t| {
        for l in &later {
            t.event(l.entry.record_time, "Iou.Transfer after the dropped index");
            t.outcome(l.entry.record_time, &l.outcome(), l.height);
        }
    });
    t.assert_that(
        "S7-E2",
        later
            .iter()
            .all(|l| l.outcome() == Outcome::Rejected(Reject::CommitmentMismatch)),
        "every later submission on that lane is a commitment mismatch",
    );

    // The participant stops using the lane and supersedes it.
    let first_mismatch = later
        .iter()
        .map(|l| l.entry.record_time)
        .min()
        .ok_or("no mismatch found")?;
    let superseding = find_entry(
        env,
        |e| matches!(e, Envelope::Delegation(d) if d.supersedes == Some(bad_lane)),
    )
    .ok_or("no delegation supersedes the failed lane")?;
    t.event(
        superseding.entry.record_time,
        "Delegation party=A supersedes the failed lane",
    );
    t.outcome(
        superseding.entry.record_time,
        &superseding.outcome(),
        superseding.height,
    );
    t.assert_outcome(
        "S7-E3",
        &superseding.outcome(),
        &Outcome::Accepted,
        "the superseding delegation",
    );
    let gap = superseding.entry.record_time.saturating_sub(first_mismatch);
    t.measured_duration("first_mismatch_to_supersession_micros", gap, "");
    t.expect(
        superseding.entry.record_time > first_mismatch,
        "the superseding delegation follows the first mismatch",
    );
    let status = env
        .participant(Who::A)
        .lanes(a)
        .map_err(|e| e.to_string())?
        .lanes
        .iter()
        .find(|l| l.id == bad_lane)
        .map(|l| l.status.clone())
        .unwrap_or_default();
    t.assert_that("S7-E3", status == "revoked", "the failed lane is revoked");

    // A late delivery of the dropped submission.
    env.submit_raw(&held_bytes)?;
    env.settle();
    let late = submission_entry(env, &held_sid).ok_or("the late delivery was not sequenced")?;
    t.event(
        late.entry.record_time,
        "Iou.Transfer late delivery of the dropped submission",
    );
    t.outcome(late.entry.record_time, &late.outcome(), late.height);
    t.assert_outcome(
        "S7-E4",
        &late.outcome(),
        &Outcome::Rejected(Reject::Revoked),
        "the late delivery",
    );

    // Every command that failed was re-signed on another lane and accepted.
    let mut failed: Vec<SubmissionId> = transfers
        .iter()
        .copied()
        .filter(|s| outcome_of(env, *s) == Some(Outcome::Rejected(Reject::CommitmentMismatch)))
        .collect();
    failed.push(held_sid);
    // One command per later submission, plus the dropped one.
    t.env_dependent(|t| t.measured_count("failed_commands", failed.len() as u64));
    let mut resigned = 0usize;
    let mut resigned_ok = 0usize;
    for sid in &failed {
        let again = match env
            .participant(Who::A)
            .submission(*sid)
            .map_err(|e| e.to_string())?
        {
            SubmissionView::Pending { resubmitted_as } => resubmitted_as,
            SubmissionView::Done { resubmitted_as, .. } => resubmitted_as,
        };
        if let Some(new) = again {
            resigned += 1;
            resigned_ok += usize::from(outcome_of(env, new) == Some(Outcome::Accepted));
        }
    }
    t.env_dependent(|t| {
        t.measured_text("resigned", &format!("{resigned} of {}", failed.len()));
    });
    t.assert_that(
        "S7-E5",
        resigned == failed.len(),
        "every failed command was re-signed",
    );
    t.assert_that(
        "S7-E5",
        resigned_ok == failed.len(),
        "every re-signed command was accepted",
    );

    let active = env
        .participant(Who::A)
        .contracts(Some("Iou"), None)
        .map_err(|e| e.to_string())?
        .len();
    t.measured_count("active_contracts", active as u64);
    t.assert_that(
        "S7-E5",
        active == CREATES,
        "the final active contract count is 400",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
