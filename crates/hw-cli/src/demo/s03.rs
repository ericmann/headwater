// SPDX-License-Identifier: Apache-2.0

//! S3: record time decides expiry (`docs/scenarios.md`).

use super::env::{DemoEnv, Who, find_entry};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology, iou_create, latest_record_time, new_party, submit_and_read};
use crate::client::CommandRequest;
use hw_ledger::hashes::delegation_id;
use hw_participant::LaneRequest;
use hw_types::ids::{DelegationId, PartyId};
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S3";
pub const TITLE: &str = "record time decides expiry";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S3, in order.
pub const ASSERTIONS: &[&str] = &["S3-E1", "S3-E2", "S3-E3"];

/// scenarios.md S3: a lane with `not_after` two seconds ahead.
const LANE_SECONDS: u64 = 2;
/// How far past `not_after` the scenario waits before submitting, in milliseconds.
const WAIT_PAST_MS: u64 = 3_000;
/// scenarios.md S3: a lane whose `not_before` lies in the future.
const FUTURE_SECONDS: u64 = 60;
const MICROS_PER_SEC: u64 = 1_000_000;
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

/// A pinned lane with the given explicit window bound, accepted by the ledger.
fn pinned_lane(
    env: &mut dyn DemoEnv,
    t: &mut Transcript,
    a: PartyId,
    req: LaneRequest,
    what: &str,
) -> Result<DelegationId, String> {
    let lane = env
        .participant(Who::A)
        .create_lanes(a, &req)
        .map_err(|e| e.to_string())?[0];
    env.settle();
    let entry = find_entry(
        env,
        |e| matches!(e, Envelope::Delegation(d) if delegation_id(d) == lane),
    )
    .ok_or("the delegation is not in the batch feed")?;
    t.event(entry.entry.record_time, what);
    t.outcome(entry.entry.record_time, &entry.outcome(), entry.height);
    t.expect_outcome(&entry.outcome(), &Outcome::Accepted, what);
    Ok(lane)
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let a = new_party(env, Who::A, "A")?;
    env.settle();

    // A lane that ends two seconds after the latest record time.
    let not_after = latest_record_time(env) + LANE_SECONDS * MICROS_PER_SEC;
    let short = pinned_lane(
        env,
        t,
        a,
        LaneRequest {
            count: 1,
            not_after: Some(not_after),
            ..LaneRequest::default()
        },
        "Delegation party=A with not_after two seconds ahead",
    )?;

    // Wait until record time passes not_after, then submit on that lane.
    env.wait_ms(WAIT_PAST_MS);
    let mut req = CommandRequest::new(a, iou_create(a, a, AMOUNT));
    req.lane = Some(short);
    let late = submit_and_read(env, Who::A, &req, t, "Iou.Create party=A on the short lane")?;
    t.assert_outcome(
        "S3-E1",
        &late.outcome(),
        &Outcome::Rejected(Reject::Expired),
        "the command after not_after",
    );
    t.expect(
        late.entry.record_time > not_after,
        "record time is past not_after",
    );
    let listing = env
        .participant(Who::A)
        .lanes(a)
        .map_err(|e| e.to_string())?;
    let uses = listing
        .lanes
        .iter()
        .find(|l| l.id == short)
        .map_or(0, |l| l.uses);
    t.measured_id("short_lane", IdKind::Lane, &short.0);
    t.measured_count("short_lane_uses", uses);
    t.assert_that(
        "S3-E2",
        uses == 1,
        "the link is consumed: uses was incremented",
    );

    // A lane whose not_before is in the future, submitted now.
    let not_before = latest_record_time(env) + FUTURE_SECONDS * MICROS_PER_SEC;
    let future = pinned_lane(
        env,
        t,
        a,
        LaneRequest {
            count: 1,
            not_before: Some(not_before),
            ..LaneRequest::default()
        },
        "Delegation party=A with not_before in the future",
    )?;
    let mut req = CommandRequest::new(a, iou_create(a, a, AMOUNT));
    req.lane = Some(future);
    let early = submit_and_read(
        env,
        Who::A,
        &req,
        t,
        "Iou.Create party=A on the future lane",
    )?;
    t.assert_outcome(
        "S3-E3",
        &early.outcome(),
        &Outcome::Rejected(Reject::NotYetValid),
        "the command before not_before",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
