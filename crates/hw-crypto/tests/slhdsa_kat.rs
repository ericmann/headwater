// SPDX-License-Identifier: Apache-2.0

mod common;

use common::parse_vectors;
use hw_crypto::slhdsa::SlhDsaSha2_128sRoot;
use hw_crypto::traits::RootScheme;

fn load(name: &str) -> Vec<std::collections::BTreeMap<String, Vec<u8>>> {
    let path = format!("{}/tests/vectors/slhdsa/{name}", env!("CARGO_MANIFEST_DIR"));
    parse_vectors(&std::fs::read_to_string(path).unwrap())
}

#[test]
fn slh_dsa_keygen_kat() {
    let v = load("keygen.txt");
    assert!(v.len() >= 2);
    for c in v {
        let kp = SlhDsaSha2_128sRoot.keygen(&c["seed"]).unwrap();
        assert_eq!(kp.pk, c["pk"]);
        assert_eq!(kp.sk, c["sk"]);
    }
}

#[test]
fn slh_dsa_sigver_kat() {
    use slh_dsa::{Sha2_128s, Signature, VerifyingKey};
    let (mut pass, mut fail) = (0, 0);
    for c in load("sigver.txt") {
        let ok = c["ok"] == [1];
        let vk = VerifyingKey::<Sha2_128s>::try_from(c["pk"].as_slice()).unwrap();
        let got = match Signature::<Sha2_128s>::try_from(c["sig"].as_slice()) {
            Ok(s) => vk.try_verify_with_context(&c["msg"], &c["ctx"], &s).is_ok(),
            Err(_) => false,
        };
        assert_eq!(got, ok);
        if c["ctx"].is_empty() {
            assert_eq!(
                SlhDsaSha2_128sRoot.verify(&c["pk"], &c["msg"], &c["sig"]),
                ok
            );
        }
        if ok { pass += 1 } else { fail += 1 }
    }
    assert!(pass >= 1 && fail >= 1);
}

#[test]
fn sign_is_deterministic() {
    let kp = SlhDsaSha2_128sRoot.keygen(&[3u8; 48]).unwrap();
    let a = SlhDsaSha2_128sRoot.sign(&kp.sk, b"m").unwrap();
    let b = SlhDsaSha2_128sRoot.sign(&kp.sk, b"m").unwrap();
    assert_eq!(a, b);
    assert!(SlhDsaSha2_128sRoot.verify(&kp.pk, b"m", &a));
}

#[test]
fn verify_rejects_flipped_bit() {
    let kp = SlhDsaSha2_128sRoot.keygen(&[5u8; 48]).unwrap();
    let sig = SlhDsaSha2_128sRoot.sign(&kp.sk, b"hello").unwrap();
    assert!(SlhDsaSha2_128sRoot.verify(&kp.pk, b"hello", &sig));
    assert!(!SlhDsaSha2_128sRoot.verify(&kp.pk, b"hellp", &sig));
    for i in [0, 100, sig.len() - 1] {
        let mut s = sig.clone();
        s[i] ^= 1;
        assert!(!SlhDsaSha2_128sRoot.verify(&kp.pk, b"hello", &s));
    }
    for i in [0, 31] {
        let mut p = kp.pk.clone();
        p[i] ^= 1;
        assert!(!SlhDsaSha2_128sRoot.verify(&p, b"hello", &sig));
    }
}

#[test]
fn verify_never_panics_on_wrong_lengths() {
    for n in [0usize, 1, 31, 32, 33, 7855, 7857, 9000] {
        let junk = vec![0xa5u8; n];
        assert!(!SlhDsaSha2_128sRoot.verify(&junk, b"m", &junk));
    }
    assert!(SlhDsaSha2_128sRoot.sign(&[0u8; 10], b"m").is_none());
}

#[test]
fn keygen_rejects_wrong_seed_length() {
    for n in [0usize, 16, 32, 47, 49, 64] {
        assert!(SlhDsaSha2_128sRoot.keygen(&vec![1u8; n]).is_none());
    }
    assert!(SlhDsaSha2_128sRoot.keygen(&[1u8; 48]).is_some());
}

#[test]
fn sizes_slh_dsa() {
    assert_eq!(SlhDsaSha2_128sRoot.seed_len(), 48);
    assert_eq!(SlhDsaSha2_128sRoot.pk_len(), 32);
    assert_eq!(SlhDsaSha2_128sRoot.sig_len(), 7856);
    let kp = SlhDsaSha2_128sRoot.keygen(&[1u8; 48]).unwrap();
    assert_eq!(kp.pk.len(), 32);
    assert_eq!(SlhDsaSha2_128sRoot.sign(&kp.sk, b"x").unwrap().len(), 7856);
}
