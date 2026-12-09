// SPDX-License-Identifier: Apache-2.0

//! S21: a contract left in transit (`docs/scenarios.md`, PROTO 15.5). The source has
//! let the contract go; only the target's decision can finish the move, and a target
//! that refuses the link decides nothing. This is a limitation, shown as one.

use super::env::Who;
use super::net_env::{
    Domain, NetEnv, active, evidence, id_of, on, send_bytes, submission_id, submit_and_read,
};
use super::s15::setup;
use super::transcript::{Transcript, known_limitation_title};
use super::{Run, Scenario, Topology};
use crate::client::CommandRequest;
use crate::governance::domain_link_record;
use hw_ledger::build::{assign_command, reclaim_command, unassign_command};
use hw_types::canon::to_bytes;
use hw_types::records::Inbound;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S21";
pub const TITLE: &str = known_limitation_title();
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S21, in order.
pub const ASSERTIONS: &[&str] = &["S21-E1", "S21-E2", "S21-E3"];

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

/// `main`'s governance records `coop` as linked or not.
fn relink(
    env: &mut dyn NetEnv,
    linked: bool,
    nonce: u8,
    t: &mut Transcript,
    what: &str,
) -> Result<(), String> {
    let own = id_of(env, Domain::Main);
    let peer = env.genesis(Domain::Coop);
    let keys = env.governance_keys(Domain::Main);
    let signers: Vec<u32> = (0..env.config().governance.threshold).collect();
    let record = domain_link_record(
        own,
        peer,
        Inbound::Any,
        linked,
        [nonce; 16],
        &keys,
        &signers,
    )
    .map_err(|e| e.to_string())?;
    let outcome = send_bytes(env, Domain::Main, &to_bytes(&record), t, what)?;
    t.expect_outcome(&outcome, &ACCEPTED, "main's governance records it");
    Ok(())
}

fn try_run(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
    let s = setup(env, t)?;
    let main = id_of(env, Domain::Main);
    let left = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(s.m, unassign_command(&s.iou, main)),
        t,
        "Unassign by M on coop, toward main",
    )?;
    t.expect_outcome(&left.outcome(), &ACCEPTED, "the contract leaves coop");
    let bundle = evidence(env, Who::A, Domain::Coop, submission_id(&left)?)?;
    let assign = CommandRequest::new(s.m, assign_command(s.iou.clone(), bundle));

    relink(env, false, 21, t, "main unlinks coop")?;
    let refused = submit_and_read(env, Who::A, Domain::Main, &assign, t, "Assign by M on main")?;
    let mut nowhere = true;
    for (who, domain) in [
        (Who::A, Domain::Coop),
        (Who::B, Domain::Bank),
        (Who::C, Domain::Main),
    ] {
        nowhere &= !active(env, who, domain)?.iter().any(|c| c.id == s.iou.id);
    }
    let seen = on(env, Who::A, Domain::Coop)?
        .reassignments()
        .map_err(|e| e.to_string())?;
    let outbound = seen.outbound.iter().any(|(_, c)| *c == s.iou.id);
    t.assert_that(
        "S21-E1",
        refused.outcome() == Outcome::Rejected(Reject::UnknownDomain) && nowhere && outbound,
        "the assign is refused, the contract is active nowhere and coop holds it outbound",
    );

    let proof = evidence(env, Who::A, Domain::Main, submission_id(&refused)?)?;
    let reclaim = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(s.m, reclaim_command(proof)),
        t,
        "Reclaim by M on coop with the rejected assign",
    )?;
    t.assert_outcome(
        "S21-E2",
        &reclaim.outcome(),
        &Outcome::Rejected(Reject::BadEvidence),
        "a missing link is no refusal the source can act on",
    );

    relink(env, true, 22, t, "main links coop again")?;
    let arrived = submit_and_read(
        env,
        Who::A,
        Domain::Main,
        &assign,
        t,
        "the same Assign by M on main",
    )?;
    t.assert_outcome(
        "S21-E3",
        &arrived.outcome(),
        &ACCEPTED,
        "the contract arrives once main will hear coop",
    );
    Ok(())
}

pub fn run(env: &mut dyn NetEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.expect(false, &e);
    }
}
