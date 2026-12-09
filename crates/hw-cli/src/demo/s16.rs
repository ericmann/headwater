// SPDX-License-Identifier: Apache-2.0

//! S16: a reassignment cannot be forged, replayed or bent (`docs/scenarios.md`). The
//! assigns here are ones the orchestrator would not send: the scenario builds them and
//! has a participant sign them.

use super::env::{Located, Who};
use super::net_env::{
    Domain, NetEnv, active, evidence, id_of, issue, lane, on, register, submission_entry,
    submission_id, submit_and_read,
};
use super::s15::{Setup, setup};
use super::transcript::Transcript;
use super::{Run, Scenario, Topology};
use crate::client::CommandRequest;
use crate::commands::transfer_request;
use hw_adversary::forge::reattest_with_fresh_key;
use hw_contracts::iou::IouArgs;
use hw_contracts::proposal::Action;
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_ledger::build::{assign_command, unassign_command};
use hw_participant::LaneKind;
use hw_types::batch::Evidence;
use hw_types::contract::Contract;
use hw_types::ids::{PartyId, SubmissionId};
use hw_types::records::Command;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S16";
pub const TITLE: &str = "a reassignment cannot be forged, replayed or bent";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S16, in order.
pub const ASSERTIONS: &[&str] = &[
    "S16-E1", "S16-E2", "S16-E3", "S16-E4", "S16-E5", "S16-E6", "S16-E7", "S16-E8", "S16-E9",
    "S16-E10", "S16-E11",
];

/// scenarios.md S16: the amount an assign claims instead of 100.
const INFLATED_AMOUNT: u64 = 1000;
/// The amount of the other `Iou`s of this scenario.
const AMOUNT: u64 = 100;
/// The seed of the ordering key the adversary makes.
const ADVERSARY_SEED: [u8; 32] = [66; 32];
const MICROS_PER_MS: u64 = 1_000;
/// How far ahead the proposal's expiry is: it is never reached.
const FAR_FUTURE_MS: u64 = 3_600_000;
/// The id of the one submission two parties authorize.
const TREASURY_ID: SubmissionId = SubmissionId([16; 16]);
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

fn bad_evidence() -> Outcome {
    Outcome::Rejected(Reject::BadEvidence)
}

/// `party` presents an assign of `contract` with `bundle` on `main`.
fn present(
    env: &mut dyn NetEnv,
    who: Who,
    party: PartyId,
    contract: &Contract,
    bundle: Evidence,
    t: &mut Transcript,
    what: &str,
) -> Result<Outcome, String> {
    let request = CommandRequest::new(party, assign_command(contract.clone(), bundle));
    Ok(submit_and_read(env, who, Domain::Main, &request, t, what)?.outcome())
}

/// Unassign `contract` toward `main` as `party`, with a registration ordered beside it
/// so that the evidence has a Merkle path to speak of.
fn unassign_in_company(
    env: &mut dyn NetEnv,
    party: PartyId,
    contract: &Contract,
    t: &mut Transcript,
) -> Result<Located, String> {
    let main = id_of(env, Domain::Main);
    let api = on(env, Who::A, Domain::Coop)?;
    let sid = api
        .submit_command(&CommandRequest::new(
            party,
            unassign_command(contract, main),
        ))
        .map_err(|e| e.to_string())?;
    api.create_party("bystander").map_err(|e| e.to_string())?;
    env.settle();
    let found =
        submission_entry(env, Domain::Coop, &sid).ok_or("the unassign is not in the feed")?;
    t.event(
        found.entry.record_time,
        "Unassign by M on coop, toward main",
    );
    t.outcome(found.entry.record_time, &found.outcome(), found.height);
    Ok(found)
}

/// The checks on the contract in transit and its delivery (E1 to E8).
fn bend(env: &mut dyn NetEnv, s: &Setup, t: &mut Transcript) -> Result<(), String> {
    let unassigned = unassign_in_company(env, s.m, &s.iou, t)?;
    t.expect_outcome(&unassigned.outcome(), &ACCEPTED, "the contract leaves coop");
    let genuine = evidence(env, Who::A, Domain::Coop, submission_id(&unassigned)?)?;

    let spend = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &transfer_request(s.m, s.iou.id, s.k),
        t,
        "Iou.Transfer by M on coop",
    )?;
    t.assert_outcome(
        "S16-E1",
        &spend.outcome(),
        &Outcome::Rejected(Reject::ContractNotActive),
        "the contract is spent at its source",
    );

    let mut inflated = s.iou.clone();
    inflated.args = IouArgs {
        issuer: s.cu,
        owner: s.m,
        amount: INFLATED_AMOUNT,
    }
    .to_bytes();
    let outcome = present(
        env,
        Who::A,
        s.m,
        &inflated,
        genuine.clone(),
        t,
        "Assign by M with the amount changed to 1000",
    )?;
    t.assert_outcome("S16-E2", &outcome, &bad_evidence(), "a changed contract");

    let mut attestation = genuine.clone();
    attestation.attestation[0] ^= 1;
    let first = present(
        env,
        Who::A,
        s.m,
        &s.iou,
        attestation,
        t,
        "Assign by M with a byte of the attestation flipped",
    )?;
    let mut path = genuine.clone();
    match path.path.first_mut() {
        Some(node) => node[0] ^= 1,
        // The unassign was ordered alone: a node that should not be there.
        None => path.path.push([1; 32]),
    }
    let second = present(
        env,
        Who::A,
        s.m,
        &s.iou,
        path,
        t,
        "Assign by M with a node of the Merkle path flipped",
    )?;
    t.assert_that(
        "S16-E3",
        first == bad_evidence() && second == bad_evidence(),
        "a bundle with one byte changed",
    );

    // Another Iou, and an unassign of it that coop refuses: CU may not move it.
    let other = issue(
        env,
        Who::A,
        Domain::Coop,
        (s.cu, s.m, AMOUNT),
        t,
        "a second Iou.Create by CU for M on coop",
    )?;
    let main = id_of(env, Domain::Main);
    let refused = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(s.cu, unassign_command(&other, main)),
        t,
        "Unassign by CU of the second Iou",
    )?;
    t.expect(
        !refused.outcome().is_accepted(),
        "coop rejects that unassign",
    );
    let rejected = evidence(env, Who::A, Domain::Coop, submission_id(&refused)?)?;
    let outcome = present(
        env,
        Who::A,
        s.m,
        &other,
        rejected,
        t,
        "Assign by M with the evidence of the rejected unassign",
    )?;
    t.assert_outcome("S16-E4", &outcome, &bad_evidence(), "a rejected unassign");

    let forged = reattest_with_fresh_key(&genuine, &ADVERSARY_SEED);
    let outcome = present(
        env,
        Who::A,
        s.m,
        &s.iou,
        forged,
        t,
        "Assign by M with evidence attested by a new key under coop's domain id",
    )?;
    t.assert_outcome("S16-E5", &outcome, &bad_evidence(), "another ordering key");

    lane(env, Who::B, s.k, Domain::Main, LaneKind::Chain)?;
    let outcome = present(
        env,
        Who::B,
        s.k,
        &s.iou,
        genuine.clone(),
        t,
        "Assign by K, no stakeholder, with the genuine evidence",
    )?;
    t.assert_outcome(
        "S16-E6",
        &outcome,
        &Outcome::Rejected(Reject::Authorization),
        "a stranger delivers it",
    );

    let outcome = present(
        env,
        Who::A,
        s.m,
        &s.iou,
        genuine.clone(),
        t,
        "Assign by M with the genuine evidence",
    )?;
    t.assert_outcome("S16-E7", &outcome, &ACCEPTED, "the genuine assign");

    let outcome = present(
        env,
        Who::A,
        s.m,
        &s.iou,
        genuine,
        t,
        "the same Assign again",
    )?;
    let copies = active(env, Who::C, Domain::Main)?
        .iter()
        .filter(|c| c.id == s.iou.id)
        .count();
    t.assert_that(
        "S16-E8",
        outcome == Outcome::Rejected(Reject::Replay) && copies == 1,
        "a second delivery is refused and main holds the contract once",
    );

    let by_issuer = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(s.cu, unassign_command(&other, main)),
        t,
        "Unassign by CU, the issuer, of M's other Iou on coop",
    )?;
    t.assert_outcome(
        "S16-E9",
        &by_issuer.outcome(),
        &Outcome::Rejected(Reject::Authorization),
        "the issuer is not a reassigner",
    );
    Ok(())
}

/// A `Treasury` of one member, M, and the open `Proposal` M makes on it.
fn proposal(env: &mut dyn NetEnv, m: PartyId, t: &mut Transcript) -> Result<Contract, String> {
    let treasury_party = register(env, Who::A, "T", Domain::Coop, &[])?;
    lane(env, Who::A, treasury_party, Domain::Coop, LaneKind::Chain)?;
    let create = Command::Create {
        template: "Treasury".into(),
        args: TreasuryArgs {
            treasury_party,
            members: vec![m],
            threshold: 1,
            label: "ops".into(),
        }
        .to_bytes(),
    };
    let deadline =
        env.now_micros(Domain::Coop) + env.config().submit.max_sequencing_ms * MICROS_PER_MS;
    let api = on(env, Who::A, Domain::Coop)?;
    let member = api
        .authorize(m, TREASURY_ID, deadline, &create)
        .map_err(|e| e.to_string())?;
    api.submit_command(&CommandRequest {
        party: treasury_party,
        command: create,
        co: vec![member],
        fixed: Some((TREASURY_ID, deadline)),
        lane: None,
    })
    .map_err(|e| e.to_string())?;
    env.settle();
    let find = |env: &mut dyn NetEnv, template: &str| -> Result<Contract, String> {
        active(env, Who::A, Domain::Coop)?
            .into_iter()
            .find(|c| c.template == template)
            .ok_or_else(|| format!("no {template} in the store"))
    };
    let treasury = find(env, "Treasury")?;
    let expires_at = env.now_micros(Domain::Coop) + FAR_FUTURE_MS * MICROS_PER_MS;
    let propose = Command::Exercise {
        contract_id: treasury.id,
        choice: "Propose".into(),
        args: ProposeArgs {
            member: m,
            action: Action::IssueIou {
                owner: m,
                amount: AMOUNT,
            },
            expires_at,
        }
        .to_bytes(),
    };
    submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(m, propose),
        t,
        "Treasury.Propose by M on coop",
    )?;
    find(env, "Proposal")
}

fn try_run(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
    let s = setup(env, t)?;
    bend(env, &s, t)?;

    let main = id_of(env, Domain::Main);
    let open = proposal(env, s.m, t)?;
    let moved = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(s.m, unassign_command(&open, main)),
        t,
        "Unassign by M of the open Proposal",
    )?;
    t.assert_outcome(
        "S16-E10",
        &moved.outcome(),
        &Outcome::Rejected(Reject::NotReassignable),
        "a proposal does not move",
    );

    // An issuer main has never heard of.
    let issuer = register(env, Who::A, "CU2", Domain::Coop, &[])?;
    lane(env, Who::A, issuer, Domain::Coop, LaneKind::Chain)?;
    let theirs = issue(
        env,
        Who::A,
        Domain::Coop,
        (issuer, s.m, AMOUNT),
        t,
        "Iou.Create by CU2, unknown to main, for M on coop",
    )?;
    let left = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(s.m, unassign_command(&theirs, main)),
        t,
        "Unassign by M toward main",
    )?;
    let bundle = evidence(env, Who::A, Domain::Coop, submission_id(&left)?)?;
    let early = present(
        env,
        Who::A,
        s.m,
        &theirs,
        bundle.clone(),
        t,
        "Assign by M before CU2 is registered on main",
    )?;
    let api = on(env, Who::A, Domain::Coop)?;
    let registration = api.registration(issuer).map_err(|e| e.to_string())?;
    on(env, Who::A, Domain::Main)?
        .relay_registration(&registration)
        .map_err(|e| e.to_string())?;
    env.settle();
    let later = present(
        env,
        Who::A,
        s.m,
        &theirs,
        bundle,
        t,
        "the same Assign after the registration is relayed",
    )?;
    t.assert_that(
        "S16-E11",
        early == Outcome::Rejected(Reject::UnknownParty) && later == ACCEPTED,
        "an unknown issuer holds the contract back until it is registered",
    );
    Ok(())
}

pub fn run(env: &mut dyn NetEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.expect(false, &e);
    }
}
