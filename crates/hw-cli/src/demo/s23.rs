// SPDX-License-Identifier: Apache-2.0

//! S23: a domain accepts only what its genesis names (`docs/scenarios.md`).

use super::env::{DemoEnv, Who, entries, registration_entry};
use super::s01;
use super::transcript::Transcript;
use super::{Run, Scenario, Topology};
use hw_crypto::registry::seal;
use hw_participant::{LaneKind, LaneRequest};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::genesis::SealedForm;
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S23";
pub const TITLE: &str = "a domain accepts only what its genesis names";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S23, in order.
pub const ASSERTIONS: &[&str] = &["S23-E1", "S23-E2", "S23-E3", "S23-E4"];

/// The quantum-day record asks for twice the minimum notice, so the notice is not what is
/// refused.
const NOTICE_MS_FACTOR: u64 = 2;
const MICROS_PER_MS: u64 = 1_000;

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        topology: Topology::Cnsa,
        run: Run::Single(run),
    }
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    // S22's setup: A and B on the cnsa domain, A with a lane, an `Iou` created.
    let w = s01::setup(env, t)?;

    // E1: C asks for a hash-based root, which this domain's genesis does not list.
    let c = env
        .participant(Who::C)
        .create_party_with("C", Some(AlgId::SlhDsaSha2_128s.name()))
        .map_err(|e| e.to_string())?;
    env.settle();
    let reg = registration_entry(env, &c).ok_or("C's registration is not in the batch feed")?;
    t.event(
        reg.entry.record_time,
        "PartyRegistration party=C root=hash-based",
    );
    t.outcome(reg.entry.record_time, &reg.outcome(), reg.height);
    t.assert_outcome(
        "S23-E1",
        &reg.outcome(),
        &Outcome::Rejected(Reject::Algorithm),
        "C's registration with a root the genesis does not list",
    );

    // E2: lane algorithms A asks for explicitly, neither of them in the genesis.
    let before = entries(env).len();
    for (kind, alg, what, label) in [
        (
            LaneKind::Chain,
            AlgId::P256,
            "A's delegation of a Chain lane the genesis does not list",
            "Delegation party=A kind=Chain alg=classical-curve",
        ),
        (
            LaneKind::Static,
            AlgId::MlDsa44,
            "A's delegation of a Static lane the genesis does not list",
            "Delegation party=A kind=Static alg=smaller-set",
        ),
    ] {
        env.participant(Who::A)
            .create_lanes(
                w.a,
                &LaneRequest {
                    count: 1,
                    alg: Some(alg),
                    kind: Some(kind),
                    ..LaneRequest::default()
                },
            )
            .map_err(|e| e.to_string())?;
        env.settle();
        let wanted = alg.to_u8();
        let del = find_delegation(env, w.a, wanted, kind)
            .ok_or("the delegation is not in the batch feed")?;
        t.event(del.entry.record_time, label);
        t.outcome(del.entry.record_time, &del.outcome(), del.height);
        t.assert_outcome(
            "S23-E2",
            &del.outcome(),
            &Outcome::Rejected(Reject::Algorithm),
            what,
        );
    }
    t.measured_count(
        "entries_added_by_the_lanes",
        (entries(env).len() - before) as u64,
    );

    // E3: a version-1 `Sealed`, made for a throwaway key pair because the point is the form.
    let before = entries(env).len();
    let v1 = seal().keygen(&[9; 96]);
    let sealed = seal()
        .seal(
            v1.classical_pk(),
            v1.kem_pk(),
            &to_bytes(&Envelope::PartyRegistration(
                hw_ledger::build::new_registration(
                    hw_crypto::registry::root_scheme(AlgId::MlDsa87).ok_or("no root scheme")?,
                    &hw_crypto::registry::root_scheme(AlgId::MlDsa87)
                        .and_then(|s| s.keygen(&[5; 32]))
                        .ok_or("root key generation failed")?,
                    "x",
                ),
            )),
            &[3; 32],
            &[4; 32],
            &[5; 12],
        )
        .ok_or("sealing failed")?;
    let refusal = env.submit_sealed_raw(SealedForm::Sealed, &to_bytes(&sealed));
    env.settle();
    let after = entries(env).len();
    match &refusal {
        Err(text) => t.measured_text("refusal", text),
        Ok(()) => t.measured_text("refusal", "none"),
    }
    t.assert_that(
        "S23-E3",
        refusal.as_ref().err().map(String::as_str) == Some(Reject::Algorithm.as_str())
            && after == before,
        "the ordering service refuses a version-1 sealed submission before ordering and no entry appears",
    );

    // E4: a quantum day naming an algorithm this domain does not accept.
    let now = env.now_micros();
    let notice = env
        .config()
        .quantum_day
        .min_notice_ms
        .saturating_mul(NOTICE_MS_FACTOR)
        .saturating_mul(MICROS_PER_MS);
    let signers: Vec<u32> = (0..env.config().governance.threshold).collect();
    let outcome =
        env.schedule_quantum_day_for(now.saturating_add(notice), &signers, &[AlgId::P256.to_u8()]);
    t.assert_outcome(
        "S23-E4",
        &outcome,
        &Outcome::Rejected(Reject::BadArgs),
        "a quantum-day record naming an algorithm the domain does not accept",
    );
    Ok(())
}

/// The latest delegation entry of `party` of this kind and algorithm.
fn find_delegation(
    env: &mut dyn DemoEnv,
    party: hw_types::ids::PartyId,
    alg: u8,
    kind: LaneKind,
) -> Option<super::env::Located> {
    entries(env).into_iter().rev().find(|l| {
        matches!(&l.entry.envelope, Envelope::Delegation(d) if d.party == party
            && match (&d.kind, kind) {
                (hw_types::records::DelegationKind::Chain { alg: a, .. }, LaneKind::Chain)
                | (hw_types::records::DelegationKind::Static { alg: a, .. }, LaneKind::Static) => *a == alg,
                _ => false,
            })
    })
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
