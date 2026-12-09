// SPDX-License-Identifier: Apache-2.0

//! S24: quantum day on the larger set (`docs/scenarios.md`). Governance retires the
//! classical `Chain` algorithm of a `cnsa` domain; a post-quantum `Static` lane carries on.

use super::env::{DemoEnv, Located, Who, find_entry};
use super::s08::{
    NOTICE_MARGIN_MS, effective_after_notice, submit_when_ready, transfer_command, wait_until,
};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology, iou_create, new_party, submit_and_read};
use crate::client::CommandRequest;
use hw_contracts::iou::IouArgs;
use hw_ledger::hashes::delegation_id;
use hw_participant::{LaneKind, LaneRequest};
use hw_types::canon::to_bytes;
use hw_types::ids::{ContractId, PartyId};
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S24";
pub const TITLE: &str = "quantum day on the larger set";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S24, in order.
pub const ASSERTIONS: &[&str] = &["S24-E1", "S24-E2", "S24-E3"];

/// How far past the effective time the scenario waits before its post-cutover steps.
const PAST_EFFECTIVE_MS: u64 = 500;
/// The amount of every `Iou` of the scenario.
const AMOUNT: u64 = 100;

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        topology: Topology::Cnsa,
        run: Run::Single(run),
    }
}

/// The active `Iou { issuer, owner, AMOUNT }` as the issuer's participant sees it.
fn find_iou(env: &mut dyn DemoEnv, issuer: PartyId, owner: PartyId) -> Result<ContractId, String> {
    let want = IouArgs {
        issuer,
        owner,
        amount: AMOUNT,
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

/// The size of the first authorization of a sequenced submission.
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

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let a = new_party(env, Who::A, "A")?;
    let b = new_party(env, Who::B, "B")?;
    // A and B each hold a `Chain` lane (the genesis's classical row) and a `Static` lane.
    let mut chain = Vec::new();
    let mut statics = Vec::new();
    for (who, p) in [(Who::A, a), (Who::B, b)] {
        for kind in [LaneKind::Chain, LaneKind::Static] {
            let id = env
                .participant(who)
                .create_lanes(
                    p,
                    &LaneRequest {
                        count: 1,
                        kind: Some(kind),
                        ..LaneRequest::default()
                    },
                )
                .map_err(|e| e.to_string())?[0];
            match kind {
                LaneKind::Chain => chain.push(id),
                LaneKind::Static => statics.push(id),
            }
        }
    }
    env.settle();
    let (a_chain, b_chain, b_static) = (chain[0], chain[1], statics[1]);

    // Setup: B holds an `Iou` issued by A.
    let req = CommandRequest::new(a, iou_create(a, b, AMOUNT));
    let created = submit_and_read(env, Who::A, &req, t, "Iou.Create issuer=A owner=B")?;
    t.expect_outcome(&created.outcome(), &Outcome::Accepted, "an Iou is created");
    let b_iou = find_iou(env, a, b)?;

    // Governance retires the classical algorithm; the record names every classical
    // algorithm the domain accepts, which is the one.
    let effective = effective_after_notice(env, NOTICE_MARGIN_MS);
    let scheduled = env.schedule_quantum_day(effective, &[0, 1]);
    t.measured_time("effective_record_time", effective);
    t.expect_outcome(
        &scheduled,
        &Outcome::Accepted,
        "governance schedules the quantum day",
    );

    // E1: before the time a `Chain` submission is accepted.
    let mut req = CommandRequest::new(a, iou_create(a, a, AMOUNT));
    req.lane = Some(a_chain);
    let (_, before) = submit_when_ready(env, Who::A, &req, t, "Iou.Create on a Chain lane")?;
    t.assert_outcome(
        "S24-E1",
        &before.outcome(),
        &Outcome::Accepted,
        "a Chain submission before the effective time",
    );
    t.expect(
        before.entry.record_time < effective,
        "that submission was sequenced before the effective time",
    );
    let chain_bytes = authorization_bytes(&before)?;

    // The record time passes the effective time, and one more record is sequenced after
    // it so every participant learns it is in force.
    wait_until(env, effective, PAST_EFFECTIVE_MS);
    new_party(env, Who::C, "late")?;
    env.settle();

    // E1: after it a `Chain` submission and a new `Chain` delegation are refused.
    let mut req = CommandRequest::new(b, transfer_command(b_iou, a));
    req.lane = Some(b_chain);
    let b_try = submit_and_read(env, Who::B, &req, t, "Iou.Transfer by B on its Chain lane")?;
    t.assert_outcome(
        "S24-E1",
        &b_try.outcome(),
        &Outcome::Rejected(Reject::QuantumDay),
        "a Chain submission after the effective time",
    );
    let new_lane = env
        .participant(Who::A)
        .create_lanes(
            a,
            &LaneRequest {
                count: 1,
                kind: Some(LaneKind::Chain),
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
        "S24-E1",
        &a_try.outcome(),
        &Outcome::Rejected(Reject::QuantumDay),
        "a new Chain delegation after the effective time",
    );

    // E2: the contract store did not move across the effective time.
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
    t.measured_id("state_digest_before", IdKind::Digest, &d1);
    t.measured_id("state_digest_after", IdKind::Digest, &d2);
    t.assert_that(
        "S24-E2",
        d1 == d2,
        "the state digest is unchanged across the effective time",
    );

    // E3: B transfers from its post-quantum lane.
    let mut req = CommandRequest::new(b, transfer_command(b_iou, a));
    req.lane = Some(b_static);
    let (_, after) = submit_when_ready(env, Who::B, &req, t, "Iou.Transfer on a Static lane")?;
    t.assert_outcome(
        "S24-E3",
        &after.outcome(),
        &Outcome::Accepted,
        "B's transfer from a Static lane",
    );
    let static_bytes = authorization_bytes(&after)?;
    t.measured_count("authorization_bytes_chain_before", chain_bytes as u64);
    t.measured_count("authorization_bytes_static_after", static_bytes as u64);
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
