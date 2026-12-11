// SPDX-License-Identifier: Apache-2.0

use hw_adversary::forge::{self, Victim, authorization_digest, cross_domain_reuse};
use hw_adversary::{EscrowReader, Observed, Recovered, Source, resolve_tau};
use hw_contracts::iou::IouArgs;
use hw_crypto::lane_key::derive_lane_key;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_registration,
    new_submission, party_of,
};
use hw_ledger::evidence::{EvidenceError, evidence, verify_evidence};
use hw_ledger::hashes::delegation_hash;
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply, build_batch};
use hw_types::alg::AlgId;
use hw_types::batch::Batch;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::hexfmt;
use hw_types::ids::{DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Scope};
use hw_types::reject::{Outcome, Reject};
use std::sync::{Arc, Mutex};

const ALG: AlgId = AlgId::P256;
const SEED: [u8; 32] = [9; 32];

struct World {
    state: State,
    party: PartyId,
    lane: DelegationId,
    victim: Victim,
    recovered: Recovered,
    /// The accepted submission that revealed `recovered.pk`.
    revealed: Envelope,
}

fn genesis() -> Genesis {
    Genesis {
        domain_label: "adversary".into(),
        ordering_alg: 5,
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    }
}

fn iou(party: PartyId, amount: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: party,
            owner: party,
            amount,
        }
        .to_bytes(),
    }
}

/// A party with one chain lane whose first key has been revealed by an accepted create.
fn world() -> World {
    let mut state = genesis_state(&genesis(), &Config::default());
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let keys: KeyPair = scheme.keygen(&vec![3; scheme.seed_len()]).unwrap();
    let reg = new_registration(scheme, &keys, "A");
    assert_eq!(
        apply(&mut state, 1, &Envelope::PartyRegistration(reg)),
        Outcome::Accepted
    );
    let party = party_of(scheme, &keys);
    let d = new_delegation(
        scheme,
        &keys,
        DelegationParams {
            party,
            domain: state.domain,
            kind: DelegationKind::Chain {
                alg: ALG.to_u8(),
                c1: first_commitment(ALG, &SEED),
            },
            scope: Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: 1_000_000,
            max_uses: 100,
            supersedes: None,
            nonce: [1; 16],
        },
    );
    let lane = id_of(&d);
    assert_eq!(
        apply(&mut state, 2, &Envelope::Delegation(d)),
        Outcome::Accepted
    );
    let mut signer = ChainSigner::new(ALG, SEED, party, lane);
    let sid = SubmissionId([1; 16]);
    let command = iou(party, 1);
    let auth = signer.authorize(&state.domain, &sid, 100, &command);
    let revealed =
        Envelope::Submission(new_submission(state.domain, sid, 100, command, vec![auth]));
    assert_eq!(apply(&mut state, 10, &revealed), Outcome::Accepted);
    let scheme = lane_scheme(ALG).unwrap();
    let key = derive_lane_key(scheme, &SEED, 1);
    let recovered = Recovered {
        pk: key.pk,
        sk: key.sk,
        lane,
        index: 1,
    };
    let victim = Victim {
        domain: state.domain,
        party,
        lane,
        alg: ALG,
    };
    World {
        state,
        party,
        lane,
        victim,
        recovered,
        revealed,
    }
}

fn escrow_line(r: &Recovered) -> String {
    format!(
        "{{\"pk_hex\":\"{}\",\"sk_hex\":\"{}\",\"lane\":\"{}\",\"index\":{}}}",
        hexfmt::encode(&r.pk),
        hexfmt::encode(&r.sk),
        r.lane.to_hex(),
        r.index
    )
}

fn batch_of(state: &mut State, entries: Vec<(u64, Envelope)>, att: &MlDsa65Attestor) -> Batch {
    build_batch(state, None, entries, att)
}

#[test]
fn key_not_observed_is_never_released() {
    let w = world();
    let lines = Arc::new(Mutex::new(vec![escrow_line(&w.recovered)]));
    let reader = EscrowReader::in_memory(lines);
    let observed = Observed::new();
    let mut slept = Vec::new();
    let got = reader.recover(&w.recovered.pk, &observed, 200, &mut |ms| slept.push(ms));
    assert_eq!(got, None);
    assert!(slept.is_empty(), "no waiting for a key that was never seen");
}

#[test]
fn recover_waits_tau_before_reading_escrow() {
    let w = world();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let reader = EscrowReader::in_memory(lines.clone());
    let mut observed = Observed::new();
    let att = MlDsa65Attestor::from_seed(&[5; 32]);
    let mut state = w.state.clone();
    let batch = batch_of(&mut state, vec![(10, w.revealed.clone())], &att);
    assert_eq!(observed.observe_batch(&batch), 1);
    // The line only appears while the adversary waits, so a read before tau finds nothing.
    let mut slept = Vec::new();
    let line = escrow_line(&w.recovered);
    let got = reader.recover(&w.recovered.pk, &observed, 200, &mut |ms| {
        slept.push(ms);
        lines.lock().unwrap().push(line.clone());
    });
    assert_eq!(slept, vec![200]);
    assert_eq!(got, Some(w.recovered.clone()));
    // tau comes from the configuration unless the request names one.
    let config = Config::default();
    assert_eq!(resolve_tau(&config, None), config.adversary.tau_ms);
    assert_eq!(resolve_tau(&config, Some(7)), 7);
}

#[test]
fn observes_keys_in_batches_and_unsealed_bodies_but_not_sealed_ones() {
    let w = world();
    let att = MlDsa65Attestor::from_seed(&[5; 32]);
    let mut state = w.state.clone();
    let batch = batch_of(&mut state, vec![(10, w.revealed.clone())], &att);
    let mut observed = Observed::new();
    assert_eq!(observed.observe_batch(&batch), 1);
    assert_eq!(
        observed.first_seen(&w.recovered.pk).unwrap().source,
        Source::Batch { height: 1 }
    );
    assert_eq!(observed.observe_batch(&batch), 0, "a key is new only once");

    let body = to_bytes(&w.revealed);
    let mut tapped = Observed::new();
    assert_eq!(tapped.observe_body(&body, true, Source::Tap, 5), 0);
    assert!(tapped.is_empty(), "a sealed body reveals nothing");
    assert_eq!(tapped.observe_body(&body, false, Source::Tap, 5), 1);
    assert!(tapped.contains(&w.recovered.pk));
    assert_eq!(tapped.count_unpublished(), 1);
    assert_eq!(observed.count_unpublished(), 0);
    assert_eq!(tapped.observe_body(&[1, 2, 3], false, Source::Queue, 6), 0);
}

#[test]
fn reused_key_submission_is_commitment_mismatch() {
    let mut w = world();
    let forged = forge::reuse_key(
        &w.recovered,
        &w.victim,
        SubmissionId([2; 16]),
        100,
        iou(w.party, 2),
    );
    assert_eq!(
        apply(&mut w.state, 20, &forged),
        Outcome::Rejected(Reject::CommitmentMismatch)
    );
}

#[test]
fn backdated_submission_is_commitment_mismatch() {
    let mut w = world();
    // A claimed index of 1 and a time before the key was revealed.
    let forged = forge::backdated(
        &w.recovered,
        &w.victim,
        1,
        5,
        SubmissionId([3; 16]),
        iou(w.party, 3),
    );
    assert_eq!(
        apply(&mut w.state, 20, &forged),
        Outcome::Rejected(Reject::CommitmentMismatch)
    );
    // Nothing the submitter claims about time is consulted before the commitment.
    let again = forge::backdated(
        &w.recovered,
        &w.victim,
        99,
        u64::MAX,
        SubmissionId([4; 16]),
        iou(w.party, 4),
    );
    assert_eq!(
        apply(&mut w.state, 21, &again),
        Outcome::Rejected(Reject::CommitmentMismatch)
    );
}

#[test]
fn forged_delegation_is_bad_root_signature() {
    let mut w = world();
    let forged = forge::forged_delegation(&w.victim, &w.recovered);
    assert_eq!(
        apply(&mut w.state, 20, &forged),
        Outcome::Rejected(Reject::BadRootSignature)
    );
}

#[test]
fn forged_evidence_fails_verification_and_genuine_one_passes() {
    let w = world();
    let att = MlDsa65Attestor::from_seed(&[5; 32]);
    let pk = att.public_key();
    let mut state = w.state.clone();
    let batch = batch_of(&mut state, vec![(10, w.revealed.clone())], &att);
    let genuine = evidence(&batch, 0);
    assert_eq!(
        verify_evidence(&genuine, hw_types::alg::V1_ORDERING, &pk),
        Ok(())
    );
    let forged = forge::forged_evidence(&w.recovered, &w.victim, &genuine, iou(w.party, 5));
    assert_ne!(forged.entry.envelope, genuine.entry.envelope);
    assert_eq!(
        verify_evidence(&forged, hw_types::alg::V1_ORDERING, &pk),
        Err(EvidenceError::EntryNotInBatch)
    );
}

#[test]
fn forgeries_are_validly_signed_by_the_recovered_key() {
    let w = world();
    let scheme = lane_scheme(ALG).unwrap();
    // The submission forgery carries a signature that verifies under the revealed key.
    let sid = SubmissionId([6; 16]);
    let command = iou(w.party, 6);
    let Envelope::Submission(s) =
        forge::reuse_key(&w.recovered, &w.victim, sid, 100, command.clone())
    else {
        panic!("not a submission");
    };
    let auth = &s.authorizations[0];
    assert_eq!(auth.pk, w.recovered.pk);
    assert_eq!(auth.delegation_id, w.lane);
    let mut unsigned = auth.clone();
    unsigned.sig = Vec::new();
    let digest = authorization_digest(&unsigned, &w.victim, &sid, 100, &command);
    assert!(scheme.verify(&auth.pk, &digest, &auth.sig));
    // So does the forged delegation's "root" signature: only the protocol stops it.
    let Envelope::Delegation(d) = forge::forged_delegation(&w.victim, &w.recovered) else {
        panic!("not a delegation");
    };
    assert!(scheme.verify(&w.recovered.pk, &delegation_hash(&d), &d.root_sig));
    assert_eq!(d.party, w.party);
}

#[test]
fn cross_domain_reuse_signs_with_the_recovered_key() {
    let scheme = lane_scheme(AlgId::P256).unwrap();
    let keys = scheme.keypair_from_bytes(&[7; 32]).unwrap();
    let recovered = Recovered {
        pk: keys.pk.clone(),
        sk: keys.sk.clone(),
        lane: DelegationId([1; 32]),
        index: 1,
    };
    // The lane attacked is another one, on another domain.
    let victim = Victim {
        domain: DomainId([2; 32]),
        party: PartyId([3; 32]),
        lane: DelegationId([4; 32]),
        alg: AlgId::P256,
    };
    let command = Command::Create {
        template: "Iou".into(),
        args: Vec::new(),
    };
    let sid = SubmissionId([5; 16]);
    let Envelope::Submission(s) = cross_domain_reuse(&recovered, &victim, sid, 99, command.clone())
    else {
        panic!("not a submission");
    };
    assert_eq!(s.domain, victim.domain);
    let auth = &s.authorizations[0];
    assert_eq!((auth.delegation_id, auth.index), (victim.lane, 1));
    assert_eq!(auth.pk, keys.pk);
    // A valid signature: only the lane's commitment refuses it.
    let digest = authorization_digest(auth, &victim, &sid, 99, &command);
    assert!(scheme.verify(&keys.pk, &digest, &auth.sig));
}

#[test]
fn reattested_evidence_fails_under_the_genuine_key() {
    let genuine_key = MlDsa65Attestor::from_seed(&[1; 32]);
    let genesis = Genesis {
        domain_label: "e".into(),
        ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
        ordering_pk: genuine_key.public_key(),
        seal_classical_pk: [2; 32],
        seal_kem_pk: vec![3],
        governance: vec![vec![4]],
        threshold: 1,
        created_at: 1,
    };
    let mut state = genesis_state(&genesis, &Config::default());
    let envelope = Envelope::Submission(new_submission(
        state.domain,
        SubmissionId([5; 16]),
        u64::MAX,
        Command::Create {
            template: "Iou".into(),
            args: Vec::new(),
        },
        Vec::new(),
    ));
    let batch = build_batch(&mut state, None, vec![(10, envelope)], &genuine_key);
    let bundle = evidence(&batch, 0);
    assert_eq!(
        verify_evidence(&bundle, hw_types::alg::V1_ORDERING, &genesis.ordering_pk),
        Ok(())
    );

    let forged = forge::reattest_with_fresh_key(&bundle, &[9; 32]);
    assert_eq!(forged.header, bundle.header, "it still names the domain");
    assert_ne!(forged.attestation, bundle.attestation);
    assert!(verify_evidence(&forged, hw_types::alg::V1_ORDERING, &genesis.ordering_pk).is_err());
    // Under the adversary's own key it would verify: only the link's key matters.
    let theirs = MlDsa65Attestor::from_seed(&[9; 32]).public_key();
    assert_eq!(
        verify_evidence(&forged, hw_types::alg::V1_ORDERING, &theirs),
        Ok(())
    );
}
