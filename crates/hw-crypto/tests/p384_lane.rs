// SPDX-License-Identifier: Apache-2.0

mod common;

use common::parse_vectors;
use hw_crypto::ecdsa_p384::P384Lane;
use hw_crypto::hash::h;
use hw_crypto::traits::LaneScheme;
use hw_types::alg::AlgId;
use hw_types::tags;

// P-384 group order n.
const N: [u8; 48] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xc7, 0x63, 0x4d, 0x81, 0xf4, 0x37, 0x2d, 0xdf,
    0x58, 0x1a, 0x0d, 0xb2, 0x48, 0xb0, 0xa7, 0x7a, 0xec, 0xec, 0x19, 0x6a, 0xcc, 0xc5, 0x29, 0x73,
];

fn sub_be(a: &[u8; 48], b: &[u8]) -> [u8; 48] {
    let mut out = [0u8; 48];
    let mut borrow = 0i16;
    for i in (0..48).rev() {
        let mut d = a[i] as i16 - b[i] as i16 - borrow;
        borrow = 0;
        if d < 0 {
            d += 256;
            borrow = 1;
        }
        out[i] = d as u8;
    }
    out
}

fn flip_s(sig: &[u8]) -> Vec<u8> {
    let mut out = sig[..48].to_vec();
    out.extend_from_slice(&sub_be(&N, &sig[48..]));
    out
}

fn key(i: u32) -> hw_crypto::traits::KeyPair {
    let mut c = h(tags::LANE_KEY, &i.to_be_bytes()).to_vec();
    c.extend_from_slice(&h(tags::LANE_KEY, &[1, i as u8])[..16]);
    P384Lane.keypair_from_candidate(&c).expect("in range")
}

#[test]
fn p384_rfc6979_vectors_sign_and_verify() {
    let vectors = parse_vectors(include_str!("vectors/p384/ecdsa_p384_rfc6979.txt"));
    assert!(!vectors.is_empty());
    for v in &vectors {
        let kp = P384Lane.keypair_from_candidate(&v["sk"]).unwrap();
        assert_eq!(kp.pk, v["pk"]);
        let sig = P384Lane.sign(&v["sk"], &v["msg"]).unwrap();
        let mut expect = v["r"].clone();
        let s: [u8; 48] = v["s"].as_slice().try_into().unwrap();
        let flipped = sub_be(&N, &s);
        let s_low = if flipped < s { flipped } else { s };
        expect.extend_from_slice(&s_low);
        assert_eq!(sig, expect);
        assert!(P384Lane.verify(&v["pk"], &v["msg"], &sig));
    }
}

#[test]
fn p384_signatures_are_low_s() {
    let mut high_seen = 0;
    for i in 0..200u32 {
        let kp = key(i);
        let msg = h(tags::LANE_KEY, &i.to_le_bytes());
        let sig = P384Lane.sign(&kp.sk, &msg).unwrap();
        assert!(P384Lane.verify(&kp.pk, &msg, &sig));
        let twin = flip_s(&sig);
        if twin[48..] < sig[48..] {
            high_seen += 1;
        }
    }
    assert_eq!(high_seen, 0);
}

#[test]
fn p384_verify_rejects_high_s() {
    let kp = key(1);
    let msg = [5u8; 32];
    let sig = P384Lane.sign(&kp.sk, &msg).unwrap();
    let twin = flip_s(&sig);
    assert_ne!(twin, sig);
    assert!(P384Lane.verify(&kp.pk, &msg, &sig));
    assert!(!P384Lane.verify(&kp.pk, &msg, &twin));
}

#[test]
fn p384_sizes_match_the_algorithm_table() {
    assert_eq!(P384Lane.alg(), AlgId::P384);
    assert_eq!(Some(P384Lane.pk_len()), AlgId::P384.pk_len());
    assert_eq!(Some(P384Lane.sig_len()), AlgId::P384.sig_len());
    assert_eq!(P384Lane.candidate_len(), 48);
    let kp = key(2);
    assert_eq!(kp.pk.len(), 49);
    assert_eq!(P384Lane.sign(&kp.sk, &[0u8; 32]).unwrap().len(), 96);
}

#[test]
fn p384_verify_rejects_malformed_input() {
    let kp = key(3);
    let msg = [1u8; 32];
    let sig = P384Lane.sign(&kp.sk, &msg).unwrap();
    assert!(!P384Lane.verify(&kp.pk, &[2u8; 32], &sig));
    assert!(!P384Lane.verify(&kp.pk[..48], &msg, &sig));
    assert!(!P384Lane.verify(&kp.pk, &msg, &sig[..95]));
    assert!(!P384Lane.verify(&[], &msg, &[]));
    let mut bad_prefix = kp.pk.clone();
    bad_prefix[0] = 4;
    assert!(!P384Lane.verify(&bad_prefix, &msg, &sig));
    assert!(!P384Lane.verify(&[2u8; 49], &msg, &sig));
    assert!(!P384Lane.verify(&kp.pk, &msg, &[0u8; 96]));
    assert!(!P384Lane.verify(&kp.pk, &msg, &[0xffu8; 96]));
    // candidates: zero, n, wrong length, and the 32-byte entry point
    assert!(P384Lane.keypair_from_candidate(&[0u8; 48]).is_none());
    assert!(P384Lane.keypair_from_candidate(&N).is_none());
    assert!(P384Lane.keypair_from_candidate(&[1u8; 32]).is_none());
    assert!(P384Lane.keypair_from_bytes(&[1u8; 32]).is_none());
    assert!(P384Lane.sign(&[0u8; 48], &msg).is_none());
    assert!(P384Lane.sign(&[1u8; 32], &msg).is_none());
}
