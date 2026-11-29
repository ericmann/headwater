// SPDX-License-Identifier: Apache-2.0

mod common;

use common::parse_vectors;
use hw_crypto::ecdsa_lane::P256Lane;
use hw_crypto::eddsa_lane::Ed25519Lane;
use hw_crypto::traits::LaneScheme;
use hw_types::alg::AlgId;

// P-256 group order n.
const N: [u8; 32] = [
    0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63, 0x25, 0x51,
];

fn sub_be(a: &[u8; 32], b: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut borrow = 0i16;
    for i in (0..32).rev() {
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

/// High-S counterpart of a low-S 64-byte signature.
fn flip_s(sig: &[u8]) -> Vec<u8> {
    let mut out = sig[..32].to_vec();
    out.extend_from_slice(&sub_be(&N, &sig[32..]));
    out
}

fn arr32(v: &[u8]) -> [u8; 32] {
    v.try_into().unwrap()
}

fn p256_vectors() -> Vec<std::collections::BTreeMap<String, Vec<u8>>> {
    parse_vectors(include_str!("vectors/classical/p256_rfc6979.txt"))
}

fn ed_vectors() -> Vec<std::collections::BTreeMap<String, Vec<u8>>> {
    parse_vectors(include_str!("vectors/classical/ed25519_rfc8032.txt"))
}

/// min(s, n - s) in big-endian bytes.
fn low_s(s: &[u8]) -> Vec<u8> {
    let other = sub_be(&N, s);
    if other.as_slice() < s {
        other.to_vec()
    } else {
        s.to_vec()
    }
}

#[test]
fn p256_rfc6979_kat() {
    let vs = p256_vectors();
    assert_eq!(vs.len(), 2);
    for v in vs {
        let kp = P256Lane.keypair_from_bytes(&arr32(&v["sk"])).unwrap();
        assert_eq!(kp.pk, v["pk"]);
        let sig = P256Lane.sign(&kp.sk, &v["msg"]).unwrap();
        // The RFC's s may be high; ours is normalised, so compare after normalising both.
        let mut expect = v["r"].clone();
        expect.extend(low_s(&v["s"]));
        assert_eq!(sig, expect);
        assert!(P256Lane.verify(&kp.pk, &v["msg"], &sig));
    }
}

#[test]
fn ed25519_rfc8032_kat() {
    let vs = ed_vectors();
    // RFC 8032 section 7.1 tests 1, 2 and 3.
    assert_eq!(vs.len(), 3);
    for v in vs {
        let kp = Ed25519Lane.keypair_from_bytes(&arr32(&v["sk"])).unwrap();
        assert_eq!(kp.pk, v["pk"]);
        let sig = Ed25519Lane.sign(&kp.sk, &v["msg"]).unwrap();
        assert_eq!(sig, v["sig"]);
        assert!(Ed25519Lane.verify(&kp.pk, &v["msg"], &sig));
    }
}

#[test]
fn p256_public_key_is_33_bytes_compressed() {
    for b in [1u8, 2, 0x11, 0x7f] {
        let kp = P256Lane.keypair_from_bytes(&[b; 32]).unwrap();
        assert_eq!(kp.pk.len(), 33);
        assert!(kp.pk[0] == 2 || kp.pk[0] == 3);
        assert_eq!(P256Lane.pk_len(), 33);
        assert_eq!(P256Lane.alg(), AlgId::P256);
    }
}

#[test]
fn p256_signature_is_64_bytes_low_s() {
    let kp = P256Lane.keypair_from_bytes(&[7u8; 32]).unwrap();
    for i in 0..32u8 {
        let sig = P256Lane.sign(&kp.sk, &[i]).unwrap();
        assert_eq!(sig.len(), 64);
        assert_eq!(low_s(&sig[32..]), sig[32..]);
        assert_eq!(sig, P256Lane.sign(&kp.sk, &[i]).unwrap());
    }
}

#[test]
fn p256_verify_rejects_high_s() {
    let kp = P256Lane.keypair_from_bytes(&[9u8; 32]).unwrap();
    let sig = P256Lane.sign(&kp.sk, b"msg").unwrap();
    assert!(P256Lane.verify(&kp.pk, b"msg", &sig));
    assert!(!P256Lane.verify(&kp.pk, b"msg", &flip_s(&sig)));
}

#[test]
fn p256_zero_and_overflow_scalars_are_rejected() {
    assert!(P256Lane.keypair_from_bytes(&[0u8; 32]).is_none());
    assert!(P256Lane.keypair_from_bytes(&N).is_none());
    assert!(P256Lane.keypair_from_bytes(&[0xff; 32]).is_none());
    assert!(
        P256Lane
            .keypair_from_bytes(&sub_be(&N, &{
                let mut one = [0u8; 32];
                one[31] = 1;
                one
            }))
            .is_some()
    );
}

#[test]
fn ed25519_sizes() {
    let kp = Ed25519Lane.keypair_from_bytes(&[5u8; 32]).unwrap();
    assert_eq!(kp.pk.len(), 32);
    assert_eq!(Ed25519Lane.pk_len(), 32);
    assert_eq!(Ed25519Lane.sig_len(), 64);
    assert_eq!(Ed25519Lane.alg(), AlgId::Ed25519);
    assert_eq!(Ed25519Lane.sign(&kp.sk, b"x").unwrap().len(), 64);
    assert!(Ed25519Lane.keypair_from_bytes(&[0u8; 32]).is_some());
}

#[test]
fn verify_rejects_flipped_bit_both_schemes() {
    let schemes: [&dyn LaneScheme; 2] = [&P256Lane, &Ed25519Lane];
    for s in schemes {
        let kp = s.keypair_from_bytes(&[3u8; 32]).unwrap();
        let msg = b"hello";
        let sig = s.sign(&kp.sk, msg).unwrap();
        assert!(s.verify(&kp.pk, msg, &sig));
        assert!(!s.verify(&kp.pk, b"hellp", &sig));
        for i in [0usize, 10, 40, 63] {
            let mut bad = sig.clone();
            bad[i] ^= 1;
            assert!(!s.verify(&kp.pk, msg, &bad));
        }
        let mut badpk = kp.pk.clone();
        badpk[5] ^= 1;
        assert!(!s.verify(&badpk, msg, &sig));
    }
}

#[test]
fn verify_never_panics_on_wrong_lengths() {
    let schemes: [&dyn LaneScheme; 2] = [&P256Lane, &Ed25519Lane];
    for s in schemes {
        let kp = s.keypair_from_bytes(&[3u8; 32]).unwrap();
        let sig = s.sign(&kp.sk, b"m").unwrap();
        for n in [0usize, 1, 31, 32, 33, 34, 63, 64, 65, 200] {
            let junk = vec![0x55u8; n];
            let _ = s.verify(&junk, b"m", &sig);
            let _ = s.verify(&kp.pk, b"m", &junk);
            let _ = s.sign(&junk, b"m");
        }
        assert!(!s.verify(&[], b"m", &[]));
        // Non-compressed P-256 key (65 bytes, 0x04 prefix) is rejected.
        let mut unc = vec![0x04u8];
        unc.extend_from_slice(&[1u8; 64]);
        assert!(!s.verify(&unc, b"m", &sig));
    }
}
