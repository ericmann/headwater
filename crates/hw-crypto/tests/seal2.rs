// SPDX-License-Identifier: Apache-2.0

use hw_crypto::seal2::{SealP384MlKem1024, SealX25519MlKem768};
use hw_crypto::traits::{Seal2, Seal2KeyPair};
use hw_types::alg::AlgId;
use hw_types::genesis::Sealed2;
use sha3::{Digest, Sha3_256};

fn seed(len: usize, tag: u8) -> Vec<u8> {
    (0..len)
        .map(|i| tag.wrapping_mul(29).wrapping_add(i as u8).wrapping_add(1))
        .collect()
}

const MSG: &[u8] = b"a sealed version-2 submission";

fn fixture(s: &dyn Seal2) -> (Seal2KeyPair, Sealed2) {
    let keys = s.keygen(&seed(s.seed_len(), 1)).unwrap();
    let eph_len = s.alg().classical_ephemeral_len().unwrap();
    let eph = if s.alg() == AlgId::HybridSealP384 {
        seed(48, 5)
    } else {
        seed(eph_len, 5)
    };
    let sealed = s
        .seal(
            &keys.classical_pk,
            &keys.kem_pk,
            MSG,
            &eph,
            &[9u8; 32],
            &[3u8; 12],
        )
        .unwrap();
    (keys, sealed)
}

/// PROTO section 1: SHA3-256(u32(len(tag)) || tag || data), written out here.
fn second_h(tag: &str, data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha3_256::new();
    hasher.update((tag.len() as u32).to_be_bytes());
    hasher.update(tag.as_bytes());
    hasher.update(data);
    hasher.finalize().into()
}

#[test]
fn seal2_key_derivation_matches_a_second_implementation() {
    // Recompute the key from the two shared secrets taken apart by the test, then decrypt
    // with it; a wrong derivation cannot open the ciphertext.
    use aes_gcm::aead::{Aead, KeyInit};
    let s = SealP384MlKem1024;
    let (keys, sealed) = fixture(&s);

    let sk = p384::SecretKey::from_slice(&keys.classical_sk).unwrap();
    let eph = p384::PublicKey::from_sec1_bytes(&sealed.classical_ephemeral).unwrap();
    let classical = p384::ecdh::diffie_hellman(sk.to_nonzero_scalar(), eph.as_affine());
    let dz: [u8; 64] = keys.kem_sk.as_slice().try_into().unwrap();
    let dk = ml_kem::DecapsulationKey::<ml_kem::MlKem1024>::from_seed(ml_kem::Seed::from(dz));
    let ct = ml_kem::Ciphertext::<ml_kem::MlKem1024>::try_from(sealed.kem_ct.as_slice()).unwrap();
    let kem = ml_kem::kem::Decapsulate::decapsulate(&dk, &ct);

    let mut data = vec![15u8];
    data.extend_from_slice(classical.raw_secret_bytes());
    data.extend_from_slice(kem.as_slice());
    data.extend_from_slice(&sealed.classical_ephemeral);
    data.extend_from_slice(&sealed.kem_ct);
    let key = second_h("hw/seal/v2", &data);
    let plain = aes_gcm::Aes256Gcm::new(&key.into())
        .decrypt(
            &aes_gcm::Nonce::from(sealed.nonce),
            sealed.ciphertext.as_slice(),
        )
        .unwrap();
    assert_eq!(plain, MSG);

    // The same for the X25519 row, with ChaCha20-Poly1305.
    use chacha20poly1305::ChaCha20Poly1305;
    let s = SealX25519MlKem768;
    let (keys, sealed) = fixture(&s);
    let xs: [u8; 32] = keys.classical_sk.as_slice().try_into().unwrap();
    let xe: [u8; 32] = sealed.classical_ephemeral.as_slice().try_into().unwrap();
    let shared =
        x25519_dalek::StaticSecret::from(xs).diffie_hellman(&x25519_dalek::PublicKey::from(xe));
    let dz: [u8; 64] = keys.kem_sk.as_slice().try_into().unwrap();
    let dk = ml_kem::DecapsulationKey::<ml_kem::MlKem768>::from_seed(ml_kem::Seed::from(dz));
    let ct = ml_kem::Ciphertext::<ml_kem::MlKem768>::try_from(sealed.kem_ct.as_slice()).unwrap();
    let kem = ml_kem::kem::Decapsulate::decapsulate(&dk, &ct);
    let mut data = vec![7u8];
    data.extend_from_slice(shared.as_bytes());
    data.extend_from_slice(kem.as_slice());
    data.extend_from_slice(&sealed.classical_ephemeral);
    data.extend_from_slice(&sealed.kem_ct);
    let key = second_h("hw/seal/v2", &data);
    let plain = ChaCha20Poly1305::new(&key.into())
        .decrypt(
            &chacha20poly1305::Nonce::from(sealed.nonce),
            sealed.ciphertext.as_slice(),
        )
        .unwrap();
    assert_eq!(plain, MSG);
}

#[test]
fn p384_mlkem1024_round_trip() {
    let s = SealP384MlKem1024;
    let (keys, sealed) = fixture(&s);
    assert_eq!(sealed.alg, AlgId::HybridSealP384 as u8);
    assert_eq!(s.open(&keys, &sealed).unwrap(), MSG);
    assert_eq!(
        fixture(&s).1,
        sealed,
        "sealing is deterministic given its inputs"
    );
    let other = s.keygen(&seed(s.seed_len(), 2)).unwrap();
    assert!(s.open(&other, &sealed).is_none());
}

#[test]
fn x25519_mlkem768_seal2_round_trip() {
    let s = SealX25519MlKem768;
    let (keys, sealed) = fixture(&s);
    assert_eq!(sealed.alg, AlgId::HybridSeal as u8);
    assert_eq!(s.open(&keys, &sealed).unwrap(), MSG);
    let other = s.keygen(&seed(s.seed_len(), 2)).unwrap();
    assert!(s.open(&other, &sealed).is_none());
}

fn flip_each(sealed: &Sealed2) -> Vec<Sealed2> {
    let mut out = Vec::new();
    let mut a = sealed.clone();
    a.alg ^= 1;
    out.push(a);
    for i in [0, sealed.classical_ephemeral.len() - 1] {
        let mut b = sealed.clone();
        b.classical_ephemeral[i] ^= 1;
        out.push(b);
    }
    for i in [0, sealed.kem_ct.len() - 1] {
        let mut c = sealed.clone();
        c.kem_ct[i] ^= 1;
        out.push(c);
    }
    let mut d = sealed.clone();
    d.nonce[0] ^= 1;
    out.push(d);
    for i in [0, sealed.ciphertext.len() - 1] {
        let mut e = sealed.clone();
        e.ciphertext[i] ^= 1;
        out.push(e);
    }
    let mut f = sealed.clone();
    f.ciphertext.pop();
    out.push(f);
    let mut g = sealed.clone();
    g.classical_ephemeral.pop();
    out.push(g);
    let mut k = sealed.clone();
    k.kem_ct.push(0);
    out.push(k);
    let mut z = sealed.clone();
    z.classical_ephemeral.clear();
    z.kem_ct.clear();
    z.ciphertext.clear();
    out.push(z);
    out
}

#[test]
fn seal2_refuses_tampered_input() {
    for s in [&SealP384MlKem1024 as &dyn Seal2, &SealX25519MlKem768] {
        let (keys, sealed) = fixture(s);
        for t in flip_each(&sealed) {
            assert!(s.open(&keys, &t).is_none());
        }
        let mut bad_keys = keys.clone();
        bad_keys.kem_sk.pop();
        assert!(s.open(&bad_keys, &sealed).is_none());
        assert!(s.keygen(&seed(s.seed_len() - 1, 1)).is_none());
        assert!(
            s.seal(
                &keys.classical_pk,
                &keys.kem_pk[1..],
                MSG,
                &seed(32, 1),
                &[0; 32],
                &[0; 12]
            )
            .is_none()
        );
    }
}

#[test]
fn seal2_refuses_the_other_algorithm() {
    let (p_keys, p_sealed) = fixture(&SealP384MlKem1024);
    let (x_keys, x_sealed) = fixture(&SealX25519MlKem768);
    assert!(SealX25519MlKem768.open(&x_keys, &p_sealed).is_none());
    assert!(SealP384MlKem1024.open(&p_keys, &x_sealed).is_none());
    assert!(SealX25519MlKem768.open(&p_keys, &p_sealed).is_none());
    assert!(SealP384MlKem1024.open(&x_keys, &x_sealed).is_none());
    // Relabelled with the other row's alg byte: the length check and the key derivation refuse.
    let mut relabelled = p_sealed.clone();
    relabelled.alg = AlgId::HybridSeal as u8;
    assert!(SealX25519MlKem768.open(&x_keys, &relabelled).is_none());
}

#[test]
fn seal2_sizes_match_the_algorithm_table() {
    for s in [&SealP384MlKem1024 as &dyn Seal2, &SealX25519MlKem768] {
        let alg = s.alg();
        let (keys, sealed) = fixture(s);
        assert_eq!(Some(keys.classical_pk.len()), alg.classical_pk_len());
        assert_eq!(Some(keys.kem_pk.len()), alg.kem_pk_len());
        assert_eq!(
            Some(sealed.classical_ephemeral.len()),
            alg.classical_ephemeral_len()
        );
        assert_eq!(Some(sealed.kem_ct.len()), alg.kem_ct_len());
        assert_eq!(sealed.ciphertext.len(), MSG.len() + 16);
    }
}
