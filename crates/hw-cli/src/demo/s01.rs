// SPDX-License-Identifier: Apache-2.0

//! S1: register, delegate, transact (`docs/scenarios.md`).

use super::env::{DemoEnv, Located, Who, find_entry, registration_entry, submission_entry};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology};
use crate::client::CommandRequest;
use hw_contracts::iou::IouArgs;
use hw_participant::LaneRequest;
use hw_types::canon::to_bytes;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, Envelope};
use hw_types::reject::Outcome;

pub const ID: &str = "S1";
pub const TITLE: &str = "register, delegate, transact";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S1, in order.
pub const ASSERTIONS: &[&str] = &["S1-E1", "S1-E2", "S1-E3", "S1-E4"];

/// scenarios.md S1: `Iou { issuer: A, owner: B, amount: 100 }`.
const IOU_AMOUNT: u64 = 100;
/// scenarios.md S1: the revealed key, signature and next commitment total 129 bytes
/// (33 + 64 + 32).
const REVEALED_BYTES: usize = 129;
/// scenarios.md S1: the root key signed twice (registration, delegation).
const ROOT_SIGNATURES: u64 = 2;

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

/// What S2 and later scenarios take over from a finished S1.
pub struct World {
    pub a: PartyId,
    pub b: PartyId,
    pub lane: DelegationId,
    pub create_sid: SubmissionId,
    pub create: Located,
    pub auth: Authorization,
}

fn outcome_of(l: &Located) -> Outcome {
    l.outcome()
}

/// An outcome check: numbered when S1 runs as itself, plain when a later scenario
/// uses S1 as its setup.
fn check_outcome(
    t: &mut Transcript,
    id: Option<&str>,
    actual: &Outcome,
    expected: &Outcome,
    what: &str,
) {
    match id {
        Some(id) => t.assert_outcome(id, actual, expected, what),
        None => t.expect_outcome(actual, expected, what),
    }
}

/// Register A and B, give A one lane, and create `Iou { A, B, 100 }`. Later
/// scenarios use this as their setup; its checks are plain expectations there.
pub fn setup(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<World, String> {
    setup_checked(env, t, None)
}

/// `setup`, with its three outcome checks numbered `id` when given.
pub(super) fn setup_checked(
    env: &mut dyn DemoEnv,
    t: &mut Transcript,
    id: Option<&str>,
) -> Result<World, String> {
    let a = env
        .participant(Who::A)
        .create_party("A")
        .map_err(|e| e.to_string())?;
    let b = env
        .participant(Who::B)
        .create_party("B")
        .map_err(|e| e.to_string())?;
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

    let reg = registration_entry(env, &a).ok_or("A's registration is not in the batch feed")?;
    t.event(reg.entry.record_time, "PartyRegistration party=A");
    t.outcome(reg.entry.record_time, &outcome_of(&reg), reg.height);
    check_outcome(
        t,
        id,
        &outcome_of(&reg),
        &Outcome::Accepted,
        "A's registration",
    );

    let del = find_entry(
        env,
        |e| matches!(e, Envelope::Delegation(d) if d.party == a),
    )
    .ok_or("A's delegation is not in the batch feed")?;
    t.event(del.entry.record_time, "Delegation party=A kind=Chain");
    t.outcome(del.entry.record_time, &outcome_of(&del), del.height);
    check_outcome(
        t,
        id,
        &outcome_of(&del),
        &Outcome::Accepted,
        "A's delegation",
    );

    let command = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: a,
            owner: b,
            amount: IOU_AMOUNT,
        }
        .to_bytes(),
    };
    let sid = env
        .participant(Who::A)
        .submit_command(&CommandRequest::new(a, command))
        .map_err(|e| e.to_string())?;
    env.settle();
    let create = submission_entry(env, &sid).ok_or("the create is not in the batch feed")?;
    t.event(
        create.entry.record_time,
        "Iou.Create party=A owner=B index=1",
    );
    t.outcome(
        create.entry.record_time,
        &outcome_of(&create),
        create.height,
    );
    check_outcome(
        t,
        id,
        &outcome_of(&create),
        &Outcome::Accepted,
        "the create",
    );
    let auth = match &create.entry.envelope {
        Envelope::Submission(s) => s.authorizations[0].clone(),
        _ => return Err("the create entry is not a submission".into()),
    };
    Ok(World {
        a,
        b,
        lane,
        create_sid: sid,
        create,
        auth,
    })
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let w = setup_checked(env, t, Some("S1-E1"))?;
    let revealed = w.auth.pk.len() + w.auth.sig.len() + w.auth.c_next.len();
    t.measured_text(
        "revealed_bytes",
        &format!(
            "{revealed} ({} + {} + {})",
            w.auth.pk.len(),
            w.auth.sig.len(),
            w.auth.c_next.len()
        ),
    );
    t.measured_count(
        "canonical_authorization_bytes",
        to_bytes(&w.auth).len() as u64,
    );
    t.assert_that(
        "S1-E2",
        revealed == REVEALED_BYTES,
        "the revealed key, signature and next commitment total 129 bytes",
    );

    let mut digests = Vec::new();
    for who in [Who::A, Who::B, Who::C] {
        let h = env.participant(who).health().map_err(|e| e.to_string())?;
        t.measured_id(
            &format!("state_digest_{}", who_name(who)),
            IdKind::Digest,
            &h.state_digest,
        );
        digests.push(h.state_digest);
    }
    t.assert_that(
        "S1-E3",
        digests.windows(2).all(|p| p[0] == p[1]),
        "participants a, b and c report the same state digest",
    );

    let listing = env
        .participant(Who::A)
        .lanes(w.a)
        .map_err(|e| e.to_string())?;
    t.measured_count("root_signatures", listing.root_signatures);
    t.assert_that(
        "S1-E4",
        listing.root_signatures == ROOT_SIGNATURES,
        "the root key signed exactly twice",
    );
    Ok(())
}

fn who_name(who: Who) -> &'static str {
    match who {
        Who::A => "a",
        Who::B => "b",
        Who::C => "c",
    }
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
