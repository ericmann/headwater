// SPDX-License-Identifier: Apache-2.0

//! PROTO 11 and D12: the ordering service opens the sealed form of its own genesis version
//! and refuses the other before ordering.

use hw_crypto::registry::{attestor, root_scheme, seal, seal2};
use hw_ledger::Canonical;
use hw_ledger::build::new_registration;
use hw_sequencer::{SealKeys, SealedForm, Sequencer, TestClock, make_domain_genesis};
use hw_types::alg::{AlgId, Profile};
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::genesis::Sealed2;
use hw_types::records::Envelope;
use hw_types::reject::Reject;
use std::sync::Arc;

fn reg(n: u8) -> Envelope {
    let scheme = root_scheme(AlgId::MlDsa87).unwrap();
    let keys = scheme.keygen(&vec![n; scheme.seed_len()]).unwrap();
    Envelope::PartyRegistration(new_registration(scheme, &keys, "p"))
}

struct Rig {
    seq: Sequencer,
    row: AlgId,
    keys: hw_crypto::traits::Seal2KeyPair,
}

/// A version-2 domain for `config`.
fn v2(config: Config) -> Rig {
    let (ordering, row) = hw_sequencer::key_rows(&config).unwrap();
    let att = attestor(ordering, &[5; 32]).unwrap();
    let s2 = seal2(row).unwrap();
    let keys = s2.keygen(&vec![7; s2.seed_len()]).unwrap();
    let genesis = make_domain_genesis(
        &config,
        &att.public_key(),
        &SealKeys::V2(keys.clone()),
        vec![],
        1,
    )
    .unwrap();
    assert_eq!(genesis.version(), 2);
    let seq = Sequencer::with_domain(
        genesis,
        config,
        att,
        SealKeys::V2(keys.clone()),
        Arc::new(TestClock::new(1_000)),
        Arc::new(Canonical),
    )
    .unwrap();
    Rig { seq, row, keys }
}

fn cnsa() -> Rig {
    v2(Config::with_profile(Profile::Cnsa))
}

/// The default profile on a version-2 genesis: `x25519+ml-kem-768`.
fn default_v2() -> Rig {
    let mut config = Config::default();
    config.genesis.version = 2;
    v2(config)
}

fn sealed2(r: &Rig, plain: &[u8]) -> Sealed2 {
    let s = seal2(r.row).unwrap();
    s.seal(
        &r.keys.classical_pk,
        &r.keys.kem_pk,
        plain,
        &vec![3; s.seed_len() - 64],
        &[4; 32],
        &[5; 12],
    )
    .expect("the keys seal")
}

#[test]
fn v2_domain_opens_sealed2_p384_mlkem1024() {
    let mut r = cnsa();
    assert_eq!(r.row, AlgId::HybridSealP384);
    let body = to_bytes(&sealed2(&r, &to_bytes(&reg(1))));
    r.seq.submit_form(&body, SealedForm::Sealed2).unwrap();
    assert_eq!(r.seq.queue_snapshot(), vec![reg(1)]);
}

#[test]
fn v2_default_profile_domain_opens_sealed2_x25519_mlkem768() {
    let mut r = default_v2();
    assert_eq!(r.row, AlgId::HybridSeal);
    let body = to_bytes(&sealed2(&r, &to_bytes(&reg(2))));
    r.seq.submit_form(&body, SealedForm::Sealed2).unwrap();
    assert_eq!(r.seq.queue_snapshot(), vec![reg(2)]);
}

#[test]
fn v2_domain_refuses_a_v1_sealed_before_ordering() {
    let mut r = cnsa();
    // A `Sealed` made for some version-1 keys: the form is wrong whatever it holds.
    let v1 = seal().keygen(&[9; 96]);
    let sealed = seal()
        .seal(
            v1.classical_pk(),
            v1.kem_pk(),
            &to_bytes(&reg(1)),
            &[3; 32],
            &[4; 32],
            &[5; 12],
        )
        .unwrap();
    let err = r
        .seq
        .submit_form(&to_bytes(&sealed), SealedForm::Sealed)
        .unwrap_err();
    assert_eq!(err, Reject::Algorithm);
    assert!(r.seq.queue_snapshot().is_empty());
}

#[test]
fn v1_domain_refuses_a_sealed2_before_ordering() {
    let config = Config::default();
    let att = attestor(AlgId::OrderingMlDsa65, &[5; 32]).unwrap();
    let keys = seal().keygen(&[7; 96]);
    let genesis = hw_sequencer::make_genesis(&config, &att.public_key(), &keys, vec![], 1);
    let mut seq = Sequencer::new(genesis, config, att, keys, Arc::new(TestClock::new(1_000)));
    // Sealed2 bytes made for another domain's keys.
    let r = default_v2();
    let body = to_bytes(&sealed2(&r, &to_bytes(&reg(1))));
    assert_eq!(
        seq.submit_form(&body, SealedForm::Sealed2).unwrap_err(),
        Reject::Algorithm
    );
    assert!(seq.queue_snapshot().is_empty());
}

#[test]
fn sealed2_with_another_alg_is_refused_before_ordering() {
    let mut r = cnsa();
    let mut s = sealed2(&r, &to_bytes(&reg(1)));
    s.alg = AlgId::HybridSeal.to_u8();
    assert_eq!(
        r.seq
            .submit_form(&to_bytes(&s), SealedForm::Sealed2)
            .unwrap_err(),
        Reject::Algorithm
    );
    assert!(r.seq.queue_snapshot().is_empty());
}

#[test]
fn tampered_sealed2_is_e_malformed() {
    let mut r = cnsa();
    let good = sealed2(&r, &to_bytes(&reg(1)));
    let mut cases = Vec::new();
    let mut c = good.clone();
    c.ciphertext[0] ^= 1;
    cases.push(c);
    let mut c = good.clone();
    c.nonce[0] ^= 1;
    cases.push(c);
    let mut c = good.clone();
    c.classical_ephemeral[1] ^= 1;
    cases.push(c);
    let mut c = good.clone();
    c.kem_ct[0] ^= 1;
    cases.push(c);
    for c in cases {
        assert_eq!(
            r.seq
                .submit_form(&to_bytes(&c), SealedForm::Sealed2)
                .unwrap_err(),
            Reject::Malformed
        );
    }
    // Bytes that are no `Sealed2` at all.
    assert_eq!(
        r.seq
            .submit_form(&[1, 2, 3], SealedForm::Sealed2)
            .unwrap_err(),
        Reject::Malformed
    );
    assert!(r.seq.queue_snapshot().is_empty());
}

#[test]
fn unsorted_domain_link2_is_e_malformed_at_submit() {
    use hw_types::genesis::Genesis2;
    use hw_types::ids::DomainId;
    use hw_types::records::{DomainLink2, Inbound};
    let mut r = cnsa();
    let peer = Genesis2 {
        domain_label: "peer".into(),
        ordering_alg: 13,
        ordering_pk: vec![1],
        seal_alg: 15,
        seal_classical_pk: vec![2],
        seal_kem_pk: vec![3],
        governance_alg: 14,
        governance: vec![],
        threshold: 1,
        root_algs: vec![9, 1],
        chain_algs: vec![],
        static_algs: vec![12],
        created_at: 0,
    };
    let link = Envelope::DomainLink2(DomainLink2 {
        domain: DomainId([0; 32]),
        peer_genesis: peer,
        inbound: Inbound::Any,
        active: true,
        nonce: [0; 16],
        approvals: vec![],
    });
    // Plain, and sealed: an unsorted list never decodes, so the service refuses it.
    assert_eq!(
        r.seq
            .submit_form(&to_bytes(&link), SealedForm::Plain)
            .unwrap_err(),
        Reject::Malformed
    );
    let body = to_bytes(&sealed2(&r, &to_bytes(&link)));
    assert_eq!(
        r.seq.submit_form(&body, SealedForm::Sealed2).unwrap_err(),
        Reject::Malformed
    );
    assert!(r.seq.queue_snapshot().is_empty());
}
