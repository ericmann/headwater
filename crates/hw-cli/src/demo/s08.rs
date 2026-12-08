// SPDX-License-Identifier: Apache-2.0

//! S8: quantum day (`docs/scenarios.md`). Governance schedules the day classical
//! keys stop counting; the contract store is untouched by it.

use super::env::{DemoEnv, Located, Who, find_entry, submission_entry};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology, iou_create, new_party, submit_and_read};
use crate::client::CommandRequest;
use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_ledger::hashes::delegation_id;
use hw_participant::{LaneKind, LaneRequest};
use hw_types::canon::to_bytes;
use hw_types::ids::{ContractId, DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S8";
pub const TITLE: &str = "quantum day";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S8, in order.
pub const ASSERTIONS: &[&str] = &["S8-E1", "S8-E2", "S8-E3", "S8-E4", "S8-E5", "S8-E6"];

/// scenarios.md S8: the effective time is `quantum_day.min_notice_ms` plus one second.
pub(crate) const NOTICE_MARGIN_MS: u64 = 1_000;
/// How far past the effective time the scenario waits before its post-cutover steps.
const PAST_EFFECTIVE_MS: u64 = 500;
/// scenarios.md S8: every party holds an `Iou` of this amount.
const AMOUNT: u64 = 100;
const MICROS_PER_MS: u64 = 1_000;
/// Rounds the scenario waits for a participant to be ready to sign.
const READY_ROUNDS: u32 = 40;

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

/// The effective time for a record scheduled now: notice plus one second.
pub(crate) fn effective_after_notice(env: &mut dyn DemoEnv, extra_ms: u64) -> u64 {
    let notice_ms = env.config().quantum_day.min_notice_ms;
    env.now_micros() + (notice_ms + extra_ms) * MICROS_PER_MS
}

/// Let the environment's clock pass `target` (microseconds) by `past_ms`.
pub(crate) fn wait_until(env: &mut dyn DemoEnv, target: u64, past_ms: u64) {
    let now = env.now_micros();
    let ms = target.saturating_sub(now) / MICROS_PER_MS + past_ms;
    env.wait_ms(ms);
}

pub(crate) fn transfer_command(contract: ContractId, to: PartyId) -> Command {
    Command::Exercise {
        contract_id: contract,
        choice: "Transfer".into(),
        args: TransferArgs { new_owner: to }.to_bytes(),
    }
}

/// The active `Iou { issuer, owner, AMOUNT }` as the issuer's participant sees it.
fn find_iou(
    env: &mut dyn DemoEnv,
    issuer: PartyId,
    owner: PartyId,
    amount: u64,
) -> Result<ContractId, String> {
    let want = IouArgs {
        issuer,
        owner,
        amount,
    }
    .to_bytes();
    env.participant(Who::A)
        .contracts(Some("Iou"), Some(issuer))
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|c| c.args == want)
        .map(|c| c.id)
        .ok_or_else(|| "the Iou is not in the store".to_string())
}

/// The first authorization of a sequenced submission.
fn authorization_bytes(loc: &Located) -> Result<usize, String> {
    match &loc.entry.envelope {
        Envelope::Submission(s) => s
            .authorizations
            .first()
            .map(|a| to_bytes(a).len())
            .ok_or_else(|| "the submission carries no authorization".to_string()),
        _ => Err("the entry is not a submission".to_string()),
    }
}

/// Submit through `who` once the participant has a lane that can sign, then read
/// the outcome from the batch feed.
pub(crate) fn submit_when_ready(
    env: &mut dyn DemoEnv,
    who: Who,
    req: &CommandRequest,
    t: &mut Transcript,
    what: &str,
) -> Result<(SubmissionId, Located), String> {
    for _ in 0..READY_ROUNDS {
        match env.participant(who).submit_command(req) {
            Ok(sid) => {
                env.settle();
                let loc =
                    submission_entry(env, &sid).ok_or("the submission is not in the batch feed")?;
                t.event(loc.entry.record_time, what);
                t.outcome(loc.entry.record_time, &loc.outcome(), loc.height);
                return Ok((sid, loc));
            }
            Err(crate::client::ApiError::Busy) => env.settle(),
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("no lane became ready to sign".to_string())
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let a = new_party(env, Who::A, "A")?;
    let b = new_party(env, Who::B, "B")?;
    let c = new_party(env, Who::C, "C")?;
    let mut chain_lane = Vec::new();
    for (who, p) in [(Who::A, a), (Who::B, b), (Who::C, c)] {
        let lane = env
            .participant(who)
            .create_lanes(
                p,
                &LaneRequest {
                    count: 1,
                    ..LaneRequest::default()
                },
            )
            .map_err(|e| e.to_string())?[0];
        chain_lane.push(lane);
    }
    env.settle();
    let b_lane: DelegationId = chain_lane[1];

    // Setup: A, B and C each hold an Iou issued by A.
    for (name, owner) in [("A", a), ("B", b), ("C", c)] {
        let req = CommandRequest::new(a, iou_create(a, owner, AMOUNT));
        let loc = submit_and_read(
            env,
            Who::A,
            &req,
            t,
            &format!("Iou.Create issuer=A owner={name}"),
        )?;
        t.expect_outcome(&loc.outcome(), &Outcome::Accepted, "an Iou is created");
    }
    let a_iou = find_iou(env, a, a, AMOUNT)?;
    let b_iou = find_iou(env, a, b, AMOUNT)?;

    // One member alone.
    let effective = effective_after_notice(env, NOTICE_MARGIN_MS);
    let alone = env.schedule_quantum_day(effective, &[1]);
    t.measured_count("approvals", 1);
    t.assert_outcome(
        "S8-E1",
        &alone,
        &Outcome::Rejected(Reject::Governance),
        "one member alone cannot schedule a quantum day",
    );

    // Two members, notice plus one second ahead.
    let effective = effective_after_notice(env, NOTICE_MARGIN_MS);
    let two = env.schedule_quantum_day(effective, &[0, 2]);
    t.measured_count("approvals", 2);
    t.measured_time("effective_record_time", effective);
    t.assert_outcome(
        "S8-E2",
        &two,
        &Outcome::Accepted,
        "two members schedule the quantum day",
    );

    // Chain transfers keep working until the effective time.
    let req = CommandRequest::new(a, transfer_command(a_iou, c));
    let (_, before) = submit_when_ready(
        env,
        Who::A,
        &req,
        t,
        "Iou.Transfer new_owner=C on a chain lane",
    )?;
    t.assert_outcome(
        "S8-E2",
        &before.outcome(),
        &Outcome::Accepted,
        "a chain transfer before the effective time",
    );
    t.expect(
        before.entry.record_time < effective,
        "that transfer was sequenced before the effective time",
    );
    let chain_bytes = authorization_bytes(&before)?;

    // After the effective time: a named chain lane and a new chain delegation.
    wait_until(env, effective, PAST_EFFECTIVE_MS);
    let mut req = CommandRequest::new(b, transfer_command(b_iou, c));
    req.lane = Some(b_lane);
    let b_try = submit_and_read(env, Who::B, &req, t, "Iou.Transfer by B on its chain lane")?;
    t.assert_outcome(
        "S8-E3",
        &b_try.outcome(),
        &Outcome::Rejected(Reject::QuantumDay),
        "a chain submission after the effective time",
    );
    let new_lane = env
        .participant(Who::A)
        .create_lanes(
            a,
            &LaneRequest {
                count: 1,
                ..LaneRequest::default()
            },
        )
        .map_err(|e| e.to_string())?[0];
    env.settle();
    let a_try = find_entry(
        env,
        |e| matches!(e, Envelope::Delegation(d) if delegation_id(d) == new_lane),
    )
    .ok_or("the new delegation is not in the batch feed")?;
    t.event(a_try.entry.record_time, "Delegation party=A kind=Chain");
    t.outcome(a_try.entry.record_time, &a_try.outcome(), a_try.height);
    t.assert_outcome(
        "S8-E3",
        &a_try.outcome(),
        &Outcome::Rejected(Reject::QuantumDay),
        "a new chain delegation after the effective time",
    );

    // The contract store did not move.
    let batches = env.batches(1);
    let d1 = batches
        .iter()
        .rfind(|x| x.header.last_time < effective)
        .map(|x| x.header.state_digest)
        .ok_or("no batch precedes the effective time")?;
    let rejected_at = b_try.height.max(a_try.height);
    let d2 = batches
        .iter()
        .find(|x| x.header.height == rejected_at)
        .map(|x| x.header.state_digest)
        .ok_or("the batch holding the rejections is missing")?;
    t.measured_id("state_digest_D1", IdKind::Digest, &d1);
    t.measured_id("state_digest_D2", IdKind::Digest, &d2);
    t.assert_that(
        "S8-E4",
        d1 == d2,
        "the state digest is unchanged across the cutover",
    );

    // B moves to a Static lane, created for it by its participant or by this step.
    let has_static = |env: &mut dyn DemoEnv| -> Result<bool, String> {
        Ok(env
            .participant(Who::B)
            .lanes(b)
            .map_err(|e| e.to_string())?
            .lanes
            .iter()
            .any(|l| l.kind == "static" && l.status == "open"))
    };
    if !has_static(env)? {
        env.participant(Who::B)
            .create_lanes(
                b,
                &LaneRequest {
                    count: 1,
                    kind: Some(LaneKind::Static),
                    ..LaneRequest::default()
                },
            )
            .map_err(|e| e.to_string())?;
        env.settle();
    }
    t.expect(has_static(env)?, "B has an open Static lane");
    t.measured_id("b_iou", IdKind::Contract, &b_iou.0);
    t.assert_that(
        "S8-E5",
        find_iou(env, a, b, AMOUNT) == Ok(b_iou),
        "the Iou B held before the cutover is still in the store under the same id",
    );
    let req = CommandRequest::new(b, transfer_command(b_iou, c));
    let (_, after) = submit_when_ready(
        env,
        Who::B,
        &req,
        t,
        "Iou.Transfer new_owner=C on a Static lane",
    )?;
    t.assert_outcome(
        "S8-E5",
        &after.outcome(),
        &Outcome::Accepted,
        "B transfers the pre-cutover Iou on a Static lane",
    );
    t.expect(
        find_iou(env, a, b, AMOUNT).is_err(),
        "the exercised Iou is archived by the transfer",
    );
    let static_bytes = authorization_bytes(&after)?;
    t.measured_count("authorization_bytes_chain_before", chain_bytes as u64);
    t.measured_count("authorization_bytes_static_after", static_bytes as u64);
    t.assert_that(
        "S8-E6",
        chain_bytes > 0 && static_bytes > chain_bytes,
        "both authorizations have bytes and the static one is larger",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
