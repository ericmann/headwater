// SPDX-License-Identifier: Apache-2.0

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::root_scheme;
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_registration,
    new_submission, party_of,
};
use hw_ledger::evidence::{try_evidence, verify_evidence};
use hw_ledger::hashes::{batch_hash, leaf_hash};
use hw_ledger::merkle::merkle_root;
use hw_ledger::state::genesis_state;
use hw_ledger::{
    Applier, Canonical, Divergence, State, build_batch, build_batch_with, state_digest,
    verify_and_replay, verify_and_replay_with,
};
use hw_types::alg::AlgId;
use hw_types::batch::{Batch, BatchHeader};
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Revocation, Scope};
use hw_types::reject::{Outcome, Reject};

fn attestor() -> MlDsa65Attestor {
    MlDsa65Attestor::from_seed(&[9; 32])
}

fn fresh() -> State {
    let g = Genesis {
        domain_label: "test".into(),
        ordering_alg: 5,
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    };
    genesis_state(&g, &Config::default())
}

/// Registration, delegation, one accepted submission and one rejected revocation.
fn first_entries(st: &State) -> Vec<(u64, Envelope)> {
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let keys: KeyPair = scheme.keygen(&vec![1; scheme.seed_len()]).unwrap();
    let reg = new_registration(scheme, &keys, "p");
    let party = party_of(scheme, &keys);
    let alg = AlgId::Ed25519;
    let d = new_delegation(
        scheme,
        &keys,
        DelegationParams {
            party,
            domain: st.domain,
            kind: DelegationKind::Chain {
                alg: alg.to_u8(),
                c1: first_commitment(alg, &[3; 32]),
            },
            scope: Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: 10_000,
            max_uses: 10,
            supersedes: None,
            nonce: [1; 16],
        },
    );
    let mut signer = ChainSigner::new(alg, [3; 32], party, id_of(&d));
    let mut args = Vec::new();
    args.extend_from_slice(&party.0);
    args.extend_from_slice(&party.0);
    args.extend_from_slice(&5u64.to_be_bytes());
    let cmd = Command::Create {
        template: "Iou".into(),
        args,
    };
    let sid = SubmissionId([1; 16]);
    let a = signer.authorize(&st.domain, &sid, 9_000, &cmd);
    let sub = new_submission(st.domain, sid, 9_000, cmd, vec![a]);
    let bad = Revocation {
        party: PartyId([0; 32]),
        delegation_id: DelegationId([0; 32]),
        root_sig: vec![],
    };
    vec![
        (100, Envelope::PartyRegistration(reg)),
        (101, Envelope::Delegation(d)),
        (102, Envelope::Submission(sub)),
        (103, Envelope::Revocation(bad)),
    ]
}

fn second_entries() -> Vec<(u64, Envelope)> {
    let bad = Revocation {
        party: PartyId([1; 32]),
        delegation_id: DelegationId([1; 32]),
        root_sig: vec![],
    };
    vec![(200, Envelope::Revocation(bad))]
}

fn built() -> (Batch, State) {
    let mut st = fresh();
    let e = first_entries(&st);
    let b = build_batch(&mut st, None, e, &attestor());
    (b, st)
}

/// Recompute root and attestation after a tamper, so only the targeted check fails.
fn reseal(mut b: Batch) -> Batch {
    let leaves: Vec<[u8; 32]> = b.entries.iter().map(leaf_hash).collect();
    b.header.entry_root = merkle_root(&leaves).unwrap_or([0; 32]);
    resign(b)
}

fn resign(mut b: Batch) -> Batch {
    b.attestation = attestor().attest(&batch_hash(&b.header));
    b
}

fn replay(b: &Batch, prev: Option<&BatchHeader>) -> Result<(), Divergence> {
    let mut st = fresh();
    verify_and_replay(&mut st, prev, b, &attestor().public_key())
}

#[test]
fn first_batch_has_height_one_and_zero_prev_hash() {
    let (b, st) = built();
    assert_eq!(b.header.height, 1);
    assert_eq!(b.header.prev_hash, [0; 32]);
    assert_eq!(b.header.count, 4);
    assert_eq!((b.header.first_time, b.header.last_time), (100, 103));
    assert_eq!(b.header.domain, st.domain);
    assert_eq!(b.header.state_digest, state_digest(&st));
}

#[test]
fn batches_chain_by_prev_hash() {
    let (b1, mut st) = built();
    let b2 = build_batch(&mut st, Some(&b1.header), second_entries(), &attestor());
    assert_eq!(b2.header.height, 2);
    assert_eq!(b2.header.prev_hash, batch_hash(&b1.header));
}

#[test]
fn rejected_envelopes_stay_in_the_batch_with_their_code() {
    let (b, _) = built();
    assert_eq!(b.entries.len(), 4);
    assert_eq!(b.entries[2].outcome, 0);
    assert_eq!(b.entries[3].outcome, Reject::UnknownParty.index());
}

#[test]
fn replica_replays_to_same_digest_and_lane_state() {
    let (b, st) = built();
    let mut replica = fresh();
    assert_eq!(
        verify_and_replay(&mut replica, None, &b, &attestor().public_key()),
        Ok(())
    );
    assert_eq!(state_digest(&replica), state_digest(&st));
    assert_eq!(replica, st);
    // And a second batch on top.
    let mut st2 = st;
    let b2 = build_batch(&mut st2, Some(&b.header), second_entries(), &attestor());
    assert_eq!(
        verify_and_replay(&mut replica, Some(&b.header), &b2, &attestor().public_key()),
        Ok(())
    );
    assert_eq!(replica, st2);
}

#[test]
fn divergence_bad_attestation() {
    let (mut b, _) = built();
    b.attestation[0] ^= 1;
    assert_eq!(replay(&b, None), Err(Divergence::BadAttestation));
}

#[test]
fn divergence_bad_link() {
    let (mut b, _) = built();
    b.header.height = 2;
    assert_eq!(replay(&resign(b.clone()), None), Err(Divergence::BadLink));
    let (mut b, _) = built();
    b.header.prev_hash = [1; 32];
    assert_eq!(replay(&resign(b), None), Err(Divergence::BadLink));
}

#[test]
fn divergence_wrong_domain() {
    let (mut b, _) = built();
    b.header.domain.0[0] ^= 1;
    assert_eq!(replay(&resign(b), None), Err(Divergence::WrongDomain));
}

#[test]
fn divergence_bad_entry_root() {
    let (mut b, _) = built();
    b.header.entry_root[0] ^= 1;
    assert_eq!(replay(&resign(b), None), Err(Divergence::BadEntryRoot));
}

#[test]
fn divergence_bad_count() {
    let (mut b, _) = built();
    b.header.count = 3;
    assert_eq!(replay(&resign(b), None), Err(Divergence::BadCount));
    let (mut b, _) = built();
    b.entries.clear();
    b.header.count = 0;
    assert_eq!(replay(&resign(b), None), Err(Divergence::BadCount));
}

#[test]
fn divergence_record_time_not_increasing() {
    let (mut b, _) = built();
    b.entries[1].record_time = 100;
    assert_eq!(replay(&reseal(b), None), Err(Divergence::BadRecordTime));
}

#[test]
fn divergence_record_time_not_above_previous_batch() {
    let (b1, mut st) = built();
    let mut b2 = build_batch(&mut st, Some(&b1.header), second_entries(), &attestor());
    b2.entries[0].record_time = 103;
    b2.header.first_time = 103;
    b2.header.last_time = 103;
    let b2 = reseal(b2);
    let mut replica = fresh();
    verify_and_replay(&mut replica, None, &b1, &attestor().public_key()).unwrap();
    assert_eq!(
        verify_and_replay(
            &mut replica,
            Some(&b1.header),
            &b2,
            &attestor().public_key()
        ),
        Err(Divergence::BadRecordTime)
    );
}

#[test]
fn divergence_header_times_must_match_entries() {
    let (mut b, _) = built();
    b.header.last_time = 999;
    assert_eq!(replay(&resign(b), None), Err(Divergence::BadRecordTime));
}

#[test]
fn divergence_outcome_mismatch() {
    let (mut b, _) = built();
    b.entries[3].outcome = 0;
    assert_eq!(
        replay(&reseal(b), None),
        Err(Divergence::OutcomeMismatch { index: 3 })
    );
}

#[test]
fn divergence_state_digest_mismatch() {
    let (mut b, _) = built();
    b.header.state_digest[0] ^= 1;
    assert_eq!(
        replay(&resign(b), None),
        Err(Divergence::StateDigestMismatch)
    );
}

#[test]
fn pre_replay_failures_leave_state_untouched() {
    let (b, _) = built();
    let pk = attestor().public_key();
    let tampered: Vec<Batch> = {
        let mut a = b.clone();
        a.attestation[0] ^= 1;
        let mut l = b.clone();
        l.header.height = 5;
        let mut c = b.clone();
        c.header.count = 1;
        let mut r = b.clone();
        r.header.entry_root[0] ^= 1;
        let mut t = b.clone();
        t.entries[1].record_time = 100;
        vec![a, resign(l), resign(c), resign(r), reseal(t)]
    };
    for bad in tampered {
        let mut st = fresh();
        let before = st.clone();
        assert!(verify_and_replay(&mut st, None, &bad, &pk).is_err());
        assert_eq!(st, before);
    }
}

#[test]
#[should_panic]
fn build_batch_panics_on_empty_entries() {
    let mut st = fresh();
    let _ = build_batch(&mut st, None, vec![], &attestor());
}

#[test]
fn evidence_from_a_built_batch_verifies() {
    let (b, _) = built();
    for i in 0..4 {
        let e = try_evidence(&b, i).unwrap();
        assert_eq!(
            verify_evidence(&e, hw_types::alg::V1_ORDERING, &attestor().public_key()),
            Ok(())
        );
    }
}

#[test]
fn divergence_display_is_distinct() {
    let all = [
        Divergence::BadAttestation,
        Divergence::WrongDomain,
        Divergence::BadLink,
        Divergence::BadCount,
        Divergence::BadEntryRoot,
        Divergence::BadRecordTime,
        Divergence::OutcomeMismatch { index: 2 },
        Divergence::StateDigestMismatch,
    ];
    let set: std::collections::BTreeSet<String> = all.iter().map(|d| d.to_string()).collect();
    assert_eq!(set.len(), all.len());
}

/// A ledger that accepts everything and keeps no state: its digest is a constant.
struct AcceptAll;

impl Applier for AcceptAll {
    fn apply(&self, _state: &mut State, _record_time: u64, _envelope: &Envelope) -> Outcome {
        Outcome::Accepted
    }

    fn state_digest(&self, _state: &State) -> [u8; 32] {
        [9; 32]
    }
}

#[test]
fn canonical_applier_builds_the_same_batch_as_build_batch() {
    let mut a = fresh();
    let mut b = fresh();
    let (ea, eb) = (first_entries(&a), first_entries(&b));
    let plain = build_batch(&mut a, None, ea, &attestor());
    let with = build_batch_with(&Canonical, &mut b, None, eb, &attestor());
    assert_eq!(plain, with);
    assert_eq!(state_digest(&a), state_digest(&b));
    // And replays the same way through either entry point.
    let pk = attestor().public_key();
    let mut r1 = fresh();
    let mut r2 = fresh();
    assert_eq!(verify_and_replay(&mut r1, None, &plain, &pk), Ok(()));
    assert_eq!(
        verify_and_replay_with(&Canonical, &mut r2, None, &with, &pk),
        Ok(())
    );
    assert_eq!(state_digest(&r1), state_digest(&r2));
}

#[test]
fn a_custom_applier_decides_the_recorded_outcomes() {
    let mut st = fresh();
    let entries = first_entries(&st);
    let n = entries.len();
    let batch = build_batch_with(&AcceptAll, &mut st, None, entries, &attestor());
    // The revocation the canonical ledger rejects is recorded as accepted.
    assert_eq!(batch.entries.len(), n);
    assert!(batch.entries.iter().all(|e| e.outcome == 0));
    assert_eq!(batch.header.state_digest, [9; 32]);
    // The canonical build of the same entries records at least one rejection.
    let mut canonical = fresh();
    let entries = first_entries(&canonical);
    let real = build_batch(&mut canonical, None, entries, &attestor());
    assert!(real.entries.iter().any(|e| e.outcome != 0));
}

#[test]
fn replay_with_a_different_applier_diverges() {
    let mut st = fresh();
    let entries = first_entries(&st);
    let batch = build_batch_with(&AcceptAll, &mut st, None, entries, &attestor());
    let pk = attestor().public_key();

    // The applier that built it agrees with it.
    let mut same = fresh();
    assert_eq!(
        verify_and_replay_with(&AcceptAll, &mut same, None, &batch, &pk),
        Ok(())
    );
    // The canonical ledger finds the first entry it would not have accepted.
    let mut canonical = fresh();
    let err = verify_and_replay(&mut canonical, None, &batch, &pk).unwrap_err();
    assert!(matches!(err, Divergence::OutcomeMismatch { .. }), "{err:?}");
}
