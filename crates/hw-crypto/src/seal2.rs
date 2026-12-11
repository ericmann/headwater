// SPDX-License-Identifier: Apache-2.0

//! `Sealed2` submissions: P-384 ECDH, ML-KEM-1024 and AES-256-GCM (PROTO section 11).

use crate::hash::h;
use crate::traits::{Seal2, Seal2KeyPair};
use aes_gcm::Aes256Gcm;
use aes_gcm::aead::{Aead, KeyInit};
use chacha20poly1305::ChaCha20Poly1305;
use hw_types::alg::AlgId;
use hw_types::genesis::Sealed2;
use hw_types::tags::SEAL_V2;
use ml_kem::kem::{Decapsulate, KeyExport};
use ml_kem::{B32, DecapsulationKey, EncapsulationKey, MlKem768, MlKem1024, Seed};

/// Length of the ML-KEM seed `d || z` kept as the KEM secret key.
const KEM_SEED_LEN: usize = 64;
/// Length of an X25519 or P-384 scalar seed, taken from the table's ephemeral/pk sizes.
const X25519_SCALAR_LEN: usize = 32;
const P384_SCALAR_LEN: usize = 48;

/// `key = H("hw/seal/v2", u8(alg) || classical_shared || kem_shared || classical_ephemeral || kem_ct)`.
fn derive_key(alg: AlgId, classical: &[u8], kem: &[u8], eph: &[u8], ct: &[u8]) -> [u8; 32] {
    let mut data = Vec::with_capacity(1 + classical.len() + kem.len() + eph.len() + ct.len());
    data.push(alg as u8);
    data.extend_from_slice(classical);
    data.extend_from_slice(kem);
    data.extend_from_slice(eph);
    data.extend_from_slice(ct);
    h(SEAL_V2, &data)
}

macro_rules! kem_fns {
    ($keygen:ident, $encap:ident, $decap:ident, $param:ty) => {
        fn $keygen(seed: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
            let dz: [u8; KEM_SEED_LEN] = seed.try_into().ok()?;
            let dk = DecapsulationKey::<$param>::from_seed(Seed::from(dz));
            Some((dk.encapsulation_key().to_bytes().to_vec(), dz.to_vec()))
        }
        fn $encap(pk: &[u8], rnd: &[u8; 32]) -> Option<(Vec<u8>, Vec<u8>)> {
            let ek_bytes = ml_kem::kem::Key::<EncapsulationKey<$param>>::try_from(pk).ok()?;
            let ek = EncapsulationKey::<$param>::new(&ek_bytes).ok()?;
            let (ct, k) = ek.encapsulate_deterministic(&B32::from(*rnd));
            Some((ct.as_slice().to_vec(), k.as_slice().to_vec()))
        }
        fn $decap(sk: &[u8], ct: &[u8]) -> Option<Vec<u8>> {
            let dz: [u8; KEM_SEED_LEN] = sk.try_into().ok()?;
            let dk = DecapsulationKey::<$param>::from_seed(Seed::from(dz));
            let ct = ml_kem::Ciphertext::<$param>::try_from(ct).ok()?;
            Some(dk.decapsulate(&ct).as_slice().to_vec())
        }
    };
}

kem_fns!(kem768_keygen, kem768_encap, kem768_decap, MlKem768);
kem_fns!(kem1024_keygen, kem1024_encap, kem1024_decap, MlKem1024);

fn check_sealed(alg: AlgId, sealed: &Sealed2) -> Option<()> {
    if sealed.alg != alg as u8
        || Some(sealed.classical_ephemeral.len()) != alg.classical_ephemeral_len()
        || Some(sealed.kem_ct.len()) != alg.kem_ct_len()
    {
        return None;
    }
    Some(())
}

/// `p384+ml-kem-1024` with AES-256-GCM.
#[derive(Clone, Copy, Debug, Default)]
pub struct SealP384MlKem1024;

fn p384_secret(seed: &[u8]) -> Option<p384::SecretKey> {
    if seed.len() != P384_SCALAR_LEN {
        return None;
    }
    p384::SecretKey::from_slice(seed).ok()
}

fn p384_compressed(sk: &p384::SecretKey) -> Vec<u8> {
    use p384::elliptic_curve::sec1::ToSec1Point;
    sk.public_key().to_sec1_point(true).as_bytes().to_vec()
}

fn p384_shared(sk: &p384::SecretKey, pk: &[u8]) -> Option<Vec<u8>> {
    let pk = p384::PublicKey::from_sec1_bytes(pk).ok()?;
    let shared = p384::ecdh::diffie_hellman(sk.to_nonzero_scalar(), pk.as_affine());
    Some(shared.raw_secret_bytes().to_vec())
}

impl Seal2 for SealP384MlKem1024 {
    fn alg(&self) -> AlgId {
        AlgId::HybridSealP384
    }

    fn seed_len(&self) -> usize {
        P384_SCALAR_LEN + KEM_SEED_LEN
    }

    fn keygen(&self, seed: &[u8]) -> Option<Seal2KeyPair> {
        if seed.len() != self.seed_len() {
            return None;
        }
        let sk = p384_secret(&seed[..P384_SCALAR_LEN])?;
        let (kem_pk, kem_sk) = kem1024_keygen(&seed[P384_SCALAR_LEN..])?;
        Some(Seal2KeyPair {
            classical_pk: p384_compressed(&sk),
            classical_sk: seed[..P384_SCALAR_LEN].to_vec(),
            kem_pk,
            kem_sk,
        })
    }

    fn seal(
        &self,
        classical_pk: &[u8],
        kem_pk: &[u8],
        plaintext: &[u8],
        eph_seed: &[u8],
        kem_rnd: &[u8; 32],
        nonce: &[u8; 12],
    ) -> Option<Sealed2> {
        let eph = p384_secret(eph_seed)?;
        let eph_pub = p384_compressed(&eph);
        let shared = p384_shared(&eph, classical_pk)?;
        let (kem_ct, kem_shared) = kem1024_encap(kem_pk, kem_rnd)?;
        let key = derive_key(self.alg(), &shared, &kem_shared, &eph_pub, &kem_ct);
        let ciphertext = Aes256Gcm::new(&key.into())
            .encrypt(&aes_gcm::Nonce::from(*nonce), plaintext)
            .ok()?;
        Some(Sealed2 {
            alg: self.alg() as u8,
            classical_ephemeral: eph_pub,
            kem_ct,
            nonce: *nonce,
            ciphertext,
        })
    }

    fn open(&self, keys: &Seal2KeyPair, sealed: &Sealed2) -> Option<Vec<u8>> {
        check_sealed(self.alg(), sealed)?;
        let sk = p384_secret(&keys.classical_sk)?;
        let shared = p384_shared(&sk, &sealed.classical_ephemeral)?;
        let kem_shared = kem1024_decap(&keys.kem_sk, &sealed.kem_ct)?;
        let key = derive_key(
            self.alg(),
            &shared,
            &kem_shared,
            &sealed.classical_ephemeral,
            &sealed.kem_ct,
        );
        Aes256Gcm::new(&key.into())
            .decrypt(
                &aes_gcm::Nonce::from(sealed.nonce),
                sealed.ciphertext.as_slice(),
            )
            .ok()
    }
}

/// `x25519+ml-kem-768` in the `Sealed2` form, with ChaCha20-Poly1305.
#[derive(Clone, Copy, Debug, Default)]
pub struct SealX25519MlKem768;

fn x25519_shared(sk: &[u8], pk: &[u8]) -> Option<Vec<u8>> {
    let sk: [u8; X25519_SCALAR_LEN] = sk.try_into().ok()?;
    let pk: [u8; X25519_SCALAR_LEN] = pk.try_into().ok()?;
    let shared =
        x25519_dalek::StaticSecret::from(sk).diffie_hellman(&x25519_dalek::PublicKey::from(pk));
    if !shared.was_contributory() {
        return None;
    }
    Some(shared.as_bytes().to_vec())
}

fn x25519_public(sk: &[u8]) -> Option<Vec<u8>> {
    let sk: [u8; X25519_SCALAR_LEN] = sk.try_into().ok()?;
    Some(
        x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(sk))
            .to_bytes()
            .to_vec(),
    )
}

impl Seal2 for SealX25519MlKem768 {
    fn alg(&self) -> AlgId {
        AlgId::HybridSeal
    }

    fn seed_len(&self) -> usize {
        X25519_SCALAR_LEN + KEM_SEED_LEN
    }

    fn keygen(&self, seed: &[u8]) -> Option<Seal2KeyPair> {
        if seed.len() != self.seed_len() {
            return None;
        }
        let (kem_pk, kem_sk) = kem768_keygen(&seed[X25519_SCALAR_LEN..])?;
        Some(Seal2KeyPair {
            classical_pk: x25519_public(&seed[..X25519_SCALAR_LEN])?,
            classical_sk: seed[..X25519_SCALAR_LEN].to_vec(),
            kem_pk,
            kem_sk,
        })
    }

    fn seal(
        &self,
        classical_pk: &[u8],
        kem_pk: &[u8],
        plaintext: &[u8],
        eph_seed: &[u8],
        kem_rnd: &[u8; 32],
        nonce: &[u8; 12],
    ) -> Option<Sealed2> {
        let eph_pub = x25519_public(eph_seed)?;
        let shared = x25519_shared(eph_seed, classical_pk)?;
        let (kem_ct, kem_shared) = kem768_encap(kem_pk, kem_rnd)?;
        let key = derive_key(self.alg(), &shared, &kem_shared, &eph_pub, &kem_ct);
        let ciphertext = ChaCha20Poly1305::new(&key.into())
            .encrypt(&chacha20poly1305::Nonce::from(*nonce), plaintext)
            .ok()?;
        Some(Sealed2 {
            alg: self.alg() as u8,
            classical_ephemeral: eph_pub,
            kem_ct,
            nonce: *nonce,
            ciphertext,
        })
    }

    fn open(&self, keys: &Seal2KeyPair, sealed: &Sealed2) -> Option<Vec<u8>> {
        check_sealed(self.alg(), sealed)?;
        let shared = x25519_shared(&keys.classical_sk, &sealed.classical_ephemeral)?;
        let kem_shared = kem768_decap(&keys.kem_sk, &sealed.kem_ct)?;
        let key = derive_key(
            self.alg(),
            &shared,
            &kem_shared,
            &sealed.classical_ephemeral,
            &sealed.kem_ct,
        );
        ChaCha20Poly1305::new(&key.into())
            .decrypt(
                &chacha20poly1305::Nonce::from(sealed.nonce),
                sealed.ciphertext.as_slice(),
            )
            .ok()
    }
}
