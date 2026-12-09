// SPDX-License-Identifier: Apache-2.0

//! S17: the participant finishes what it started (`docs/scenarios.md`). Compose only:
//! participant a exits after its unassign is sequenced (`HW_DEBUG_REASSIGN_PAUSE`) and
//! the restart policy brings it back. What the scenario saw is recorded, and judged by
//! a function of that record alone.

use super::env::Who;
use super::net_env::{Domain, NetEnv, active, entries, establish_links, issue, lane, on, register};
use super::transcript::Transcript;
use super::{Run, Scenario, Topology};
use hw_participant::LaneKind;
use hw_types::ids::{ContractId, PartyId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::Outcome;
use serde_json::{Value, json};

pub const ID: &str = "S17";
pub const TITLE: &str = "the participant finishes what it started";
pub const SETTINGS: &str = include_str!("../../../../deploy/scenarios/S17.env");
/// One assertion per `Expect:` line of scenarios.md S17, in order.
pub const ASSERTIONS: &[&str] = &["S17-E1", "S17-E2"];

/// The journal of a reassignment that was started, resumed and finished.
const STATES: [&str; 3] = ["Started", "Unassigned", "Assigned"];
const AMOUNT: u64 = 100;

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        topology: Topology::ComposeOnly,
        run: Run::Network(run),
    }
}

/// What was seen once participant a was back and the reassignment had ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observations {
    /// The states of the journal entry, in order.
    pub journal_states: Vec<String>,
    /// The outcome of every assign of the contract that `main` ordered.
    pub assign_outcomes: Vec<u8>,
    /// The labels of the domains on which the contract is active.
    pub active_on: Vec<String>,
    /// Lanes participant a has replaced: a restart replaces every open `Chain` lane.
    pub reanchors: u64,
}

impl Observations {
    pub fn to_json(&self) -> String {
        let value = json!({
            "journal_states": self.journal_states,
            "assign_outcomes": self.assign_outcomes,
            "active_on": self.active_on,
            "reanchors": self.reanchors,
        });
        format!("{value}\n")
    }

    pub fn from_json(text: &str) -> Option<Observations> {
        let v: Value = serde_json::from_str(text).ok()?;
        let words = |key: &str| -> Option<Vec<String>> {
            v.get(key)?
                .as_array()?
                .iter()
                .map(|x| x.as_str().map(str::to_string))
                .collect()
        };
        Some(Observations {
            journal_states: words("journal_states")?,
            assign_outcomes: v
                .get("assign_outcomes")?
                .as_array()?
                .iter()
                .map(|x| x.as_u64().and_then(|n| u8::try_from(n).ok()))
                .collect::<Option<_>>()?,
            active_on: words("active_on")?,
            reanchors: v.get("reanchors")?.as_u64()?,
        })
    }
}

/// The scenario's two expectations, over what was observed.
pub fn judge(seen: &Observations, t: &mut Transcript) {
    t.measured_text("journal_states", &seen.journal_states.join(" then "));
    t.measured_count("assigns_on_main", seen.assign_outcomes.len() as u64);
    t.measured_text("active_on", &seen.active_on.join(","));
    t.assert_that(
        "S17-E1",
        seen.reanchors > 0 && seen.assign_outcomes == [Outcome::Accepted.to_u8()],
        "restarted, participant a sends the assign and main accepts it exactly once",
    );
    t.assert_that(
        "S17-E2",
        seen.active_on == [Domain::Main.label()] && seen.journal_states == STATES,
        "the contract is active on main and nowhere else",
    );
}

/// Poll until participant a answers again and its journal entry for `contract` has
/// reached an end, for at most the scenario's time budget.
fn wait_for_the_end(env: &mut dyn NetEnv, contract: ContractId) -> Result<Vec<String>, String> {
    let interval = env.config().batch.interval_ms.max(1);
    let polls = env.config().demo.max_scenario_secs.saturating_mul(500) / interval;
    for _ in 0..polls {
        env.wait_ms(interval);
        env.settle();
        let Ok(seen) = on(env, Who::A, Domain::Coop)?.reassignments() else {
            continue;
        };
        if let Some(e) = seen.journal.into_iter().find(|e| e.contract_id == contract)
            && e.state != STATES[0]
            && e.state != STATES[1]
        {
            return Ok(e.states);
        }
    }
    Err("the reassignment did not finish".into())
}

fn observe(env: &mut dyn NetEnv, m: PartyId, contract: ContractId) -> Result<Observations, String> {
    let journal_states = wait_for_the_end(env, contract)?;
    env.settle();
    let assign_outcomes = entries(env, Domain::Main)
        .into_iter()
        .filter(|l| {
            matches!(&l.entry.envelope, Envelope::Submission(s)
                if matches!(&s.command, Command::Assign { contract: c, .. } if c.id == contract))
        })
        .map(|l| l.entry.outcome)
        .collect();
    let mut active_on = Vec::new();
    for (who, domain) in [
        (Who::A, Domain::Coop),
        (Who::B, Domain::Bank),
        (Who::C, Domain::Main),
    ] {
        if active(env, who, domain)?.iter().any(|c| c.id == contract) {
            active_on.push(domain.label().to_string());
        }
    }
    let reanchors = on(env, Who::A, Domain::Main)?
        .lanes(m)
        .map_err(|e| e.to_string())?
        .reanchors;
    Ok(Observations {
        journal_states,
        assign_outcomes,
        active_on,
        reanchors,
    })
}

fn try_run(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
    establish_links(env)?;
    let cu = register(env, Who::A, "CU", Domain::Coop, &[Domain::Main])?;
    let m = register(env, Who::A, "M", Domain::Coop, &[Domain::Main])?;
    lane(env, Who::A, cu, Domain::Coop, LaneKind::Chain)?;
    lane(env, Who::A, m, Domain::Coop, LaneKind::Chain)?;
    lane(env, Who::A, m, Domain::Main, LaneKind::Chain)?;
    let iou = issue(
        env,
        Who::A,
        Domain::Coop,
        (cu, m, AMOUNT),
        t,
        "Iou.Create by CU for M on coop",
    )?;
    // The process exits while it is answering, so the request may well fail.
    let _ = on(env, Who::A, Domain::Coop)?.reassign(
        iou.id,
        Domain::Coop.label(),
        Domain::Main.label(),
        m,
    );
    let seen = observe(env, m, iou.id)?;
    t.attach("observations.json", seen.to_json());
    judge(&seen, t);
    Ok(())
}

pub fn run(env: &mut dyn NetEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.expect(false, &e);
    }
}
