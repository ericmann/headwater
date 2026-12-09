// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::{
    attestor, governance_scheme, lane_scheme, root_scheme, seal, seal2, verify_attestation,
};
use hw_types::alg::{AlgId, Role};

#[test]
fn root_schemes_resolve_by_id_and_name() {
    for (id, name) in [(0u8, "slh-dsa-sha2-128s"), (1, "ml-dsa-65")] {
        let by_id = AlgId::from_u8(id).unwrap();
        let by_name = AlgId::from_name(name).unwrap();
        assert_eq!(by_id, by_name);
        assert_eq!(root_scheme(by_id).unwrap().alg(), by_id);
    }
}

#[test]
fn lane_schemes_resolve_by_id_and_name() {
    for (id, name) in [(2u8, "p256"), (3, "ed25519"), (4, "ml-dsa-44")] {
        let by_id = AlgId::from_u8(id).unwrap();
        assert_eq!(AlgId::from_name(name), Some(by_id));
        assert_eq!(lane_scheme(by_id).unwrap().alg(), by_id);
    }
}

#[test]
fn non_root_id_is_not_a_root_scheme() {
    for id in 2..=8u8 {
        assert!(root_scheme(AlgId::from_u8(id).unwrap()).is_none());
    }
    assert!(lane_scheme(AlgId::MlDsa65).is_none());
}

#[test]
fn falcon_is_not_registered() {
    let f = AlgId::from_name("fn-dsa-512").unwrap();
    assert!(root_scheme(f).is_none());
    assert!(lane_scheme(f).is_none());
}

#[test]
fn every_row_resolves_in_its_role_only() {
    for a in AlgId::ALL {
        let root = root_scheme(a).is_some();
        let lane = lane_scheme(a).is_some();
        let gov = governance_scheme(a).is_some();
        let ord = attestor(a, &[1u8; 32]).is_some();
        let sl = seal2(a).is_some();
        let role = a.role();
        assert_eq!(root, role == Role::Root, "{a} root");
        assert_eq!(
            lane,
            matches!(role, Role::ChainLane | Role::StaticLane),
            "{a} lane"
        );
        assert_eq!(gov, role == Role::Governance, "{a} governance");
        assert_eq!(ord, role == Role::Ordering, "{a} ordering");
        assert_eq!(sl, role == Role::Seal, "{a} seal2");
        if let Some(s) = root_scheme(a) {
            assert_eq!(s.alg(), a);
        }
        if let Some(s) = lane_scheme(a) {
            assert_eq!(s.alg(), a);
        }
    }
    // The 0.3 seal is unchanged.
    let _ = seal();
}

#[test]
fn attestor_and_verifier_agree_for_both_ordering_rows() {
    for a in [AlgId::OrderingMlDsa65, AlgId::OrderingMlDsa87] {
        let at = attestor(a, &[7u8; 32]).unwrap();
        let sig = at.attest(b"batch");
        assert_eq!(sig.len(), a.sig_len().unwrap(), "{a}");
        assert_eq!(at.public_key().len(), a.pk_len().unwrap(), "{a}");
        assert!(verify_attestation(a, &at.public_key(), b"batch", &sig));
        assert!(!verify_attestation(a, &at.public_key(), b"other", &sig));
    }
    let at = attestor(AlgId::OrderingMlDsa65, &[7u8; 32]).unwrap();
    let sig = at.attest(b"batch");
    // A signature of one row does not verify under the other, nor under a non-ordering row.
    assert!(!verify_attestation(
        AlgId::OrderingMlDsa87,
        &at.public_key(),
        b"batch",
        &sig
    ));
    assert!(!verify_attestation(
        AlgId::MlDsa65,
        &at.public_key(),
        b"batch",
        &sig
    ));
}

#[test]
fn governance_rows_resolve_to_their_parameter_set() {
    for a in [AlgId::GovernanceMlDsa65, AlgId::GovernanceMlDsa87] {
        let s = governance_scheme(a).unwrap();
        assert_eq!(s.pk_len(), a.pk_len().unwrap(), "{a}");
        assert_eq!(s.sig_len(), a.sig_len().unwrap(), "{a}");
        let kp = s.keygen(&vec![3u8; s.seed_len()]).unwrap();
        let sig = s.sign(&kp.sk, b"gov").unwrap();
        assert!(s.verify(&kp.pk, b"gov", &sig));
    }
    assert_eq!(
        governance_scheme(AlgId::GovernanceMlDsa65)
            .unwrap()
            .sig_len(),
        3309
    );
    assert_eq!(
        governance_scheme(AlgId::GovernanceMlDsa87)
            .unwrap()
            .sig_len(),
        4627
    );
}

#[test]
fn seal2_resolves_both_sealing_rows() {
    for a in [AlgId::HybridSeal, AlgId::HybridSealP384] {
        let s = seal2(a).unwrap();
        assert_eq!(s.alg(), a);
        let keys = s.keygen(&vec![5u8; s.seed_len()]).unwrap();
        assert_eq!(keys.classical_pk.len(), a.classical_pk_len().unwrap());
        assert_eq!(keys.kem_pk.len(), a.kem_pk_len().unwrap());
    }
}
