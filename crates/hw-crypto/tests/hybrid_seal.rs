// SPDX-License-Identifier: Apache-2.0

mod common;

use common::parse_vectors;
use hw_crypto::hybrid_seal::HybridSeal;
use hw_crypto::traits::{Seal, SealKeyPair};
use hw_types::genesis::Sealed;
#[allow(deprecated)]
use ml_kem::ExpandedKeyEncoding;
use ml_kem::kem::{Decapsulate, KeyExport};
use ml_kem::{DecapsulationKey, MlKem768};

const KEYGEN: &str = include_str!("vectors/mlkem/keygen.txt");
const DECAP: &str = include_str!("vectors/mlkem/decap.txt");

fn seed96(tag: u8) -> [u8; 96] {
    let mut s = [0u8; 96];
    for (i, b) in s.iter_mut().enumerate() {
        *b = tag.wrapping_mul(31).wrapping_add(i as u8);
    }
    s
}

fn fixture() -> (SealKeyPair, Sealed) {
    let keys = HybridSeal.keygen(&seed96(1));
    let sealed = HybridSeal
        .seal(
            &keys.x25519_pk,
            &keys.mlkem_pk,
            b"hello sealed world",
            &[7u8; 32],
            &[9u8; 32],
            &[3u8; 12],
        )
        .unwrap();
    (keys, sealed)
}

#[test]
#[allow(deprecated)]
fn ml_kem_768_keygen_kat() {
    let vs = parse_vectors(KEYGEN);
    assert_eq!(vs.len(), 2);
    for v in vs {
        let mut dz = [0u8; 64];
        dz[..32].copy_from_slice(&v["d"]);
        dz[32..].copy_from_slice(&v["z"]);
        let dk = DecapsulationKey::<MlKem768>::from_seed(ml_kem::Seed::from(dz));
        assert_eq!(dk.encapsulation_key().to_bytes().to_vec(), v["ek"]);
        assert_eq!(dk.to_expanded_bytes().to_vec(), v["dk"]);
    }
}

#[test]
#[allow(deprecated)]
fn ml_kem_768_decap_kat() {
    let vs = parse_vectors(DECAP);
    assert_eq!(vs.len(), 2);
    for v in vs {
        let enc =
            ml_kem::ExpandedDecapsulationKey::<MlKem768>::try_from(v["dk"].as_slice()).unwrap();
        let dk = DecapsulationKey::<MlKem768>::from_expanded_bytes(&enc).unwrap();
        let ct = ml_kem::Ciphertext::<MlKem768>::try_from(v["c"].as_slice()).unwrap();
        assert_eq!(dk.decapsulate(&ct).to_vec(), v["k"]);
    }
}

#[test]
fn seal_open_roundtrip() {
    let (keys, sealed) = fixture();
    assert_eq!(
        HybridSeal.open(&keys, &sealed).unwrap(),
        b"hello sealed world"
    );
}

#[test]
fn seal_is_deterministic_given_same_inputs() {
    assert_eq!(fixture().1, fixture().1);
}

#[test]
fn open_fails_on_tampered_ciphertext_nonce_ephemeral_and_kem_ct() {
    let (keys, sealed) = fixture();
    let mut a = sealed.clone();
    a.ciphertext[0] ^= 1;
    let mut b = sealed.clone();
    b.nonce[0] ^= 1;
    let mut c = sealed.clone();
    c.classical_ephemeral[0] ^= 1;
    let mut d = sealed.clone();
    d.kem_ct[0] ^= 1;
    for t in [a, b, c, d] {
        assert!(HybridSeal.open(&keys, &t).is_none());
    }
}

#[test]
fn open_fails_with_other_recipient_keys() {
    let (_, sealed) = fixture();
    let other = HybridSeal.keygen(&seed96(2));
    assert!(HybridSeal.open(&other, &sealed).is_none());
}

#[test]
fn open_fails_on_all_zero_x25519_shared_secret() {
    let (keys, mut sealed) = fixture();
    sealed.classical_ephemeral = [0u8; 32];
    assert!(HybridSeal.open(&keys, &sealed).is_none());
}

#[test]
fn sealed_sizes_match_protocol() {
    let (keys, sealed) = fixture();
    assert_eq!(sealed.classical_ephemeral.len(), 32);
    assert_eq!(sealed.kem_ct.len(), 1088);
    assert_eq!(sealed.nonce.len(), 12);
    assert_eq!(keys.mlkem_pk.len(), 1184);
    assert_eq!(sealed.ciphertext.len(), b"hello sealed world".len() + 16);
}
