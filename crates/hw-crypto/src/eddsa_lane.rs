// SPDX-License-Identifier: Apache-2.0

//! Ed25519 chain lane scheme (PROTO sections 3 and 4.5): the 32 bytes are the
//! signing-key seed, verification is strict.

use crate::traits::{KeyPair, LaneScheme};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use hw_types::alg::AlgId;

pub struct Ed25519Lane;

impl LaneScheme for Ed25519Lane {
    fn alg(&self) -> AlgId {
        AlgId::Ed25519
    }

    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        let seed: [u8; 32] = sk.try_into().ok()?;
        Some(SigningKey::from_bytes(&seed).sign(msg).to_bytes().to_vec())
    }

    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        let Ok(pk): Result<[u8; 32], _> = pk.try_into() else {
            return false;
        };
        let Ok(sig): Result<[u8; 64], _> = sig.try_into() else {
            return false;
        };
        let Ok(vk) = VerifyingKey::from_bytes(&pk) else {
            return false;
        };
        vk.verify_strict(msg, &Signature::from_bytes(&sig)).is_ok()
    }

    fn pk_len(&self) -> usize {
        32
    }

    fn sig_len(&self) -> usize {
        64
    }

    fn keypair_from_bytes(&self, candidate: &[u8; 32]) -> Option<KeyPair> {
        let key = SigningKey::from_bytes(candidate);
        Some(KeyPair {
            pk: key.verifying_key().to_bytes().to_vec(),
            sk: candidate.to_vec(),
        })
    }
}
