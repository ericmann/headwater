// SPDX-License-Identifier: Apache-2.0

//! X25519 + ML-KEM-768 sealed submissions (PROTO section 11).
//!
//! `key = H("hw/seal/v1", x25519_shared || mlkem_shared || classical_ephemeral || kem_ct)`,
//! then ChaCha20-Poly1305 with the given nonce and empty associated data.

use crate::hash::h;
use crate::traits::{Seal, SealKeyPair};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hw_types::genesis::{Sealed, V1_KEM_CT_LEN};
use ml_kem::kem::{Decapsulate, KeyExport};
use ml_kem::{B32, DecapsulationKey, EncapsulationKey, MlKem768, Seed};
use x25519_dalek::{PublicKey, StaticSecret};

/// The `x25519+ml-kem-768` hybrid seal.
#[derive(Clone, Copy, Debug, Default)]
pub struct HybridSeal;

fn derive_key(x_shared: &[u8; 32], k_shared: &[u8], eph: &[u8; 32], ct: &[u8]) -> Key {
    let mut data = Vec::with_capacity(32 + k_shared.len() + 32 + ct.len());
    data.extend_from_slice(x_shared);
    data.extend_from_slice(k_shared);
    data.extend_from_slice(eph);
    data.extend_from_slice(ct);
    Key::from(h("hw/seal/v1", &data))
}

impl Seal for HybridSeal {
    fn keygen(&self, seed: &[u8; 96]) -> SealKeyPair {
        let mut xs = [0u8; 32];
        xs.copy_from_slice(&seed[..32]);
        let x_pk = PublicKey::from(&StaticSecret::from(xs));
        let mut dz = [0u8; 64];
        dz.copy_from_slice(&seed[32..]);
        let dk = DecapsulationKey::<MlKem768>::from_seed(Seed::from(dz));
        SealKeyPair {
            x25519_pk: x_pk.to_bytes(),
            x25519_sk: xs,
            mlkem_pk: dk.encapsulation_key().to_bytes().to_vec(),
            mlkem_sk: dz.to_vec(),
        }
    }

    fn seal(
        &self,
        x25519_pk: &[u8; 32],
        mlkem_pk: &[u8],
        plaintext: &[u8],
        eph_sk: &[u8; 32],
        kem_rnd: &[u8; 32],
        nonce: &[u8; 12],
    ) -> Option<Sealed> {
        let secret = StaticSecret::from(*eph_sk);
        let eph = PublicKey::from(&secret).to_bytes();
        let shared = secret.diffie_hellman(&PublicKey::from(*x25519_pk));
        if !shared.was_contributory() {
            return None;
        }
        let ek_bytes = ml_kem::kem::Key::<EncapsulationKey<MlKem768>>::try_from(mlkem_pk).ok()?;
        let ek = EncapsulationKey::<MlKem768>::new(&ek_bytes).ok()?;
        let (ct, k) = ek.encapsulate_deterministic(&B32::from(*kem_rnd));
        let kem_ct: [u8; V1_KEM_CT_LEN] = ct.as_slice().try_into().ok()?;
        let key = derive_key(shared.as_bytes(), k.as_slice(), &eph, &kem_ct);
        let ciphertext = ChaCha20Poly1305::new(&key)
            .encrypt(&Nonce::from(*nonce), plaintext)
            .ok()?;
        Some(Sealed {
            classical_ephemeral: eph,
            kem_ct,
            nonce: *nonce,
            ciphertext,
        })
    }

    fn open(&self, keys: &SealKeyPair, sealed: &Sealed) -> Option<Vec<u8>> {
        let secret = StaticSecret::from(keys.x25519_sk);
        let shared = secret.diffie_hellman(&PublicKey::from(sealed.classical_ephemeral));
        if !shared.was_contributory() {
            return None;
        }
        let dz: [u8; 64] = keys.mlkem_sk.as_slice().try_into().ok()?;
        let dk = DecapsulationKey::<MlKem768>::from_seed(Seed::from(dz));
        let ct = ml_kem::Ciphertext::<MlKem768>::try_from(sealed.kem_ct.as_slice()).ok()?;
        let k = dk.decapsulate(&ct);
        let key = derive_key(
            shared.as_bytes(),
            k.as_slice(),
            &sealed.classical_ephemeral,
            &sealed.kem_ct,
        );
        ChaCha20Poly1305::new(&key)
            .decrypt(&Nonce::from(sealed.nonce), sealed.ciphertext.as_slice())
            .ok()
    }
}
