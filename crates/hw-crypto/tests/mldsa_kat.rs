// SPDX-License-Identifier: Apache-2.0

mod common;

use common::parse_vectors;
use hw_crypto::mldsa::{MlDsa44Lane, MlDsa65Attestor, MlDsa65Root, verify_attestation};
use hw_crypto::traits::{Attestor, LaneScheme, RootScheme};

fn load(name: &str) -> Vec<std::collections::BTreeMap<String, Vec<u8>>> {
    let path = format!("{}/tests/vectors/mldsa/{name}", env!("CARGO_MANIFEST_DIR"));
    parse_vectors(&std::fs::read_to_string(path).unwrap())
}

/// Verify with the vector's own context via the crate API.
fn verify_ctx<P: ml_dsa::MlDsaParams>(pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    let Ok(pk) = ml_dsa::EncodedVerifyingKey::<P>::try_from(pk) else {
        return false;
    };
    let Ok(sig) = ml_dsa::EncodedSignature::<P>::try_from(sig) else {
        return false;
    };
    let vk = ml_dsa::VerifyingKey::<P>::decode(&pk);
    match ml_dsa::Signature::<P>::decode(&sig) {
        Some(s) => vk.verify_with_context(msg, ctx, &s),
        None => false,
    }
}

#[test]
fn ml_dsa_65_keygen_kat() {
    let v = load("mldsa65_keygen.txt");
    assert!(v.len() >= 2);
    for c in v {
        let kp = MlDsa65Root.keygen(&c["seed"]).unwrap();
        assert_eq!(kp.pk, c["pk"]);
    }
}

#[test]
fn ml_dsa_44_keygen_kat() {
    let v = load("mldsa44_keygen.txt");
    assert!(v.len() >= 2);
    for c in v {
        let seed: [u8; 32] = c["seed"].as_slice().try_into().unwrap();
        let kp = MlDsa44Lane.keypair_from_bytes(&seed).unwrap();
        assert_eq!(kp.pk, c["pk"]);
    }
}

#[test]
fn ml_dsa_65_sigver_kat() {
    let v = load("mldsa65_sigver.txt");
    let (mut pass, mut fail) = (0, 0);
    for c in v {
        let ok = c["ok"] == [1];
        assert_eq!(
            verify_ctx::<ml_dsa::MlDsa65>(&c["pk"], &c["msg"], &c["ctx"], &c["sig"]),
            ok
        );
        if c["ctx"].is_empty() {
            assert_eq!(MlDsa65Root.verify(&c["pk"], &c["msg"], &c["sig"]), ok);
        }
        if ok { pass += 1 } else { fail += 1 }
    }
    assert!(pass >= 1 && fail >= 1);
}

#[test]
fn ml_dsa_44_sigver_kat() {
    let v = load("mldsa44_sigver.txt");
    let (mut pass, mut fail) = (0, 0);
    for c in v {
        let ok = c["ok"] == [1];
        assert_eq!(
            verify_ctx::<ml_dsa::MlDsa44>(&c["pk"], &c["msg"], &c["ctx"], &c["sig"]),
            ok
        );
        if c["ctx"].is_empty() {
            assert_eq!(MlDsa44Lane.verify(&c["pk"], &c["msg"], &c["sig"]), ok);
        }
        if ok { pass += 1 } else { fail += 1 }
    }
    assert!(pass >= 1 && fail >= 1);
}

#[test]
fn sign_is_deterministic() {
    let kp = MlDsa65Root.keygen(&[3u8; 32]).unwrap();
    let a = MlDsa65Root.sign(&kp.sk, b"m").unwrap();
    let b = MlDsa65Root.sign(&kp.sk, b"m").unwrap();
    assert_eq!(a, b);
    assert!(MlDsa65Root.verify(&kp.pk, b"m", &a));
    let l = MlDsa44Lane.keypair_from_bytes(&[4u8; 32]).unwrap();
    let s = MlDsa44Lane.sign(&l.sk, b"m").unwrap();
    assert_eq!(s, MlDsa44Lane.sign(&l.sk, b"m").unwrap());
    assert!(MlDsa44Lane.verify(&l.pk, b"m", &s));
}

#[test]
fn verify_rejects_flipped_bit_in_message_signature_and_key() {
    let kp = MlDsa65Root.keygen(&[5u8; 32]).unwrap();
    let msg = b"hello".to_vec();
    let sig = MlDsa65Root.sign(&kp.sk, &msg).unwrap();
    assert!(MlDsa65Root.verify(&kp.pk, &msg, &sig));
    let mut m = msg.clone();
    m[0] ^= 1;
    assert!(!MlDsa65Root.verify(&kp.pk, &m, &sig));
    for i in [0, 100, sig.len() - 1] {
        let mut s = sig.clone();
        s[i] ^= 1;
        assert!(!MlDsa65Root.verify(&kp.pk, &msg, &s));
    }
    for i in [0, 100, kp.pk.len() - 1] {
        let mut p = kp.pk.clone();
        p[i] ^= 1;
        assert!(!MlDsa65Root.verify(&p, &msg, &sig));
    }
}

#[test]
fn verify_never_panics_on_wrong_lengths() {
    for n in [
        0usize, 1, 31, 1311, 1312, 1951, 1953, 2420, 3308, 3310, 5000,
    ] {
        let junk = vec![0xa5u8; n];
        assert!(!MlDsa65Root.verify(&junk, b"m", &junk));
        assert!(!MlDsa44Lane.verify(&junk, b"m", &junk));
        assert!(!verify_attestation(&junk, b"m", &junk));
    }
    assert!(MlDsa65Root.keygen(&[0u8; 31]).is_none());
    assert!(MlDsa65Root.sign(&[0u8; 33], b"m").is_none());
    assert!(MlDsa44Lane.sign(&[], b"m").is_none());
}

#[test]
fn attestor_signature_verifies_with_verify_attestation() {
    let a = MlDsa65Attestor::from_seed(&[8u8; 32]);
    let sig = a.attest(b"batch");
    assert!(verify_attestation(&a.public_key(), b"batch", &sig));
    assert!(!verify_attestation(&a.public_key(), b"other", &sig));
}

#[test]
fn sizes_ml_dsa() {
    assert_eq!(MlDsa65Root.pk_len(), 1952);
    assert_eq!(MlDsa65Root.sig_len(), 3309);
    assert_eq!(MlDsa44Lane.pk_len(), 1312);
    assert_eq!(MlDsa44Lane.sig_len(), 2420);
    let kp = MlDsa65Root.keygen(&[1u8; 32]).unwrap();
    assert_eq!(kp.pk.len(), 1952);
    assert_eq!(MlDsa65Root.sign(&kp.sk, b"x").unwrap().len(), 3309);
    let l = MlDsa44Lane.keypair_from_bytes(&[2u8; 32]).unwrap();
    assert_eq!(l.pk.len(), 1312);
    assert_eq!(MlDsa44Lane.sign(&l.sk, b"x").unwrap().len(), 2420);
}
