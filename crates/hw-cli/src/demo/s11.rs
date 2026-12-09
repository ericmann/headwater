// SPDX-License-Identifier: Apache-2.0

//! S11: an adversary who has the key (`docs/scenarios.md`). The adversary is handed
//! each classical private key `adversary.tau_ms` after it first observes the public
//! key; every defence is shown against an attacker who really has the key.

use super::env::{DemoEnv, Who};
use super::s08::transfer_command;
use super::transcript::Transcript;
use super::{Run, Scenario, Topology, iou_create, new_party, submit_and_read};
use crate::client::CommandRequest;
use hw_contracts::iou::IouArgs;
use hw_ledger::evidence::verify_evidence;
use hw_participant::LaneRequest;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, Envelope};
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S11";
pub const TITLE: &str = "an adversary who has the key";
/// The adversary needs the escrow, the tap and one unsealed participant (SPEC 6.5).
pub const SETTINGS: &str = include_str!("../../../../deploy/scenarios/S11.env");
/// One assertion per `Expect:` line of scenarios.md S11, in order.
pub const ASSERTIONS: &[&str] = &["S11-E1", "S11-E2", "S11-E3", "S11-E4", "S11-E5", "S11-E6"];

/// A holds two Ious of these amounts; scenarios.md S11 forges a transfer of "A's
/// other Iou".
const FIRST_AMOUNT: u64 = 100;
const OTHER_AMOUNT: u64 = 200;
/// Amount of the extra Ious A and B create while the tap watches.
const TAPPED_AMOUNT: u64 = 1;
/// The party the adversary would hand A's other Iou to.
const ADVERSARY_PARTY: PartyId = PartyId([0xAD; 32]);
/// How far before the honest transfer's record time the backdated claim reaches.
const BACKDATE_MICROS: u64 = 1_000_000;
/// A backdated claim never goes below this record time, in microseconds.
const EARLIEST_CLAIM_MICROS: u64 = 1_000_000;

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

fn find_iou(
    env: &mut dyn DemoEnv,
    who: Who,
    holder: PartyId,
    issuer: PartyId,
    owner: PartyId,
    amount: u64,
) -> Result<ContractId, String> {
    let want = IouArgs {
        issuer,
        owner,
        amount,
    }
    .to_bytes();
    env.participant(who)
        .contracts(Some("Iou"), Some(holder))
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|c| c.args == want)
        .map(|c| c.id)
        .ok_or_else(|| "the Iou is not in the store".to_string())
}

fn lane(env: &mut dyn DemoEnv, who: Who, party: PartyId) -> Result<(), String> {
    env.participant(who)
        .create_lanes(
            party,
            &LaneRequest {
                count: 1,
                ..LaneRequest::default()
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The submission and first authorization of a sequenced entry.
fn revealed(envelope: &Envelope) -> Result<(SubmissionId, Authorization), String> {
    match envelope {
        Envelope::Submission(s) => s
            .authorizations
            .first()
            .map(|a| (s.submission_id, a.clone()))
            .ok_or_else(|| "the submission carries no authorization".to_string()),
        _ => Err("the entry is not a submission".to_string()),
    }
}

/// Let the ledger order a forgery the adversary submitted, and read its outcome.
fn read_forgery(
    env: &mut dyn DemoEnv,
    t: &mut Transcript,
    bytes: &[u8],
    what: &str,
) -> Result<Outcome, String> {
    env.settle();
    let (record_time, outcome, height) = env
        .outcome_of(bytes)
        .ok_or("the forgery is not in the batch feed")?;
    t.event(record_time, what);
    t.outcome(record_time, &outcome, height);
    Ok(outcome)
}

fn no_adversary<T>() -> Result<T, String> {
    Err("this environment has no adversary".to_string())
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let a = new_party(env, Who::A, "A")?;
    let b = new_party(env, Who::B, "B")?;
    lane(env, Who::A, a)?;
    lane(env, Who::B, b)?;
    env.settle();

    // Setup: A holds two Ious; A transfers the first to B, which reveals a key.
    for amount in [FIRST_AMOUNT, OTHER_AMOUNT] {
        let req = CommandRequest::new(a, iou_create(a, a, amount));
        let created = submit_and_read(env, Who::A, &req, t, "Iou.Create issuer=A owner=A")?;
        t.expect_outcome(&created.outcome(), &Outcome::Accepted, "A creates an Iou");
    }
    let first = find_iou(env, Who::A, a, a, a, FIRST_AMOUNT)?;
    let other = find_iou(env, Who::A, a, a, a, OTHER_AMOUNT)?;
    let req = CommandRequest::new(a, transfer_command(first, b));
    let transfer = submit_and_read(env, Who::A, &req, t, "Iou.Transfer new_owner=B by A")?;
    t.expect_outcome(
        &transfer.outcome(),
        &Outcome::Accepted,
        "A's transfer is sequenced",
    );
    let (transfer_sid, auth) = revealed(&transfer.entry.envelope)?;
    let pk = auth.pk.clone();
    t.measured_count("revealed_key_bytes", pk.len() as u64);
    let theft = transfer_command(other, ADVERSARY_PARTY);

    // 1. A new transfer of A's other Iou, signed with the recovered sk_i.
    let bytes = env
        .adversary()
        .map_or_else(no_adversary, |adv| adv.forge_reuse(&pk, a, &theft, None))?;
    let o = read_forgery(env, t, &bytes, "Iou.Transfer signed with the recovered key")?;
    t.assert_outcome(
        "S11-E1",
        &o,
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "a new transfer under the recovered key",
    );

    // 2. A backdated max_sequencing_time and a claimed index.
    let backdated = transfer
        .entry
        .record_time
        .saturating_sub(BACKDATE_MICROS)
        .max(EARLIEST_CLAIM_MICROS);
    let bytes = env.adversary().map_or_else(no_adversary, |adv| {
        adv.forge_backdated(&pk, a, &theft, auth.index, backdated, None)
    })?;
    let o = read_forgery(
        env,
        t,
        &bytes,
        "Iou.Transfer with a backdated max_sequencing_time and a claimed index",
    )?;
    t.verdict_note("nothing the submitter claims about time is consulted");
    t.assert_outcome(
        "S11-E2",
        &o,
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "a backdated claim under the recovered key",
    );

    // 3. A Delegation for A signed with a classical key in place of the root signature.
    let bytes = env
        .adversary()
        .map_or_else(no_adversary, |adv| adv.forge_delegation(&pk, a, None))?;
    let o = read_forgery(
        env,
        t,
        &bytes,
        "Delegation party=A signed with a classical key",
    )?;
    t.assert_outcome(
        "S11-E3",
        &o,
        &Outcome::Rejected(Reject::BadRootSignature),
        "a delegation without the root signature",
    );

    // 4. Evidence: the forged historical transfer fails, the genuine bundle verifies.
    let genuine = env
        .participant(Who::A)
        .evidence(transfer_sid)
        .map_err(|e| e.to_string())?
        .ok_or("the participant has no evidence for the transfer")?;
    let ordering_pk = env.genesis().ordering_pk;
    let forged = env.adversary().map_or_else(no_adversary, |adv| {
        adv.forge_evidence(&pk, a, &genuine, &theft, None)
    })?;
    let verdict = verify_evidence(&forged, hw_types::alg::V1_ORDERING, &ordering_pk);
    t.measured_text(
        "forged_evidence",
        &verdict
            .as_ref()
            .err()
            .map_or_else(|| "verified".to_string(), ToString::to_string),
    );
    t.assert_that(
        "S11-E4",
        verdict.is_err(),
        "the forged evidence bundle does not verify",
    );
    t.assert_that(
        "S11-E4",
        verify_evidence(&genuine, hw_types::alg::V1_ORDERING, &ordering_pk).is_ok(),
        "the genuine bundle for the same lane index verifies",
    );

    // 5. A (sealed) transacts through the tap: it sees no key early.
    let req = CommandRequest::new(a, iou_create(a, a, TAPPED_AMOUNT));
    let sealed = submit_and_read(
        env,
        Who::A,
        &req,
        t,
        "Iou.Create by A, sealed, through the tap",
    )?;
    t.expect_outcome(&sealed.outcome(), &Outcome::Accepted, "A's sealed create");
    let early_sealed = env
        .adversary()
        .map_or_else(no_adversary, |adv| adv.observed())?
        .keys_seen_early;
    t.measured_count("keys_seen_early_sealed", early_sealed);
    t.assert_that(
        "S11-E5",
        early_sealed == 0,
        "with sealed submissions the tap sees no key before its batch is published",
    );

    // 6. B (unsealed) transacts through the tap: it sees keys early, and a forgery
    // with one of them still fails because the honest submission is sequenced first.
    let held = find_iou(env, Who::B, b, a, b, FIRST_AMOUNT)?;
    let req = CommandRequest::new(b, transfer_command(held, a));
    let unsealed = submit_and_read(
        env,
        Who::B,
        &req,
        t,
        "Iou.Transfer new_owner=A by B, unsealed",
    )?;
    t.expect_outcome(
        &unsealed.outcome(),
        &Outcome::Accepted,
        "B's unsealed transfer",
    );
    let (_, b_auth) = revealed(&unsealed.entry.envelope)?;
    let early_unsealed = env
        .adversary()
        .map_or_else(no_adversary, |adv| adv.observed())?
        .keys_seen_early;
    t.measured_count("keys_seen_early_unsealed", early_unsealed);
    t.assert_that(
        "S11-E6",
        early_unsealed > 0,
        "with unsealed submissions the tap sees keys before their batch is published",
    );
    let command: Command = iou_create(b, b, TAPPED_AMOUNT);
    let bytes = env.adversary().map_or_else(no_adversary, |adv| {
        adv.forge_reuse(&b_auth.pk, b, &command, None)
    })?;
    let o = read_forgery(env, t, &bytes, "Iou.Create signed with B's recovered key")?;
    t.assert_outcome(
        "S11-E6",
        &o,
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "a forgery with a key seen early, after the honest submission",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
