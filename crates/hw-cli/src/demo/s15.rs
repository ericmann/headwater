// SPDX-License-Identifier: Apache-2.0

//! S15: a contract moves from a tributary domain to the shared domain
//! (`docs/scenarios.md`). The participant's orchestrator, which `hw reassign` calls,
//! unassigns on `coop` and assigns on `main` with `coop`'s evidence.

use super::env::{Located, Who};
use super::net_env::{
    Domain, NetEnv, active, establish_links, evidence, issue, lane, last_entry, on, register,
    submission_id, submit_and_read,
};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology};
use crate::commands::transfer_request;
use hw_ledger::evidence::verify_evidence;
use hw_participant::LaneKind;
use hw_types::canon::to_bytes;
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, PartyId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::Outcome;

pub const ID: &str = "S15";
pub const TITLE: &str = "a contract moves from a tributary domain to the shared domain";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S15, in order.
pub const ASSERTIONS: &[&str] = &["S15-E1", "S15-E2", "S15-E3", "S15-E4", "S15-E5"];

/// scenarios.md S15: `Iou { issuer: CU, owner: M, amount: 100 }`.
const AMOUNT: u64 = 100;
/// The outcome the ledger gives an accepted record.
const ACCEPTED: Outcome = Outcome::Accepted;

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        topology: Topology::Network,
        run: Run::Network(run),
    }
}

/// Who and what S15 starts with.
pub(super) struct Setup {
    #[allow(dead_code)] // read by the scenarios that start from this setup
    pub cu: PartyId,
    pub m: PartyId,
    pub k: PartyId,
    pub iou: Contract,
}

/// The setup of S15, which S16 and S21 take over: the links, CU and M registered on
/// `coop` and `main` with their lanes, K on `main`, and CU's `Iou` for M on `coop`.
pub(super) fn setup(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<Setup, String> {
    establish_links(env)?;
    let cu = register(env, Who::A, "CU", Domain::Coop, &[Domain::Main])?;
    let m = register(env, Who::A, "M", Domain::Coop, &[Domain::Main])?;
    let k = register(env, Who::B, "K", Domain::Main, &[])?;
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
    Ok(Setup { cu, m, k, iou })
}

/// The entry of `domain` whose command `pick` accepts.
fn command_entry(
    env: &mut dyn NetEnv,
    domain: Domain,
    pick: impl Fn(&Command) -> bool,
) -> Option<Located> {
    last_entry(
        env,
        domain,
        |e| matches!(e, Envelope::Submission(s) if pick(&s.command)),
    )
}

fn print(t: &mut Transcript, found: &Located, what: &str) {
    t.event(found.entry.record_time, what);
    t.outcome(found.entry.record_time, &found.outcome(), found.height);
}

/// Whether every participant reports one digest for `main` and holds `contract` there.
fn main_agrees(env: &mut dyn NetEnv, contract: ContractId) -> Result<bool, String> {
    let mut digests = Vec::new();
    let mut held = true;
    for who in [Who::A, Who::B, Who::C] {
        let health = on(env, who, Domain::Main)?
            .health()
            .map_err(|e| e.to_string())?;
        digests.push(health.state_digest);
        held &= active(env, who, Domain::Main)?
            .iter()
            .any(|c| c.id == contract);
    }
    Ok(held && digests.windows(2).all(|d| d[0] == d[1]))
}

fn try_run(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
    let s = setup(env, t)?;
    let id = s.iou.id;
    t.measured_id("contract", IdKind::Contract, &id.0);

    on(env, Who::A, Domain::Coop)?
        .reassign(id, Domain::Coop.label(), Domain::Main.label(), s.m)
        .map_err(|e| e.to_string())?;
    env.settle();

    let unassign = command_entry(env, Domain::Coop, |c| matches!(c, Command::Unassign { .. }))
        .ok_or("no unassign is in coop's feed")?;
    print(t, &unassign, "Unassign by M on coop, toward main");
    let seen = on(env, Who::A, Domain::Coop)?
        .reassignments()
        .map_err(|e| e.to_string())?;
    let outbound = seen.outbound.iter().any(|(_, c)| *c == id);
    let absent = !active(env, Who::A, Domain::Coop)?
        .iter()
        .any(|c| c.id == id);
    t.assert_that(
        "S15-E1",
        unassign.outcome() == ACCEPTED && absent && outbound,
        "the unassign is accepted, and the contract has left coop's store for its outbound",
    );

    let assign = command_entry(env, Domain::Main, |c| matches!(c, Command::Assign { .. }))
        .ok_or("no assign is in main's feed")?;
    print(t, &assign, "Assign by M on main");
    let agreed = main_agrees(env, id)?;
    t.assert_that(
        "S15-E2",
        assign.outcome() == ACCEPTED && agreed,
        "the assign is accepted, and a, b and c hold the same contract under one digest",
    );

    let bundle = evidence(env, Who::A, Domain::Coop, submission_id(&unassign)?)?;
    let sizes = [
        ("unassign_bytes", to_bytes(&unassign.entry.envelope).len()),
        ("evidence_bytes", to_bytes(&bundle).len()),
        ("assign_bytes", to_bytes(&assign.entry.envelope).len()),
    ];
    for (name, bytes) in sizes {
        t.measured_count(name, bytes as u64);
    }
    t.assert_that(
        "S15-E3",
        sizes.iter().all(|(_, n)| *n > 0) && sizes[2].1 > sizes[1].1,
        "the sizes of the unassign, the bundle and the assign that carries it",
    );

    // What the target was given, checked as `hw evidence verify` checks it: the bundle
    // and the source's ordering key, nothing else.
    let Envelope::Submission(submission) = &assign.entry.envelope else {
        return Err("not a submission".into());
    };
    let Command::Assign {
        evidence: carried, ..
    } = &submission.command
    else {
        return Err("not an assign".into());
    };
    let key = env.genesis(Domain::Coop).ordering_pk;
    let verified =
        verify_evidence(carried, &key).is_ok() && carried.entry.envelope == unassign.entry.envelope;
    t.assert_that(
        "S15-E4",
        verified,
        "the unassign bundle verifies with coop's ordering key alone",
    );

    let transfer = submit_and_read(
        env,
        Who::A,
        Domain::Main,
        &transfer_request(s.m, id, s.k),
        t,
        "Iou.Transfer by M to K on main",
    )?;
    t.assert_outcome(
        "S15-E5",
        &transfer.outcome(),
        &ACCEPTED,
        "the contract is used on main",
    );
    Ok(())
}

pub fn run(env: &mut dyn NetEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.expect(false, &e);
    }
}
