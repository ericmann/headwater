// SPDX-License-Identifier: Apache-2.0

//! S13: one identity, three domains (`docs/scenarios.md`). A party is its root key on
//! every domain; what it signs for one domain, and every key it reveals there, is good
//! for that domain alone.

use super::env::{Located, Who};
use super::net_env::{
    Domain, NetEnv, entries, establish_links, lane, last_entry, on, register, send_bytes,
    submit_and_read,
};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology, iou_create};
use crate::client::CommandRequest;
use hw_adversary::Recovered;
use hw_adversary::forge::{Victim, cross_domain_reuse};
use hw_ledger::hashes::{domain_id, party_id};
use hw_participant::LaneKind;
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::ids::{PartyId, SubmissionId};
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S13";
pub const TITLE: &str = "one identity, three domains";
pub const SETTINGS: &str = include_str!("../../../../deploy/scenarios/S13.env");
/// One assertion per `Expect:` line of scenarios.md S13, in order.
pub const ASSERTIONS: &[&str] = &["S13-E1", "S13-E2", "S13-E3", "S13-E4", "S13-E5"];

/// scenarios.md S13: one registration and two delegations.
const ROOT_SIGNATURES: u64 = 3;
/// What M issues to itself, so that it has something to sign on `coop`.
const AMOUNT: u64 = 1;
/// The id of the submission the adversary assembles.
const FORGED_ID: SubmissionId = SubmissionId([13; 16]);
const MICROS_PER_MS: u64 = 1_000;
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

/// The registration of `party` on one domain.
fn registration(env: &mut dyn NetEnv, domain: Domain, party: PartyId) -> Option<Located> {
    last_entry(env, domain, |e| match e {
        Envelope::PartyRegistration(r) => party_id(r.root_alg, &r.root_pk) == party,
        _ => false,
    })
}

fn try_run(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
    establish_links(env)?;
    let m = register(env, Who::A, "M", Domain::Coop, &[Domain::Main])?;
    let mut accepted = true;
    for domain in [Domain::Coop, Domain::Main] {
        let found = registration(env, domain, m).ok_or("a registration is missing")?;
        t.event(
            found.entry.record_time,
            &format!("PartyRegistration of M on {}", domain.label()),
        );
        t.outcome(found.entry.record_time, &found.outcome(), found.height);
        accepted &= found.outcome() == ACCEPTED;
    }
    t.measured_id("party", IdKind::Party, &m.0);
    // Both envelopes name the one party id printed above.
    t.assert_that(
        "S13-E1",
        accepted,
        "both registrations are accepted, under one party id",
    );

    lane(env, Who::A, m, Domain::Coop, LaneKind::Chain)?;
    let main_lane = lane(env, Who::A, m, Domain::Main, LaneKind::Chain)?;
    let listing = on(env, Who::A, Domain::Main)?
        .lanes(m)
        .map_err(|e| e.to_string())?;
    t.measured_count("root_signatures", listing.root_signatures);
    t.assert_that(
        "S13-E2",
        listing.root_signatures == ROOT_SIGNATURES,
        "the root key signed one registration and two delegations",
    );

    let delegation = last_entry(
        env,
        Domain::Coop,
        |e| matches!(e, Envelope::Delegation(d) if d.party == m),
    )
    .ok_or("M's coop delegation is not in the feed")?;
    let outcome = send_bytes(
        env,
        Domain::Main,
        &to_bytes(&delegation.entry.envelope),
        t,
        "M's coop delegation, submitted to main",
    )?;
    t.assert_outcome(
        "S13-E3",
        &outcome,
        &Outcome::Rejected(Reject::WrongDomain),
        "a delegation for another domain",
    );

    let command = iou_create(m, m, AMOUNT);
    let signed = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(m, command.clone()),
        t,
        "Iou.Create by M on coop",
    )?;
    t.expect_outcome(&signed.outcome(), &ACCEPTED, "M transacts on coop");
    let outcome = send_bytes(
        env,
        Domain::Main,
        &to_bytes(&signed.entry.envelope),
        t,
        "the same submission, byte for byte, on main",
    )?;
    t.assert_outcome(
        "S13-E4",
        &outcome,
        &Outcome::Rejected(Reject::WrongDomain),
        "a submission for another domain",
    );

    // The adversary takes the key the coop submission revealed.
    let Envelope::Submission(submission) = &signed.entry.envelope else {
        return Err("not a submission".into());
    };
    let revealed = submission
        .authorizations
        .first()
        .ok_or("the submission has no authorization")?;
    let secret = env
        .escrow_secret(&revealed.pk)
        .ok_or("the escrow does not hold the revealed key")?;
    let recovered = Recovered {
        pk: revealed.pk.clone(),
        sk: secret,
        lane: revealed.delegation_id,
        index: revealed.index,
    };
    let victim = Victim {
        domain: domain_id(&env.genesis(Domain::Main)),
        party: m,
        lane: main_lane,
        alg: AlgId::from_name(&env.config().algs.lane).ok_or("unknown lane algorithm")?,
    };
    let deadline =
        env.now_micros(Domain::Main) + env.config().submit.max_sequencing_ms * MICROS_PER_MS;
    let forged = cross_domain_reuse(&recovered, &victim, FORGED_ID, deadline, command);
    let before = entries(env, Domain::Main).len();
    let outcome = send_bytes(
        env,
        Domain::Main,
        &to_bytes(&forged),
        t,
        "the adversary signs for M's main lane with the key revealed on coop",
    )?;
    t.expect(
        entries(env, Domain::Main).len() > before,
        "main ordered the forgery",
    );
    t.assert_outcome(
        "S13-E5",
        &outcome,
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "the recovered key on another domain's lane",
    );
    t.verdict_note("a key revealed on one domain opens nothing on another");
    Ok(())
}

pub fn run(env: &mut dyn NetEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.expect(false, &e);
    }
}
