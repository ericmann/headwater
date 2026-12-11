// SPDX-License-Identifier: Apache-2.0

//! S22: the first scenario again, on the larger set (`docs/scenarios.md`).

use super::env::{DemoEnv, Who, find_entry, submission_entry};
use super::s01;
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology};
use hw_contracts::iou::IouArgs;
use hw_crypto::registry::{lane_scheme, verify_attestation};
use hw_ledger::build::{ChainSigner, new_submission};
use hw_ledger::evidence::verify_evidence;
use hw_ledger::hashes::{batch_hash, command_hash, genesis_id, tx_hash};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::ids::SubmissionId;
use hw_types::records::{Authorization, Command, Envelope};
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S22";
pub const TITLE: &str = "the first scenario again, on the larger set";
/// S22 signs a second command with the first single-use key, which only the escrow
/// (SPEC 6.5) releases.
pub const SETTINGS: &str = include_str!("../../../../deploy/scenarios/S22.env");
/// One assertion per `Expect:` line of scenarios.md S22, in order.
pub const ASSERTIONS: &[&str] = &["S22-E1", "S22-E2", "S22-E3", "S22-E4", "S22-E5", "S22-E6"];

/// scenarios.md S22: the revealed key, signature and next commitment total 177 bytes
/// (49 + 96 + 32).
const REVEAL_BYTES: usize = 177;
/// scenarios.md S22: the batch attestation is 4,627 bytes.
const ATTESTATION_BYTES: usize = 4627;
/// The id of the second, newly built command.
const NEW_COMMAND_ID: [u8; 16] = [0x2A; 16];
/// Amount of the second command; any value would do.
const NEW_AMOUNT: u64 = 7;
const MICROS_PER_MS: u64 = 1_000;
/// A seed for the version-1 lane the S1 comparison is built on; the comparison reads only
/// sizes.
const COMPARISON_SEED: [u8; 32] = [7; 32];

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
    let w = s01::setup_checked(env, t, Some("S22-E1"))?;
    let params = env
        .domain_genesis()
        .params()
        .map_err(|e| format!("the domain's genesis is not usable: {e}"))?;
    let domain = genesis_id(&env.domain_genesis());
    let Envelope::Submission(create) = &w.create.entry.envelope else {
        return Err("the create entry is not a submission".into());
    };

    // E2: the revealed bytes, beside S1's. S1's values are measured here by building the
    // same create on a version-1 lane, never read from S1.
    let revealed = w.auth.pk.len() + w.auth.sig.len() + w.auth.c_next.len();
    let mut signer = ChainSigner::new(AlgId::P256, COMPARISON_SEED, w.a, w.lane);
    let s1_auth = signer.authorize(
        &domain,
        &w.create_sid,
        create.max_sequencing_time,
        &create.command,
    );
    let s1_revealed = s1_auth.pk.len() + s1_auth.sig.len() + s1_auth.c_next.len();
    let s1_envelope = Envelope::Submission(new_submission(
        domain,
        w.create_sid,
        create.max_sequencing_time,
        create.command.clone(),
        vec![s1_auth.clone()],
    ));
    t.measured_text(
        "revealed_bytes",
        &format!(
            "{revealed} ({} + {} + {})",
            w.auth.pk.len(),
            w.auth.sig.len(),
            w.auth.c_next.len()
        ),
    );
    t.measured_count("revealed_bytes_s1", s1_revealed as u64);
    t.measured_count(
        "canonical_authorization_bytes",
        to_bytes(&w.auth).len() as u64,
    );
    t.measured_count(
        "canonical_authorization_bytes_s1",
        to_bytes(&s1_auth).len() as u64,
    );
    t.measured_count(
        "canonical_envelope_bytes",
        to_bytes(&w.create.entry.envelope).len() as u64,
    );
    t.measured_count(
        "canonical_envelope_bytes_s1",
        to_bytes(&s1_envelope).len() as u64,
    );
    t.assert_that(
        "S22-E2",
        revealed == REVEAL_BYTES,
        "the revealed key, signature and next commitment total 177 bytes",
    );

    // E3: the batch attestation, by the genesis ordering algorithm and key.
    let batch = env
        .batches(1)
        .into_iter()
        .find(|b| b.header.height == w.create.height)
        .ok_or("the create's batch is not in the feed")?;
    let verifies = verify_attestation(
        params.ordering_alg,
        &params.ordering_pk,
        &batch_hash(&batch.header),
        &batch.attestation,
    );
    t.measured_count("attestation_bytes", batch.attestation.len() as u64);
    let delegation = find_entry(
        env,
        |e| matches!(e, Envelope::Delegation(d) if d.party == w.a),
    )
    .ok_or("A's delegation is not in the batch feed")?;
    t.measured_count(
        "delegation_record_bytes",
        to_bytes(&delegation.entry.envelope).len() as u64,
    );
    t.assert_that(
        "S22-E3",
        batch.attestation.len() == ATTESTATION_BYTES && verifies,
        "the batch attestation is 4627 bytes and verifies under the genesis ordering key",
    );

    // E4: the three participants agree.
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
        "S22-E4",
        digests.windows(2).all(|p| p[0] == p[1]),
        "participants a, b and c report the same state digest",
    );

    // E5: the create again, byte for byte; then a new command under the spent key.
    env.wait_ms(1);
    env.submit_raw(&to_bytes(&w.create.entry.envelope))?;
    env.settle();
    let again =
        submission_entry(env, &w.create_sid).ok_or("the resubmission is not in the batch feed")?;
    t.event(
        again.entry.record_time,
        "Iou.Create resubmitted byte for byte",
    );
    t.outcome(again.entry.record_time, &again.outcome(), again.height);
    t.assert_outcome(
        "S22-E5",
        &again.outcome(),
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "the resubmitted create",
    );
    let sk = env
        .escrow_secret(&w.auth.pk)
        .ok_or("the escrow holds no key for the revealed public key")?;
    let command = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: w.a,
            owner: w.b,
            amount: NEW_AMOUNT,
        }
        .to_bytes(),
    };
    let sid = SubmissionId(NEW_COMMAND_ID);
    let max_seq = env.now_micros().saturating_add(
        env.config()
            .submit
            .max_sequencing_ms
            .saturating_mul(MICROS_PER_MS),
    );
    let mut auth = Authorization {
        party: w.a,
        delegation_id: w.lane,
        index: w.auth.index,
        pk: w.auth.pk.clone(),
        c_next: w.auth.c_next,
        sig: Vec::new(),
    };
    let lane_alg = AlgId::by_role(hw_types::alg::Role::ChainLane, &env.config().algs.lane)
        .ok_or("unknown lane algorithm")?;
    let scheme = lane_scheme(lane_alg).ok_or("no scheme for the lane algorithm")?;
    let digest = tx_hash(&auth, &domain, &sid, max_seq, &command_hash(&command));
    auth.sig = scheme
        .sign(&sk, &digest)
        .ok_or("signing with the spent key failed")?;
    let submission = new_submission(domain, sid, max_seq, command, vec![auth]);
    env.submit_raw(&to_bytes(&Envelope::Submission(submission)))?;
    env.settle();
    let reuse = submission_entry(env, &sid).ok_or("the new command is not in the batch feed")?;
    t.event(
        reuse.entry.record_time,
        "Iou.Create new command signed with the spent key",
    );
    t.outcome(reuse.entry.record_time, &reuse.outcome(), reuse.height);
    t.assert_outcome(
        "S22-E5",
        &reuse.outcome(),
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "the new command under the spent key",
    );

    // E6: the create's bundle verifies with the ordering key alone, and not with one
    // attestation byte flipped.
    let bundle = env
        .participant(Who::A)
        .evidence(w.create_sid)
        .map_err(|e| e.to_string())?
        .ok_or("no evidence for the create")?;
    let genuine = verify_evidence(&bundle, params.ordering_alg, &params.ordering_pk).is_ok();
    let mut flipped = bundle.clone();
    if let Some(last) = flipped.attestation.last_mut() {
        *last ^= 1;
    }
    let tampered = verify_evidence(&flipped, params.ordering_alg, &params.ordering_pk).is_ok();
    t.assert_that(
        "S22-E6",
        genuine && !tampered,
        "the bundle verifies, and does not with one attestation byte flipped",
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
