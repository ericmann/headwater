// SPDX-License-Identifier: Apache-2.0

//! Phase 0 spike: each cryptographic crate builds and round-trips once.
//! The calls here are the ones later tasks copy (see docs/spikes/P0-crypto-crates.md).

const MSG: &[u8] = b"headwater spike message";

#[test]
fn ml_dsa_65_roundtrip() {
    use ml_dsa::{KeyInit, Keypair, MlDsa65, Seed, Signature, SigningKey, VerifyingKey};
    let seed = Seed::from([7u8; 32]);
    let sk = SigningKey::<MlDsa65>::from_seed(&seed);
    let vk = sk.verifying_key();
    let sig = sk.expanded_key().sign_deterministic(MSG, b"").unwrap();
    assert!(vk.verify_with_context(MSG, b"", &sig));
    assert!(!vk.verify_with_context(b"tampered", b"", &sig));
    // Encoding round trip.
    let vk2 = VerifyingKey::<MlDsa65>::decode(&vk.encode());
    let sig2 = Signature::<MlDsa65>::decode(&sig.encode()).unwrap();
    assert!(vk2.verify_with_context(MSG, b"", &sig2));
    // Seed determinism.
    let again = SigningKey::<MlDsa65>::from_seed(&seed);
    assert!(again.verifying_key() == vk);
    let _ = <SigningKey<MlDsa65> as KeyInit>::new;
}

#[test]
fn ml_dsa_44_roundtrip() {
    use ml_dsa::{Keypair, MlDsa44, Seed, SigningKey};
    let sk = SigningKey::<MlDsa44>::from_seed(&Seed::from([9u8; 32]));
    let vk = sk.verifying_key();
    let sig = sk.expanded_key().sign_deterministic(MSG, b"").unwrap();
    assert!(vk.verify_with_context(MSG, b"", &sig));
    assert!(!vk.verify_with_context(b"tampered", b"", &sig));
}

#[test]
fn slh_dsa_sha2_128s_roundtrip() {
    use slh_dsa::signature::Keypair;
    use slh_dsa::{Sha2_128s, Signature, SigningKey, VerifyingKey};
    // n = 16 for the 128 parameter sets.
    let sk = SigningKey::<Sha2_128s>::slh_keygen_internal(&[1u8; 16], &[2u8; 16], &[3u8; 16]);
    let vk = sk.verifying_key();
    let start = std::time::Instant::now();
    let sig = sk.try_sign_with_context(MSG, b"", None).unwrap();
    eprintln!("slh-dsa-sha2-128s sign: {:?}", start.elapsed());
    assert!(vk.try_verify_with_context(MSG, b"", &sig).is_ok());
    assert!(vk.try_verify_with_context(b"tampered", b"", &sig).is_err());
    let vk2 = VerifyingKey::<Sha2_128s>::try_from(vk.to_vec().as_slice()).unwrap();
    let sig2 = Signature::<Sha2_128s>::try_from(sig.to_vec().as_slice()).unwrap();
    assert!(vk2.try_verify_with_context(MSG, b"", &sig2).is_ok());
}

#[test]
fn ml_kem_768_roundtrip() {
    use ml_kem::kem::{Decapsulate, KeyExport};
    use ml_kem::{DecapsulationKey, MlKem768};
    let dk = DecapsulationKey::<MlKem768>::from_seed(ml_kem::Seed::from([5u8; 64]));
    let ek = dk.encapsulation_key();
    let (ct, k_send) = ek.encapsulate_deterministic(&ml_kem::B32::from([6u8; 32]));
    let k_recv = dk.decapsulate(&ct);
    assert_eq!(k_send, k_recv);
    let mut bad = ct;
    bad[0] ^= 1;
    assert_ne!(dk.decapsulate(&bad), k_send);
    let _ = ek.to_bytes();
}

#[test]
fn p256_ecdsa_roundtrip() {
    use p256::ecdsa::signature::hazmat::{PrehashSigner, PrehashVerifier};
    use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
    let sk = SigningKey::from_bytes(&p256::FieldBytes::from([0x11u8; 32])).unwrap();
    let vk = VerifyingKey::from(&sk);
    let digest = [0x42u8; 32];
    let sig: Signature = sk.sign_prehash(&digest).unwrap();
    assert!(vk.verify_prehash(&digest, &sig).is_ok());
    assert!(vk.verify_prehash(&[0x43u8; 32], &sig).is_err());
    use p256::elliptic_curve::sec1::ToSec1Point;
    assert_eq!(vk.as_affine().to_sec1_point(true).as_bytes().len(), 33);
}

#[test]
fn ed25519_roundtrip() {
    use ed25519_dalek::{Signer, SigningKey, Verifier};
    let sk = SigningKey::from_bytes(&[0x22u8; 32]);
    let vk = sk.verifying_key();
    let sig = sk.sign(MSG);
    assert!(vk.verify(MSG, &sig).is_ok());
    assert!(vk.verify(b"tampered", &sig).is_err());
}

#[test]
fn x25519_roundtrip() {
    use x25519_dalek::{PublicKey, StaticSecret};
    let a = StaticSecret::from([0x33u8; 32]);
    let b = StaticSecret::from([0x44u8; 32]);
    let (pa, pb) = (PublicKey::from(&a), PublicKey::from(&b));
    let s1 = a.diffie_hellman(&pb);
    let s2 = b.diffie_hellman(&pa);
    assert_eq!(s1.as_bytes(), s2.as_bytes());
    let c = StaticSecret::from([0x55u8; 32]);
    assert_ne!(c.diffie_hellman(&pb).as_bytes(), s1.as_bytes());
}

struct SeededRng(fn_dsa::SHAKE256);

impl SeededRng {
    fn new(seed: &[u8]) -> Self {
        let mut sh = fn_dsa::SHAKE256::new();
        sh.inject(seed);
        sh.flip();
        Self(sh)
    }
}

impl fn_dsa::CryptoRng for SeededRng {}

impl fn_dsa::RngCore for SeededRng {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.0.extract(&mut b);
        u32::from_le_bytes(b)
    }
    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        self.0.extract(&mut b);
        u64::from_le_bytes(b)
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.0.extract(dest);
    }
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), fn_dsa::RngError> {
        self.0.extract(dest);
        Ok(())
    }
}

#[test]
fn fn_dsa_512_roundtrip() {
    use fn_dsa::{
        DOMAIN_NONE, FN_DSA_LOGN_512, HASH_ID_RAW, KeyPairGenerator, KeyPairGeneratorStandard,
        SigningKey, SigningKeyStandard, VerifyingKey, VerifyingKeyStandard, sign_key_size,
        signature_size, vrfy_key_size,
    };
    let mut kg = KeyPairGeneratorStandard::default();
    let mut sk_bytes = [0u8; sign_key_size(FN_DSA_LOGN_512)];
    let mut vk_bytes = [0u8; vrfy_key_size(FN_DSA_LOGN_512)];
    kg.keygen(
        FN_DSA_LOGN_512,
        &mut SeededRng::new(b"fn-dsa seed"),
        &mut sk_bytes,
        &mut vk_bytes,
    );
    let mut sk = SigningKeyStandard::decode(&sk_bytes).unwrap();
    let mut sig = vec![0u8; signature_size(sk.get_logn())];
    sk.sign(
        &mut SeededRng::new(b"fn-dsa nonce"),
        &DOMAIN_NONE,
        &HASH_ID_RAW,
        MSG,
        &mut sig,
    );
    let vk = VerifyingKeyStandard::decode(&vk_bytes).unwrap();
    assert!(vk.verify(&sig, &DOMAIN_NONE, &HASH_ID_RAW, MSG));
    assert!(!vk.verify(&sig, &DOMAIN_NONE, &HASH_ID_RAW, b"tampered"));
}

#[test]
fn chacha20poly1305_roundtrip() {
    use chacha20poly1305::aead::{Aead, KeyInit, Payload};
    use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
    let cipher = ChaCha20Poly1305::new(&Key::from([0x66u8; 32]));
    let nonce = Nonce::from([0x77u8; 12]);
    let ct = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: MSG,
                aad: b"aad",
            },
        )
        .unwrap();
    let pt = cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &ct,
                aad: b"aad",
            },
        )
        .unwrap();
    assert_eq!(pt, MSG);
    let mut bad = ct;
    bad[0] ^= 1;
    assert!(
        cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: &bad,
                    aad: b"aad"
                }
            )
            .is_err()
    );
}
