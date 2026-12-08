// SPDX-License-Identifier: Apache-2.0

//! S4: revocation and supersession (`docs/scenarios.md`).

use super::env::{DemoEnv, Who, find_entry};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology, iou_create, new_party, submit_and_read};
use crate::client::CommandRequest;
use hw_ledger::hashes::delegation_id;
use hw_participant::LaneRequest;
use hw_types::ids::DelegationId;
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S4";
pub const TITLE: &str = "revocation and supersession";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S4, in order.
pub const ASSERTIONS: &[&str] = &["S4-E1", "S4-E2"];

/// scenarios.md S4: A has lanes L1 and L2.
const INITIAL_LANES: u32 = 2;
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

fn lane_status(
    env: &mut dyn DemoEnv,
    a: hw_types::ids::PartyId,
    lane: DelegationId,
) -> Result<String, String> {
    let listing = env
        .participant(Who::A)
        .lanes(a)
        .map_err(|e| e.to_string())?;
    listing
        .lanes
        .iter()
        .find(|l| l.id == lane)
        .map(|l| l.status.clone())
        .ok_or_else(|| "the lane is missing from the listing".to_string())
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let a = new_party(env, Who::A, "A")?;
    let lanes = env
        .participant(Who::A)
        .create_lanes(
            a,
            &LaneRequest {
                count: INITIAL_LANES,
                ..LaneRequest::default()
            },
        )
        .map_err(|e| e.to_string())?;
    let (l1, l2) = (lanes[0], lanes[1]);
    env.settle();

    // A revokes L1 with a root-signed Revocation; a command on L1 is revoked.
    env.participant(Who::A)
        .revoke(a, l1)
        .map_err(|e| e.to_string())?;
    env.settle();
    let revocation = find_entry(
        env,
        |e| matches!(e, Envelope::Revocation(r) if r.delegation_id == l1),
    )
    .ok_or("the revocation is not in the batch feed")?;
    t.event(revocation.entry.record_time, "Revocation party=A lane=L1");
    t.outcome(
        revocation.entry.record_time,
        &revocation.outcome(),
        revocation.height,
    );
    t.expect_outcome(
        &revocation.outcome(),
        &Outcome::Accepted,
        "the revocation of L1",
    );

    let mut req = CommandRequest::new(a, iou_create(a, a, AMOUNT));
    req.lane = Some(l1);
    let on_l1 = submit_and_read(env, Who::A, &req, t, "Iou.Create party=A on L1")?;
    t.measured_id("lane_l1", IdKind::Lane, &l1.0);
    t.assert_outcome(
        "S4-E1",
        &on_l1.outcome(),
        &Outcome::Rejected(Reject::Revoked),
        "the command on the revoked L1",
    );

    // L3 supersedes L2.
    let l3 = env
        .participant(Who::A)
        .create_lanes(
            a,
            &LaneRequest {
                count: 1,
                supersedes: Some(l2),
                ..LaneRequest::default()
            },
        )
        .map_err(|e| e.to_string())?[0];
    env.settle();
    let del = find_entry(
        env,
        |e| matches!(e, Envelope::Delegation(d) if delegation_id(d) == l3),
    )
    .ok_or("the superseding delegation is not in the batch feed")?;
    t.event(
        del.entry.record_time,
        "Delegation party=A lane=L3 supersedes=L2",
    );
    t.outcome(del.entry.record_time, &del.outcome(), del.height);
    t.expect_outcome(&del.outcome(), &Outcome::Accepted, "the delegation of L3");

    let mut req = CommandRequest::new(a, iou_create(a, a, AMOUNT));
    req.lane = Some(l2);
    let on_l2 = submit_and_read(env, Who::A, &req, t, "Iou.Create party=A on L2")?;
    t.measured_id("lane_l2", IdKind::Lane, &l2.0);
    t.assert_outcome(
        "S4-E2",
        &on_l2.outcome(),
        &Outcome::Rejected(Reject::Revoked),
        "the command on the superseded L2",
    );

    let mut req = CommandRequest::new(a, iou_create(a, a, AMOUNT));
    req.lane = Some(l3);
    let on_l3 = submit_and_read(env, Who::A, &req, t, "Iou.Create party=A on L3")?;
    t.measured_id("lane_l3", IdKind::Lane, &l3.0);
    t.assert_outcome(
        "S4-E2",
        &on_l3.outcome(),
        &Outcome::Accepted,
        "the command on L3",
    );

    for (name, lane, want) in [
        ("l1", l1, "revoked"),
        ("l2", l2, "revoked"),
        ("l3", l3, "open"),
    ] {
        let status = lane_status(env, a, lane)?;
        t.measured_text(&format!("lane_{name}_status"), &status);
        t.expect(status == want, &format!("{name} ends {want}"));
    }
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
