// SPDX-License-Identifier: Apache-2.0

mod common;

use common::parse_vectors;
use hw_crypto::mldsa::{
    MlDsa65Lane, MlDsa65Root, MlDsa87Attestor, MlDsa87Lane, MlDsa87Root, verify_attestation,
    verify_attestation_87,
};
use hw_crypto::traits::{Attestor, LaneScheme, RootScheme};
use hw_types::alg::AlgId;

fn load(name: &str) -> Vec<std::collections::BTreeMap<String, Vec<u8>>> {
    let path = format!("{}/tests/vectors/mldsa/{name}", env!("CARGO_MANIFEST_DIR"));
    parse_vectors(&std::fs::read_to_string(path).unwrap())
}

fn verify_ctx(pk: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    let Ok(pk) = ml_dsa::EncodedVerifyingKey::<ml_dsa::MlDsa87>::try_from(pk) else {
        return false;
    };
    let Ok(sig) = ml_dsa::EncodedSignature::<ml_dsa::MlDsa87>::try_from(sig) else {
        return false;
    };
    let vk = ml_dsa::VerifyingKey::<ml_dsa::MlDsa87>::decode(&pk);
    match ml_dsa::Signature::<ml_dsa::MlDsa87>::decode(&sig) {
        Some(s) => vk.verify_with_context(msg, ctx, &s),
        None => false,
    }
}

#[test]
fn mldsa87_keygen_vectors() {
    let v = load("mldsa87_keygen.txt");
    assert!(v.len() >= 2);
    for c in v {
        let kp = MlDsa87Root.keygen(&c["seed"]).unwrap();
        assert_eq!(kp.pk, c["pk"]);
        let seed: [u8; 32] = c["seed"].as_slice().try_into().unwrap();
        assert_eq!(MlDsa87Lane.keypair_from_bytes(&seed).unwrap().pk, c["pk"]);
        assert_eq!(MlDsa87Attestor::from_seed(&seed).public_key(), c["pk"]);
    }
}

/// The ACVP group is external, pure and deterministic with an empty context, and its
/// secret key is the expanded form, which only the deprecated constructor reads.
#[test]
#[allow(deprecated)]
fn mldsa87_siggen_vectors() {
    let v = load("mldsa87_siggen.txt");
    assert!(v.len() >= 2);
    for c in v {
        assert!(c["ctx"].is_empty());
        let sk = ml_dsa::ExpandedSigningKeyBytes::<ml_dsa::MlDsa87>::try_from(c["sk"].as_slice())
            .unwrap();
        let sk = ml_dsa::ExpandedSigningKey::<ml_dsa::MlDsa87>::from_expanded(&sk);
        let sig = sk.sign_deterministic(&c["msg"], &c["ctx"]).unwrap();
        assert_eq!(sig.encode().as_slice(), c["sig"].as_slice());
        assert!(MlDsa87Root.verify(&c["pk"], &c["msg"], &c["sig"]));
        assert!(MlDsa87Lane.verify(&c["pk"], &c["msg"], &c["sig"]));
        assert!(verify_attestation_87(&c["pk"], &c["msg"], &c["sig"]));
        let mut bad = c["sig"].clone();
        bad[10] ^= 1;
        assert!(!MlDsa87Root.verify(&c["pk"], &c["msg"], &bad));
    }
}

#[test]
fn mldsa87_sigver_vectors() {
    let v = load("mldsa87_sigver.txt");
    let (mut pass, mut fail) = (0, 0);
    for c in v {
        let ok = c["ok"] == [1];
        assert_eq!(verify_ctx(&c["pk"], &c["msg"], &c["ctx"], &c["sig"]), ok);
        if c["ctx"].is_empty() {
            assert_eq!(MlDsa87Root.verify(&c["pk"], &c["msg"], &c["sig"]), ok);
            assert_eq!(MlDsa87Lane.verify(&c["pk"], &c["msg"], &c["sig"]), ok);
        }
        if ok { pass += 1 } else { fail += 1 }
    }
    assert!(pass >= 1 && fail >= 1);
}

#[test]
fn mldsa87_root_lane_and_attestor_round_trip() {
    let kp = MlDsa87Root.keygen(&[1u8; 32]).unwrap();
    let sig = MlDsa87Root.sign(&kp.sk, b"m").unwrap();
    assert_eq!(sig, MlDsa87Root.sign(&kp.sk, b"m").unwrap());
    assert!(MlDsa87Root.verify(&kp.pk, b"m", &sig));
    assert!(!MlDsa87Root.verify(&kp.pk, b"n", &sig));

    let l = MlDsa87Lane.keypair_from_bytes(&[2u8; 32]).unwrap();
    let ls = MlDsa87Lane.sign(&l.sk, b"m").unwrap();
    assert!(MlDsa87Lane.verify(&l.pk, b"m", &ls));
    assert!(!MlDsa87Lane.verify(&l.pk, b"n", &ls));

    let a = MlDsa87Attestor::from_seed(&[3u8; 32]);
    let s = a.attest(b"batch");
    assert!(verify_attestation_87(&a.public_key(), b"batch", &s));
    assert!(!verify_attestation_87(&a.public_key(), b"other", &s));

    for n in [0usize, 1, 2591, 2593, 4626, 4628] {
        let junk = vec![0xa5u8; n];
        assert!(!MlDsa87Root.verify(&junk, b"m", &junk));
        assert!(!MlDsa87Lane.verify(&junk, b"m", &junk));
    }
    assert!(MlDsa87Root.keygen(&[0u8; 31]).is_none());
    assert!(MlDsa87Lane.sign(&[], b"m").is_none());
}

#[test]
fn mldsa65_static_lane_round_trip() {
    assert_eq!(MlDsa65Lane.alg(), AlgId::StaticMlDsa65);
    let l = MlDsa65Lane.keypair_from_bytes(&[4u8; 32]).unwrap();
    let s = MlDsa65Lane.sign(&l.sk, b"m").unwrap();
    assert_eq!(s, MlDsa65Lane.sign(&l.sk, b"m").unwrap());
    assert!(MlDsa65Lane.verify(&l.pk, b"m", &s));
    assert!(!MlDsa65Lane.verify(&l.pk, b"n", &s));
    assert!(MlDsa65Root.verify(&l.pk, b"m", &s));
    assert!(MlDsa65Lane.sign(&[0u8; 5], b"m").is_none());
}

#[test]
fn mldsa87_sizes_match_the_algorithm_table() {
    let kp = MlDsa87Root.keygen(&[1u8; 32]).unwrap();
    let sig = MlDsa87Root.sign(&kp.sk, b"x").unwrap();
    let l = MlDsa87Lane.keypair_from_bytes(&[2u8; 32]).unwrap();
    let l65 = MlDsa65Lane.keypair_from_bytes(&[2u8; 32]).unwrap();
    assert_eq!(MlDsa87Root.alg(), AlgId::MlDsa87);
    assert_eq!(MlDsa87Lane.alg(), AlgId::StaticMlDsa87);
    assert_eq!(MlDsa87Root.seed_len(), 32);
    assert_eq!(Some(MlDsa87Root.pk_len()), AlgId::MlDsa87.pk_len());
    assert_eq!(Some(MlDsa87Root.sig_len()), AlgId::MlDsa87.sig_len());
    assert_eq!(Some(MlDsa87Lane.pk_len()), AlgId::StaticMlDsa87.pk_len());
    assert_eq!(Some(MlDsa87Lane.sig_len()), AlgId::StaticMlDsa87.sig_len());
    assert_eq!(Some(MlDsa65Lane.pk_len()), AlgId::StaticMlDsa65.pk_len());
    assert_eq!(Some(MlDsa65Lane.sig_len()), AlgId::StaticMlDsa65.sig_len());
    assert_eq!(Some(kp.pk.len()), AlgId::MlDsa87.pk_len());
    assert_eq!(Some(sig.len()), AlgId::MlDsa87.sig_len());
    assert_eq!(Some(l.pk.len()), AlgId::StaticMlDsa87.pk_len());
    assert_eq!(Some(l65.pk.len()), AlgId::StaticMlDsa65.pk_len());
    assert_eq!(
        Some(MlDsa65Lane.sign(&l65.sk, b"x").unwrap().len()),
        AlgId::StaticMlDsa65.sig_len()
    );
}

#[test]
fn parameter_sets_do_not_cross_verify() {
    let l65 = MlDsa65Lane.keypair_from_bytes(&[7u8; 32]).unwrap();
    let l87 = MlDsa87Lane.keypair_from_bytes(&[7u8; 32]).unwrap();
    let s65 = MlDsa65Lane.sign(&l65.sk, b"m").unwrap();
    let s87 = MlDsa87Lane.sign(&l87.sk, b"m").unwrap();
    assert!(!MlDsa87Lane.verify(&l87.pk, b"m", &s65));
    assert!(!MlDsa65Lane.verify(&l65.pk, b"m", &s87));
    assert!(!MlDsa87Lane.verify(&l65.pk, b"m", &s65));
    assert!(!MlDsa65Lane.verify(&l87.pk, b"m", &s87));
    assert!(!verify_attestation(&l87.pk, b"m", &s87));
    assert!(!verify_attestation_87(&l65.pk, b"m", &s65));
}
