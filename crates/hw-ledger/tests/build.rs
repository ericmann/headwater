// SPDX-License-Identifier: Apache-2.0

use hw_crypto::lane_key::commit;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_ledger::build::*;
use hw_ledger::hashes::{
    command_hash, delegation_id, party_id, party_reg_hash, revocation_hash, tx_hash,
};
use hw_types::alg::AlgId;
use hw_types::ids::{ContractId, DomainId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Scope};

const DOMAIN: DomainId = DomainId([7; 32]);
const SID: SubmissionId = SubmissionId([8; 16]);

fn root() -> (
    &'static dyn hw_crypto::traits::RootScheme,
    hw_crypto::traits::KeyPair,
) {
    let s = root_scheme(AlgId::MlDsa65).unwrap();
    let kp = s.keygen(&[1u8; 32]).unwrap();
    (s, kp)
}

fn cmd() -> Command {
    Command::Create {
        template: "Iou".into(),
        args: vec![1, 2],
    }
}

fn scope() -> Scope {
    Scope {
        templates: vec![],
        max_amount: None,
    }
}

#[test]
fn registration_self_signature_verifies() {
    let (s, kp) = root();
    let reg = new_registration(s, &kp, "alice");
    assert!(s.verify(&kp.pk, &party_reg_hash(&reg), &reg.self_sig));
    assert_eq!(reg.label, "alice");
    assert_eq!(party_of(s, &kp), party_id(reg.root_alg, &reg.root_pk));
}

#[test]
fn delegation_root_signature_verifies_over_delegation_id() {
    let (s, kp) = root();
    let d = new_delegation(
        s,
        &kp,
        DelegationParams {
            party: party_of(s, &kp),
            domain: DOMAIN,
            kind: DelegationKind::Chain {
                alg: 2,
                c1: first_commitment(AlgId::P256, &[3; 32]),
            },
            scope: scope(),
            not_before: 1,
            not_after: 100,
            max_uses: 5,
            supersedes: None,
            nonce: [9; 16],
        },
    );
    assert!(s.verify(&kp.pk, &delegation_id(&d).0, &d.root_sig));
    assert_eq!(id_of(&d), delegation_id(&d));
}

#[test]
fn revocation_signature_verifies() {
    let (s, kp) = root();
    let p = party_of(s, &kp);
    let did = hw_types::ids::DelegationId([5; 32]);
    let r = new_revocation(s, &kp, p, did);
    assert!(s.verify(&kp.pk, &revocation_hash(&r), &r.root_sig));
    assert_eq!((r.party, r.delegation_id), (p, did));
}

#[test]
fn chain_authorization_reveals_key_matching_previous_commitment() {
    for alg in [AlgId::P256, AlgId::Ed25519] {
        let seed = [4u8; 32];
        let c1 = first_commitment(alg, &seed);
        let mut signer = ChainSigner::new(
            alg,
            seed,
            hw_types::ids::PartyId([1; 32]),
            hw_types::ids::DelegationId([2; 32]),
        );
        let c = cmd();
        let a = signer.authorize(&DOMAIN, &SID, 50, &c);
        assert_eq!(commit(alg, &a.pk), c1);
        assert_eq!(a.index, 1);
        let digest = tx_hash(&a, &DOMAIN, &SID, 50, &command_hash(&c));
        assert!(lane_scheme(alg).unwrap().verify(&a.pk, &digest, &a.sig));
    }
}

#[test]
fn chain_signer_advances_index_and_links_commitments() {
    let alg = AlgId::P256;
    let mut signer = ChainSigner::new(
        alg,
        [6; 32],
        hw_types::ids::PartyId([1; 32]),
        hw_types::ids::DelegationId([2; 32]),
    );
    let c = cmd();
    let a1 = signer.authorize(&DOMAIN, &SID, 50, &c);
    assert_eq!(signer.next_index, 2);
    let a2 = signer.authorize(&DOMAIN, &SID, 50, &c);
    assert_eq!(signer.next_index, 3);
    assert_eq!(a2.index, 2);
    assert_eq!(commit(alg, &a2.pk), a1.c_next);
    let a3 = signer.authorize_at(3, [0; 32], &DOMAIN, &SID, 50, &c);
    assert_eq!(commit(alg, &a3.pk), a2.c_next);
    assert_eq!(signer.next_index, 3);
}

#[test]
fn authorization_signature_covers_c_next() {
    let alg = AlgId::Ed25519;
    let mut signer = ChainSigner::new(
        alg,
        [6; 32],
        hw_types::ids::PartyId([1; 32]),
        hw_types::ids::DelegationId([2; 32]),
    );
    let c = cmd();
    let mut a = signer.authorize(&DOMAIN, &SID, 50, &c);
    let scheme = lane_scheme(alg).unwrap();
    let ok = tx_hash(&a, &DOMAIN, &SID, 50, &command_hash(&c));
    assert!(scheme.verify(&a.pk, &ok, &a.sig));
    a.c_next[0] ^= 1;
    let bad = tx_hash(&a, &DOMAIN, &SID, 50, &command_hash(&c));
    assert!(!scheme.verify(&a.pk, &bad, &a.sig));
}

#[test]
fn static_authorization_has_empty_pk_and_zero_c_next() {
    let s = lane_scheme(AlgId::MlDsa44).unwrap();
    let kp = s.keypair_from_bytes(&[2; 32]).unwrap();
    let signer = StaticSigner {
        alg: AlgId::MlDsa44,
        keys: kp.clone(),
        party: hw_types::ids::PartyId([1; 32]),
        delegation_id: hw_types::ids::DelegationId([2; 32]),
    };
    let c = Command::Exercise {
        contract_id: ContractId([1; 32]),
        choice: "Redeem".into(),
        args: vec![],
    };
    let a = signer.authorize(&DOMAIN, &SID, 50, &c);
    assert!(a.pk.is_empty());
    assert_eq!(a.c_next, [0u8; 32]);
    assert_eq!(a.index, 0);
    let digest = tx_hash(&a, &DOMAIN, &SID, 50, &command_hash(&c));
    assert!(s.verify(&kp.pk, &digest, &a.sig));
    let sub = new_submission(DOMAIN, SID, 50, c, vec![a]);
    assert_eq!(sub.authorizations.len(), 1);
}

#[test]
fn seal_for_picks_the_form_of_the_genesis_version() {
    use hw_crypto::registry::{seal, seal2};
    use hw_types::genesis::{DomainParams, SealedForm};
    let mut counter = 0u8;
    let mut entropy = move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            counter = counter.wrapping_add(1);
            *b = counter;
        }
    };
    let params = |version: u8, row: AlgId, classical: Vec<u8>, kem: Vec<u8>| DomainParams {
        version,
        domain_label: "d".into(),
        ordering_alg: AlgId::OrderingMlDsa65,
        ordering_pk: vec![],
        governance_alg: AlgId::GovernanceMlDsa65,
        governance: vec![],
        threshold: 1,
        seal_alg: row,
        seal_classical_pk: classical,
        seal_kem_pk: kem,
        root_algs: vec![AlgId::MlDsa65],
        chain_algs: vec![],
        static_algs: vec![AlgId::MlDsa44],
        created_at: 0,
    };
    // Version 1: a `Sealed` the version-1 seal opens.
    let v1 = seal().keygen(&[7; 96]);
    let p1 = params(
        1,
        AlgId::HybridSeal,
        v1.classical_pk().to_vec(),
        v1.kem_pk().to_vec(),
    );
    let (form, bytes) = seal_for(&p1, b"plain", &mut entropy).unwrap();
    assert_eq!(form, SealedForm::Sealed);
    let sealed: hw_types::genesis::Sealed = hw_types::canon::from_bytes(&bytes, u32::MAX).unwrap();
    assert_eq!(seal().open(&v1, &sealed).unwrap(), b"plain");
    // Version 2: a `Sealed2` of the genesis row, for either row.
    for row in [AlgId::HybridSeal, AlgId::HybridSealP384] {
        let s2 = seal2(row).unwrap();
        let keys = s2.keygen(&vec![7; s2.seed_len()]).unwrap();
        let p2 = params(2, row, keys.classical_pk.clone(), keys.kem_pk.clone());
        let (form, bytes) = seal_for(&p2, b"plain", &mut entropy).unwrap();
        assert_eq!(form, SealedForm::Sealed2, "{row}");
        let sealed: hw_types::genesis::Sealed2 =
            hw_types::canon::from_bytes(&bytes, u32::MAX).unwrap();
        assert_eq!(sealed.alg, row.to_u8());
        assert_eq!(s2.open(&keys, &sealed).unwrap(), b"plain");
    }
    // A key that is no key refuses to seal rather than panic.
    let bad = params(2, AlgId::HybridSealP384, vec![1; 3], vec![2; 3]);
    assert!(seal_for(&bad, b"plain", &mut entropy).is_none());
}
