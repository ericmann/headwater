// SPDX-License-Identifier: Apache-2.0

//! S14: links are a governance decision (`docs/scenarios.md`). Each domain records
//! its peers by its own governance's approval, and nothing moves without the record at
//! both ends.

use super::env::Who;
use super::net_env::{
    Domain, NetEnv, active, evidence, id_of, issue, lane, on, register, send_bytes, submission_id,
    submit_and_read,
};
use super::transcript::Transcript;
use super::{Run, Scenario, Topology};
use crate::client::CommandRequest;
use crate::governance::domain_link_record;
use hw_ledger::build::{assign_command, unassign_command};
use hw_participant::LaneKind;
use hw_types::canon::to_bytes;
use hw_types::records::Inbound;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S14";
pub const TITLE: &str = "links are a governance decision";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S14, in order.
pub const ASSERTIONS: &[&str] = &["S14-E1", "S14-E2", "S14-E3", "S14-E4", "S14-E5", "S14-E6"];

/// scenarios.md S14: `Iou { issuer: CU, owner: M, amount: 100 }`.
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

/// The bytes of a link by which `from` records `to`, approved by `signers` of `from`'s
/// members.
fn record(
    env: &mut dyn NetEnv,
    from: Domain,
    to: Domain,
    signers: &[u32],
    nonce: u8,
) -> Result<Vec<u8>, String> {
    let own = id_of(env, from);
    let peer = env.genesis(to);
    let keys = env.governance_keys(from);
    domain_link_record(own, peer, Inbound::Any, true, [nonce; 16], &keys, signers)
        .map(|envelope| to_bytes(&envelope))
        .map_err(|e| e.to_string())
}

fn try_run(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
    let cu = register(env, Who::A, "CU", Domain::Coop, &[Domain::Main])?;
    let m = register(env, Who::A, "M", Domain::Coop, &[Domain::Main])?;
    lane(env, Who::A, cu, Domain::Coop, LaneKind::Chain)?;
    lane(env, Who::A, m, Domain::Coop, LaneKind::Chain)?;
    lane(env, Who::A, m, Domain::Main, LaneKind::Chain)?;
    let threshold = env.config().governance.threshold;
    let all: Vec<u32> = (0..threshold).collect();
    let short = &all[..all.len().saturating_sub(1)];

    let bytes = record(env, Domain::Coop, Domain::Main, short, 1)?;
    let outcome = send_bytes(
        env,
        Domain::Coop,
        &bytes,
        t,
        "coop links main, one approval short",
    )?;
    t.assert_outcome(
        "S14-E1",
        &outcome,
        &Outcome::Rejected(Reject::Governance),
        "below the threshold",
    );

    let accepted = record(env, Domain::Coop, Domain::Main, &all, 2)?;
    let outcome = send_bytes(env, Domain::Coop, &accepted, t, "coop links main")?;
    let main = id_of(env, Domain::Main);
    let links = on(env, Who::A, Domain::Coop)?
        .links()
        .map_err(|e| e.to_string())?;
    let listed = links
        .iter()
        .any(|l| l.peer_id == main && l.active && l.inbound == "any");
    t.assert_that(
        "S14-E2",
        outcome == ACCEPTED && listed,
        "the record is accepted and coop lists main as active, taking anything",
    );

    let outcome = send_bytes(
        env,
        Domain::Coop,
        &accepted,
        t,
        "the accepted record again, byte for byte",
    )?;
    t.assert_outcome(
        "S14-E3",
        &outcome,
        &Outcome::Rejected(Reject::Duplicate),
        "a resubmitted link",
    );

    let bytes = record(env, Domain::Coop, Domain::Coop, &all, 3)?;
    let outcome = send_bytes(env, Domain::Coop, &bytes, t, "coop links itself")?;
    t.assert_outcome(
        "S14-E4",
        &outcome,
        &Outcome::Rejected(Reject::BadArgs),
        "a link whose peer is the domain itself",
    );

    let iou = issue(
        env,
        Who::A,
        Domain::Coop,
        (cu, m, AMOUNT),
        t,
        "Iou.Create by CU for M on coop",
    )?;
    let bank = id_of(env, Domain::Bank);
    let toward_bank = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(m, unassign_command(&iou, bank)),
        t,
        "Unassign by M on coop, toward bank",
    )?;
    let still_there = active(env, Who::A, Domain::Coop)?
        .iter()
        .any(|c| c.id == iou.id);
    t.assert_that(
        "S14-E5",
        toward_bank.outcome() == Outcome::Rejected(Reject::UnknownDomain) && still_there,
        "no link for bank: the unassign is refused and the contract stays on coop",
    );

    let unassigned = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(m, unassign_command(&iou, main)),
        t,
        "Unassign by M on coop, toward main",
    )?;
    let bundle = evidence(env, Who::A, Domain::Coop, submission_id(&unassigned)?)?;
    let assign = CommandRequest::new(m, assign_command(iou.clone(), bundle));
    let refused = submit_and_read(
        env,
        Who::A,
        Domain::Main,
        &assign,
        t,
        "Assign by M on main, which has no link for coop",
    )?;
    let bytes = record(env, Domain::Main, Domain::Coop, &all, 4)?;
    let linked = send_bytes(env, Domain::Main, &bytes, t, "main links coop")?;
    let arrived = submit_and_read(
        env,
        Who::A,
        Domain::Main,
        &assign,
        t,
        "the same Assign by M on main",
    )?;
    t.assert_that(
        "S14-E6",
        unassigned.outcome() == ACCEPTED
            && refused.outcome() == Outcome::Rejected(Reject::UnknownDomain)
            && linked == ACCEPTED
            && arrived.outcome() == ACCEPTED,
        "the contract leaves coop, is refused until main links coop, and then arrives",
    );
    Ok(())
}

pub fn run(env: &mut dyn NetEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.expect(false, &e);
    }
}
