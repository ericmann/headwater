// SPDX-License-Identifier: Apache-2.0

//! S9: moving the date (`docs/scenarios.md`). A second record may only move the
//! pending quantum day earlier.

use super::env::{DemoEnv, Who};
use super::s08::{NOTICE_MARGIN_MS, effective_after_notice, wait_until};
use super::transcript::Transcript;
use super::{Run, Scenario, Topology, iou_create, new_party, submit_and_read};
use crate::client::CommandRequest;
use hw_participant::LaneRequest;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S9";
pub const TITLE: &str = "moving the date";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S9, in order.
pub const ASSERTIONS: &[&str] = &["S9-E1", "S9-E2"];

/// scenarios.md S9: T' honours the notice period by one second.
const EARLY_MARGIN_MS: u64 = NOTICE_MARGIN_MS;
/// scenarios.md S9: T lies this far beyond the notice period, so T' < T with room to
/// submit between them.
const LATE_MARGIN_MS: u64 = 6_000;
/// How far past T' the scenario waits before its classical submission.
const PAST_EARLY_MS: u64 = 500;
/// The record after T' still honours the notice period by this much.
const LATER_MARGIN_MS: u64 = 5_000;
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

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let a = new_party(env, Who::A, "A")?;
    let lane = env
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

    // Setup: a pending quantum day at T.
    let late = effective_after_notice(env, LATE_MARGIN_MS);
    let first = env.schedule_quantum_day(late, &[0, 1]);
    t.measured_time("T", late);
    t.expect_outcome(&first, &Outcome::Accepted, "a quantum day is pending at T");

    // A second record at T' earlier than T, still honouring the notice period.
    let early = effective_after_notice(env, EARLY_MARGIN_MS);
    let second = env.schedule_quantum_day(early, &[1, 2]);
    t.measured_time("T_prime", early);
    t.expect(early < late, "T' is earlier than T");
    t.assert_outcome(
        "S9-E1",
        &second,
        &Outcome::Accepted,
        "the pending day moves earlier to T'",
    );

    // A classical submission before T' is still accepted.
    let mut req = CommandRequest::new(a, iou_create(a, a, AMOUNT));
    req.lane = Some(lane);
    let before = submit_and_read(env, Who::A, &req, t, "Iou.Create on a chain lane before T'")?;
    t.expect_outcome(
        &before.outcome(),
        &Outcome::Accepted,
        "a classical submission before T'",
    );
    t.expect(
        before.entry.record_time < early,
        "that submission was sequenced before T'",
    );

    // Between T' and T the classical lane is already closed.
    wait_until(env, early, PAST_EARLY_MS);
    let mut req = CommandRequest::new(a, iou_create(a, a, AMOUNT));
    req.lane = Some(lane);
    let between = submit_and_read(env, Who::A, &req, t, "Iou.Create on a chain lane after T'")?;
    t.assert_outcome(
        "S9-E1",
        &between.outcome(),
        &Outcome::Rejected(Reject::QuantumDay),
        "a classical submission between T' and T",
    );
    t.expect(
        between.entry.record_time > early && between.entry.record_time < late,
        "its record time lies between T' and T",
    );

    // After T', a record with a later time.
    let later = effective_after_notice(env, LATER_MARGIN_MS);
    let third = env.schedule_quantum_day(later, &[0, 2]);
    t.measured_time("later", later);
    t.assert_outcome(
        "S9-E2",
        &third,
        &Outcome::Rejected(Reject::Duplicate),
        "a later record after T'",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
