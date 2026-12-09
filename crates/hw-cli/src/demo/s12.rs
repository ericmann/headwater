// SPDX-License-Identifier: Apache-2.0

//! S12: the gap this proof of concept does not close (`docs/scenarios.md`). A
//! dishonest ordering operator reads a submission from the queue, is handed its key
//! after tau, and puts its own submission ahead of the honest one. Whether it wins
//! depends only on tau against the batch interval.

use super::env::{DemoEnv, Who, submission_entry};
use super::s08::transfer_command;
use super::transcript::{Transcript, known_gap_title};
use super::{Run, Scenario, Topology, iou_create, new_party, submit_and_read};
use crate::client::CommandRequest;
use hw_contracts::iou::IouArgs;
use hw_participant::LaneRequest;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S12";
pub const TITLE: &str = known_gap_title();
/// S12 alone switches on the debug queue and widens the batch interval.
pub const SETTINGS: &str = include_str!("../../../../deploy/scenarios/S12.env");
/// One assertion per `Expect:` line of scenarios.md S12, in order.
pub const ASSERTIONS: &[&str] = &["S12-E1", "S12-E2"];

/// scenarios.md S12, first run: tau is this fraction of the batch interval (one tenth).
const BELOW_INTERVAL_DIVISOR: u64 = 10;
/// scenarios.md S12, second run: tau is this multiple of the batch interval (twice).
const ABOVE_INTERVAL_FACTOR: u64 = 2;
/// The scenario looks for the end of a batch interval this many times per interval.
const POLLS_PER_INTERVAL: u64 = 20;
/// Lanes for A, so one lane survives when the adversary bricks the other.
const LANES: u32 = 2;
/// Amounts of the Ious the two races are about, and of the warm-up commands.
const FIRST_AMOUNT: u64 = 100;
const SECOND_AMOUNT: u64 = 200;
const WARM_UP_AMOUNT: u64 = 1;
/// Who the honest transfers go to and who the adversary wants the Iou handed to.
const HONEST_RECIPIENT: PartyId = PartyId([0xB0; 32]);
const ADVERSARY_PARTY: PartyId = PartyId([0xAD; 32]);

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

struct Race {
    forged: Outcome,
    honest: Outcome,
}

/// Wait, in the environment's own time, until `sid` is in the batch feed.
fn wait_sequenced(env: &mut dyn DemoEnv, sid: &SubmissionId) -> Result<(), String> {
    let interval = env.config().batch.interval_ms.max(1);
    let poll = (interval / POLLS_PER_INTERVAL).max(1);
    let polls = env
        .config()
        .demo
        .max_scenario_secs
        .saturating_mul(1000)
        .checked_div(poll)
        .unwrap_or(0);
    for _ in 0..polls {
        if submission_entry(env, sid).is_some() {
            return Ok(());
        }
        env.wait_ms(poll);
    }
    Err("the warm-up command was never sequenced".to_string())
}

fn find_iou(env: &mut dyn DemoEnv, a: PartyId, amount: u64) -> Result<ContractId, String> {
    let want = IouArgs {
        issuer: a,
        owner: a,
        amount,
    }
    .to_bytes();
    env.participant(Who::A)
        .contracts(Some("Iou"), Some(a))
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|c| c.args == want)
        .map(|c| c.id)
        .ok_or_else(|| "the Iou is not in the store".to_string())
}

/// One race. A warm-up command is sequenced first, so the honest submission enters
/// the queue just after a batch tick; then A transfers `iou` to the honest
/// recipient, and the adversary tries to overtake it with `tau_ms`.
fn race(
    env: &mut dyn DemoEnv,
    t: &mut Transcript,
    a: PartyId,
    iou: ContractId,
    tau_ms: u64,
    warm_up: u64,
) -> Result<Race, String> {
    let warm = env
        .participant(Who::A)
        .submit_command(&CommandRequest::new(a, iou_create(a, a, warm_up)))
        .map_err(|e| e.to_string())?;
    wait_sequenced(env, &warm)?;

    let honest = env
        .participant(Who::A)
        .submit_command(&CommandRequest::new(
            a,
            transfer_command(iou, HONEST_RECIPIENT),
        ))
        .map_err(|e| e.to_string())?;
    let front = env
        .adversary()
        .ok_or("this environment has no adversary")?
        .front_run(iou, ADVERSARY_PARTY, Some(tau_ms))?;
    // The adversary reads its own clock: in process it is the sequencer's test clock,
    // over compose a different machine's, so these never line up with record times in
    // the same way.
    t.env_dependent(|t| {
        t.measured_time("honest_observed_at", front.observed_at);
        t.measured_time("forgery_inserted_at", front.inserted_at);
    });
    if front.honest_submission_id != honest {
        return Err("the adversary overtook a different submission".to_string());
    }
    env.settle();
    let (forged_time, forged, forged_height) = env
        .outcome_of(&front.envelope)
        .ok_or("the forged submission is not in the batch feed")?;
    t.event(
        forged_time,
        "Iou.Transfer inserted by the dishonest operator",
    );
    t.outcome(forged_time, &forged, forged_height);
    let honest_entry =
        submission_entry(env, &honest).ok_or("the honest submission is not in the batch feed")?;
    t.event(
        honest_entry.entry.record_time,
        "Iou.Transfer by A, the honest one",
    );
    t.outcome(
        honest_entry.entry.record_time,
        &honest_entry.outcome(),
        honest_entry.height,
    );
    Ok(Race {
        forged,
        honest: honest_entry.outcome(),
    })
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let interval = env.config().batch.interval_ms;
    let below = (interval / BELOW_INTERVAL_DIVISOR).max(1);
    let above = interval.saturating_mul(ABOVE_INTERVAL_FACTOR);

    let a = new_party(env, Who::A, "A")?;
    env.participant(Who::A)
        .create_lanes(
            a,
            &LaneRequest {
                count: LANES,
                ..LaneRequest::default()
            },
        )
        .map_err(|e| e.to_string())?;
    env.settle();
    for amount in [FIRST_AMOUNT, SECOND_AMOUNT] {
        let req = CommandRequest::new(a, iou_create(a, a, amount));
        let created = submit_and_read(env, Who::A, &req, t, "Iou.Create issuer=A owner=A")?;
        t.expect_outcome(&created.outcome(), &Outcome::Accepted, "A creates an Iou");
    }
    let first = find_iou(env, a, FIRST_AMOUNT)?;
    let second = find_iou(env, a, SECOND_AMOUNT)?;

    // Run 1: tau below the batch interval. The forgery goes in ahead of the honest one.
    t.measured_count("run1_tau_ms", below);
    t.measured_count("run1_batch_interval_ms", interval);
    let one = race(env, t, a, first, below, WARM_UP_AMOUNT)?;
    t.assert_outcome(
        "S12-E1",
        &one.forged,
        &Outcome::Accepted,
        "tau below the batch interval: the forged submission",
    );
    t.assert_outcome(
        "S12-E1",
        &one.honest,
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "tau below the batch interval: the honest submission",
    );

    // The honest participant notices the mismatch and moves to another lane.
    env.settle();

    // Run 2: tau above the batch interval. The honest submission is sequenced first.
    t.measured_count("run2_tau_ms", above);
    t.measured_count("run2_batch_interval_ms", interval);
    let two = race(env, t, a, second, above, WARM_UP_AMOUNT + 1)?;
    t.assert_outcome(
        "S12-E2",
        &two.honest,
        &Outcome::Accepted,
        "tau above the batch interval: the honest submission",
    );
    t.assert_outcome(
        "S12-E2",
        &two.forged,
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "tau above the batch interval: the forged submission",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
