// SPDX-License-Identifier: Apache-2.0

use hw_crypto::ecdsa_lane::P256Lane;
use hw_crypto::eddsa_lane::Ed25519Lane;
use hw_crypto::hash::h;
use hw_crypto::lane_key::{commit, derive_lane_key};
use hw_crypto::traits::{KeyPair, LaneScheme};
use hw_types::alg::AlgId;
use hw_types::tags;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn derivation_is_deterministic() {
    let seed = [7u8; 32];
    for s in [&P256Lane as &dyn LaneScheme, &Ed25519Lane] {
        assert_eq!(derive_lane_key(s, &seed, 1), derive_lane_key(s, &seed, 1));
    }
    // Index 0 must not panic.
    let _ = derive_lane_key(&P256Lane, &seed, 0);
}

// Deterministic sweep standing in for a proptest (hw-crypto carries no proptest dependency).
#[test]
fn different_indexes_and_seeds_give_different_keys() {
    let mut seen = std::collections::BTreeSet::new();
    for s in 0..8u8 {
        let mut seed = [0u8; 32];
        seed[0] = s;
        seed[31] = s.wrapping_mul(37);
        for index in 0..8u64 {
            let kp = derive_lane_key(&Ed25519Lane, &seed, index);
            assert!(seen.insert(kp.pk), "collision at seed {s} index {index}");
        }
    }
    assert_eq!(seen.len(), 64);
}

#[test]
fn derived_key_signs_and_verifies_p256_and_ed25519() {
    for s in [&P256Lane as &dyn LaneScheme, &Ed25519Lane] {
        let kp = derive_lane_key(s, &[1u8; 32], 1);
        assert_eq!(kp.pk.len(), s.pk_len());
        let sig = s.sign(&kp.sk, b"payload").unwrap();
        assert!(s.verify(&kp.pk, b"payload", &sig));
        assert!(!s.verify(&kp.pk, b"other", &sig));
    }
}

#[test]
fn commit_binds_algorithm_and_key() {
    let pk = [9u8; 33];
    let c = commit(AlgId::P256, &pk);
    assert_eq!(c, commit(AlgId::P256, &pk));
    assert_ne!(c, commit(AlgId::Ed25519, &pk));
    let mut other = pk;
    other[0] ^= 1;
    assert_ne!(c, commit(AlgId::P256, &other));
    // Exact preimage: tag, then alg byte and length-prefixed pk.
    let pre = hw_types::records::commit_preimage(AlgId::P256.to_u8(), &pk);
    assert_eq!(c, h(tags::COMMIT, &pre));
}

/// Rejects the first two candidates it is offered.
struct Picky {
    calls: AtomicUsize,
}

impl LaneScheme for Picky {
    fn alg(&self) -> AlgId {
        AlgId::Ed25519
    }
    fn sign(&self, _: &[u8], _: &[u8]) -> Option<Vec<u8>> {
        None
    }
    fn verify(&self, _: &[u8], _: &[u8], _: &[u8]) -> bool {
        false
    }
    fn pk_len(&self) -> usize {
        32
    }
    fn sig_len(&self) -> usize {
        64
    }
    fn keypair_from_bytes(&self, c: &[u8; 32]) -> Option<KeyPair> {
        if self.calls.fetch_add(1, Ordering::SeqCst) < 2 {
            None
        } else {
            Some(KeyPair {
                pk: c.to_vec(),
                sk: c.to_vec(),
            })
        }
    }
}

#[test]
fn counter_retries_until_valid_scalar() {
    let seed = [4u8; 32];
    let picky = Picky {
        calls: AtomicUsize::new(0),
    };
    let kp = derive_lane_key(&picky, &seed, 5);
    assert_eq!(picky.calls.load(Ordering::SeqCst), 3);
    let mut data = seed.to_vec();
    data.extend_from_slice(&5u64.to_be_bytes());
    data.extend_from_slice(&2u32.to_be_bytes());
    assert_eq!(kp.sk, h(tags::LANE_KEY, &data).to_vec());
}

#[test]
fn ed25519_uses_counter_zero() {
    let seed = [6u8; 32];
    let kp = derive_lane_key(&Ed25519Lane, &seed, 3);
    let mut data = seed.to_vec();
    data.extend_from_slice(&3u64.to_be_bytes());
    data.extend_from_slice(&0u32.to_be_bytes());
    assert_eq!(kp.sk, h(tags::LANE_KEY, &data).to_vec());
}
