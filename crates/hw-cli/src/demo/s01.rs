// SPDX-License-Identifier: Apache-2.0

//! S1: register, delegate, transact (`docs/scenarios.md`).

use super::Scenario;
use super::env::{DemoEnv, Located, Who, find_entry, registration_entry, submission_entry};
use super::transcript::Transcript;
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
/// The numbered assertions of this scenario; none are registered yet.
pub const ASSERTIONS: &[&str] = &[];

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
        run,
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

/// Register A and B, give A one lane, and create `Iou { A, B, 100 }`.
pub fn setup(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<World, String> {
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
    t.expect_outcome(&outcome_of(&reg), &Outcome::Accepted, "A's registration");

    let del = find_entry(
        env,
        |e| matches!(e, Envelope::Delegation(d) if d.party == a),
    )
    .ok_or("A's delegation is not in the batch feed")?;
    t.event(del.entry.record_time, "Delegation party=A kind=Chain");
    t.outcome(del.entry.record_time, &outcome_of(&del), del.height);
    t.expect_outcome(&outcome_of(&del), &Outcome::Accepted, "A's delegation");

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
    t.expect_outcome(&outcome_of(&create), &Outcome::Accepted, "the create");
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
    let w = setup(env, t)?;
    let revealed = w.auth.pk.len() + w.auth.sig.len() + w.auth.c_next.len();
    t.measured(
        "revealed_bytes",
        format!(
            "{revealed} ({} + {} + {})",
            w.auth.pk.len(),
            w.auth.sig.len(),
            w.auth.c_next.len()
        ),
    );
    t.measured("canonical_authorization_bytes", to_bytes(&w.auth).len());
    t.expect(
        revealed == REVEALED_BYTES,
        "the revealed key, signature and next commitment total 129 bytes",
    );

    let mut digests = Vec::new();
    for who in [Who::A, Who::B, Who::C] {
        let h = env.participant(who).health().map_err(|e| e.to_string())?;
        t.measured(
            &format!("state_digest_{}", who_name(who)),
            hw_types::hexfmt::encode(&h.state_digest),
        );
        digests.push(h.state_digest);
    }
    t.expect(
        digests.windows(2).all(|p| p[0] == p[1]),
        "participants a, b and c report the same state digest",
    );

    let listing = env
        .participant(Who::A)
        .lanes(w.a)
        .map_err(|e| e.to_string())?;
    t.measured("root_signatures", listing.root_signatures);
    t.expect(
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
