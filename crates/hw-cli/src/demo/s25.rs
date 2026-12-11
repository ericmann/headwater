// SPDX-License-Identifier: Apache-2.0

//! S25: sunsetting one curve and keeping another (`docs/scenarios.md`).

use super::env::{DemoEnv, Located, Who, find_entry};
use super::s08::{effective_after_notice, submit_when_ready, wait_until};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology, iou_create, new_party, submit_and_read};
use crate::client::CommandRequest;
use hw_ledger::hashes::delegation_id;
use hw_participant::{LaneKind, LaneRequest};
use hw_types::alg::AlgId;
use hw_types::ids::{DelegationId, PartyId};
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S25";
pub const TITLE: &str = "sunsetting one curve and keeping another";
/// The default profile on a version-2 genesis that accepts two `Chain` algorithms.
pub const SETTINGS: &str = include_str!("../../../../deploy/scenarios/S25.env");
/// One assertion per `Expect:` line of scenarios.md S25, in order.
pub const ASSERTIONS: &[&str] = &["S25-E1", "S25-E2", "S25-E3", "S25-E4", "S25-E5"];

/// Minimum notice plus this is the first effective time given; the second adds `LATER_MS`
/// to it and the third lies `EARLIER_BY_MS` before the second, still past the notice.
const FIRST_MARGIN_MS: u64 = 3_000;
const LATER_MS: u64 = 2_000;
const EARLIER_BY_MS: u64 = 1_000;
/// How far past an effective time the scenario waits before its next steps.
const PAST_EFFECTIVE_MS: u64 = 500;
/// The margin of the record that retires the second algorithm.
const SECOND_MARGIN_MS: u64 = 1_000;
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

fn chain_lane(
    env: &mut dyn DemoEnv,
    who: Who,
    party: PartyId,
    alg: AlgId,
) -> Result<DelegationId, String> {
    let id = env
        .participant(who)
        .create_lanes(
            party,
            &LaneRequest {
                count: 1,
                kind: Some(LaneKind::Chain),
                alg: Some(alg),
                ..LaneRequest::default()
            },
        )
        .map_err(|e| e.to_string())?[0];
    env.settle();
    Ok(id)
}

/// The delegation entry for lane `id`, once it is in the batch feed.
fn delegation_entry(env: &mut dyn DemoEnv, id: DelegationId) -> Result<Located, String> {
    find_entry(
        env,
        |e| matches!(e, Envelope::Delegation(d) if delegation_id(d) == id),
    )
    .ok_or_else(|| "the delegation is not in the batch feed".to_string())
}

/// What the participant reports of a domain's retirements, as `hw status` prints them.
fn retirements(env: &mut dyn DemoEnv) -> Result<Vec<(String, u64, bool)>, String> {
    let view = env
        .participant(Who::A)
        .algorithms()
        .map_err(|e| e.to_string())?
        .ok_or("the participant reports no algorithms")?;
    Ok(view.retirements)
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let a = new_party(env, Who::A, "A")?;
    let b = new_party(env, Who::B, "B")?;
    let a_p256 = chain_lane(env, Who::A, a, AlgId::P256)?;
    let a_p384 = chain_lane(env, Who::A, a, AlgId::P384)?;
    chain_lane(env, Who::B, b, AlgId::P256)?;
    let signers = [0u32, 1];
    let p256 = [AlgId::P256.to_u8()];

    // E1: the date moves later and then earlier; each record replaces the pending time.
    let first = effective_after_notice(env, FIRST_MARGIN_MS);
    let later = first + LATER_MS * 1_000;
    let earlier = later - EARLIER_BY_MS * 1_000;
    for (at, what) in [
        (first, "the first record"),
        (later, "the record that moves it later"),
        (earlier, "the record that moves it earlier"),
    ] {
        let outcome = env.schedule_quantum_day_for(at, &signers, &p256);
        let accepted = Outcome::Accepted;
        t.measured_time("effective_record_time", at);
        t.assert_outcome("S25-E1", &outcome, &accepted, what);
    }
    env.settle();
    let pending = retirements(env)?;
    let p256_name = AlgId::P256.name().to_string();
    t.assert_that(
        "S25-E1",
        pending == vec![(p256_name.clone(), earlier, false)],
        "one pending retirement, for the first algorithm at the last time given, and none for the second",
    );

    // E2: record time passes it. Rejections first, so the store has not moved when the
    // digest is read; then the submissions that carry on.
    wait_until(env, earlier, PAST_EFFECTIVE_MS);
    let mut req = CommandRequest::new(a, iou_create(a, b, AMOUNT));
    req.lane = Some(a_p256);
    let a_old = submit_and_read(env, Who::A, &req, t, "Iou.Create by A on the retired lane")?;
    t.assert_outcome(
        "S25-E2",
        &a_old.outcome(),
        &Outcome::Rejected(Reject::QuantumDay),
        "A's submission on the retired algorithm",
    );
    let old_lane = chain_lane(env, Who::B, b, AlgId::P256)?;
    let b_old = delegation_entry(env, old_lane)?;
    t.event(
        b_old.entry.record_time,
        "Delegation party=B kind=Chain alg=retired",
    );
    t.outcome(b_old.entry.record_time, &b_old.outcome(), b_old.height);
    t.assert_outcome(
        "S25-E2",
        &b_old.outcome(),
        &Outcome::Rejected(Reject::QuantumDay),
        "B's new delegation of the retired algorithm",
    );
    // E3: the contract store did not move across the effective time.
    let batches = env.batches(1);
    let d1 = batches
        .iter()
        .rfind(|x| x.header.last_time < earlier)
        .map(|x| x.header.state_digest)
        .ok_or("no batch precedes the effective time")?;
    let rejected_at = a_old.height.max(b_old.height);
    let d2 = batches
        .iter()
        .find(|x| x.header.height == rejected_at)
        .map(|x| x.header.state_digest)
        .ok_or("the batch holding the rejections is missing")?;
    t.measured_id("state_digest_before", IdKind::Digest, &d1);
    t.measured_id("state_digest_after", IdKind::Digest, &d2);
    t.measured_text("contracts_changed", "none");
    t.assert_that(
        "S25-E3",
        d1 == d2,
        "the state digest is unchanged across the effective time",
    );
    let mut req = CommandRequest::new(a, iou_create(a, b, AMOUNT));
    req.lane = Some(a_p384);
    let (_, a_new) = submit_when_ready(env, Who::A, &req, t, "Iou.Create by A on the other lane")?;
    t.assert_outcome(
        "S25-E2",
        &a_new.outcome(),
        &Outcome::Accepted,
        "A's submission on the algorithm that carries on",
    );
    let new_lane = chain_lane(env, Who::B, b, AlgId::P384)?;
    let b_new = delegation_entry(env, new_lane)?;
    t.event(
        b_new.entry.record_time,
        "Delegation party=B kind=Chain alg=kept",
    );
    t.outcome(b_new.entry.record_time, &b_new.outcome(), b_new.height);
    t.assert_outcome(
        "S25-E2",
        &b_new.outcome(),
        &Outcome::Accepted,
        "B's new delegation of the algorithm that carries on",
    );

    // E4: the retired algorithm cannot be scheduled again.
    let again = effective_after_notice(env, SECOND_MARGIN_MS);
    let dup = env.schedule_quantum_day_for(again, &signers, &p256);
    t.assert_outcome(
        "S25-E4",
        &dup,
        &Outcome::Rejected(Reject::Duplicate),
        "a record naming the algorithm that is already retired",
    );

    // E5: retire the last classical algorithm; then every classical submission is refused
    // and the status reports the quantum day as effective.
    let p384 = [AlgId::P384.to_u8()];
    let last = effective_after_notice(env, SECOND_MARGIN_MS);
    let outcome = env.schedule_quantum_day_for(last, &signers, &p384);
    t.expect_outcome(
        &outcome,
        &Outcome::Accepted,
        "the second algorithm is scheduled",
    );
    wait_until(env, last, PAST_EFFECTIVE_MS);
    new_party(env, Who::C, "late")?;
    env.settle();
    let mut req = CommandRequest::new(a, iou_create(a, b, AMOUNT));
    req.lane = Some(a_p384);
    let refused = submit_and_read(
        env,
        Who::A,
        &req,
        t,
        "Iou.Create by A once both are retired",
    )?;
    t.assert_outcome(
        "S25-E5",
        &refused.outcome(),
        &Outcome::Rejected(Reject::QuantumDay),
        "a classical submission after the last classical algorithm is retired",
    );
    let view = env
        .participant(Who::A)
        .algorithms()
        .map_err(|e| e.to_string())?
        .ok_or("the participant reports no algorithms")?;
    t.assert_that(
        "S25-E5",
        view.quantum_day_effective,
        "the status reports the quantum day as effective",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
