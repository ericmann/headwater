// SPDX-License-Identifier: Apache-2.0

//! SLH-DSA-SHA2-128s (FIPS 205) as the default party root scheme.
//! Signing is deterministic (no added randomness) with an empty context.
//! The secret key in `KeyPair` is the 64-byte FIPS 205 private key encoding.

use crate::traits::{KeyPair, RootScheme};
use hw_types::alg::AlgId;
use slh_dsa::signature::Keypair;
use slh_dsa::{Sha2_128s, Signature, SigningKey, VerifyingKey};

const N: usize = 16;

/// SLH-DSA-SHA2-128s root scheme.
pub struct SlhDsaSha2_128sRoot;

impl RootScheme for SlhDsaSha2_128sRoot {
    fn alg(&self) -> AlgId {
        AlgId::SlhDsaSha2_128s
    }
    fn seed_len(&self) -> usize {
        3 * N
    }
    fn keygen(&self, seed: &[u8]) -> Option<KeyPair> {
        if seed.len() != 3 * N {
            return None;
        }
        let sk = SigningKey::<Sha2_128s>::slh_keygen_internal(
            &seed[..N],
            &seed[N..2 * N],
            &seed[2 * N..],
        );
        Some(KeyPair {
            pk: sk.verifying_key().to_vec(),
            sk: sk.to_vec(),
        })
    }
    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        let sk = SigningKey::<Sha2_128s>::try_from(sk).ok()?;
        let sig = sk.try_sign_with_context(msg, b"", None).ok()?;
        Some(sig.to_vec())
    }
    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        let Ok(vk) = VerifyingKey::<Sha2_128s>::try_from(pk) else {
            return false;
        };
        let Ok(sig) = Signature::<Sha2_128s>::try_from(sig) else {
            return false;
        };
        vk.try_verify_with_context(msg, b"", &sig).is_ok()
    }
    fn pk_len(&self) -> usize {
        32
    }
    fn sig_len(&self) -> usize {
        7856
    }
}
