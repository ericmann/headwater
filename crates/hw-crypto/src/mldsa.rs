// SPDX-License-Identifier: Apache-2.0

//! ML-DSA-87 and ML-DSA-65 (roots, attestors, governance, static lanes) and ML-DSA-44 (static lane), FIPS 204.
//! Signing is deterministic with an empty context. The secret key is the 32-byte seed,
//! re-expanded at signing. Verification returns `false` on any malformed input.

use crate::traits::{Attestor, KeyPair, LaneScheme, RootScheme};
use hw_types::alg::AlgId;
use ml_dsa::{Keypair, MlDsa44, MlDsa65, MlDsa87, Seed, Signature, SigningKey, VerifyingKey};

macro_rules! mldsa_ops {
    ($keygen:ident, $sign:ident, $verify:ident, $p:ty) => {
        pub(super) fn $keygen(seed: &[u8]) -> Option<KeyPair> {
            let seed: [u8; 32] = seed.try_into().ok()?;
            let sk = SigningKey::<$p>::from_seed(&Seed::from(seed));
            Some(KeyPair {
                pk: sk.verifying_key().encode().to_vec(),
                sk: seed.to_vec(),
            })
        }

        pub(super) fn $sign(sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
            let seed: [u8; 32] = sk.try_into().ok()?;
            let key = SigningKey::<$p>::from_seed(&Seed::from(seed));
            let sig = key.expanded_key().sign_deterministic(msg, b"").ok()?;
            Some(sig.encode().to_vec())
        }

        pub(super) fn $verify(pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
            let Ok(pk) = ml_dsa::EncodedVerifyingKey::<$p>::try_from(pk) else {
                return false;
            };
            let Ok(sig) = ml_dsa::EncodedSignature::<$p>::try_from(sig) else {
                return false;
            };
            let vk = VerifyingKey::<$p>::decode(&pk);
            let Some(sig) = Signature::<$p>::decode(&sig) else {
                return false;
            };
            vk.verify_with_context(msg, b"", &sig)
        }
    };
}

mod p65 {
    use super::*;
    mldsa_ops!(keygen, sign, verify, MlDsa65);
}
mod p87 {
    use super::*;
    mldsa_ops!(keygen, sign, verify, MlDsa87);
}
mod p44 {
    use super::*;
    mldsa_ops!(keygen, sign, verify, MlDsa44);
}

const PK65: usize = 1952;
const SIG65: usize = 3309;
const PK87: usize = 2592;
const SIG87: usize = 4627;
const PK44: usize = 1312;
const SIG44: usize = 2420;

/// ML-DSA-65 as a party root scheme.
pub struct MlDsa65Root;

impl RootScheme for MlDsa65Root {
    fn alg(&self) -> AlgId {
        AlgId::MlDsa65
    }
    fn seed_len(&self) -> usize {
        32
    }
    fn keygen(&self, seed: &[u8]) -> Option<KeyPair> {
        p65::keygen(seed)
    }
    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        p65::sign(sk, msg)
    }
    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        p65::verify(pk, msg, sig)
    }
    fn pk_len(&self) -> usize {
        PK65
    }
    fn sig_len(&self) -> usize {
        SIG65
    }
}

/// ML-DSA-44 as a static lane scheme.
pub struct MlDsa44Lane;

impl LaneScheme for MlDsa44Lane {
    fn alg(&self) -> AlgId {
        AlgId::MlDsa44
    }
    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        p44::sign(sk, msg)
    }
    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        p44::verify(pk, msg, sig)
    }
    fn pk_len(&self) -> usize {
        PK44
    }
    fn sig_len(&self) -> usize {
        SIG44
    }
    fn keypair_from_bytes(&self, candidate: &[u8; 32]) -> Option<KeyPair> {
        p44::keygen(candidate)
    }
}

/// The ordering service's ML-DSA-65 batch signer.
pub struct MlDsa65Attestor {
    seed: [u8; 32],
    pk: Vec<u8>,
}

impl MlDsa65Attestor {
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let pk = p65::keygen(seed).map(|k| k.pk).unwrap_or_default();
        Self { seed: *seed, pk }
    }
}

impl Attestor for MlDsa65Attestor {
    fn public_key(&self) -> Vec<u8> {
        self.pk.clone()
    }
    fn attest(&self, msg: &[u8]) -> Vec<u8> {
        p65::sign(&self.seed, msg).unwrap_or_default()
    }
}

/// Verify an attestor (ML-DSA-65) signature over `msg`.
pub fn verify_attestation(pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
    p65::verify(pk, msg, sig)
}

/// ML-DSA-65 as a static lane scheme.
pub struct MlDsa65Lane;

impl LaneScheme for MlDsa65Lane {
    fn alg(&self) -> AlgId {
        AlgId::StaticMlDsa65
    }
    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        p65::sign(sk, msg)
    }
    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        p65::verify(pk, msg, sig)
    }
    fn pk_len(&self) -> usize {
        PK65
    }
    fn sig_len(&self) -> usize {
        SIG65
    }
    fn keypair_from_bytes(&self, candidate: &[u8; 32]) -> Option<KeyPair> {
        p65::keygen(candidate)
    }
}

/// ML-DSA-87 as a party root scheme.
pub struct MlDsa87Root;

impl RootScheme for MlDsa87Root {
    fn alg(&self) -> AlgId {
        AlgId::MlDsa87
    }
    fn seed_len(&self) -> usize {
        32
    }
    fn keygen(&self, seed: &[u8]) -> Option<KeyPair> {
        p87::keygen(seed)
    }
    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        p87::sign(sk, msg)
    }
    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        p87::verify(pk, msg, sig)
    }
    fn pk_len(&self) -> usize {
        PK87
    }
    fn sig_len(&self) -> usize {
        SIG87
    }
}

/// ML-DSA-87 as a static lane scheme.
pub struct MlDsa87Lane;

impl LaneScheme for MlDsa87Lane {
    fn alg(&self) -> AlgId {
        AlgId::StaticMlDsa87
    }
    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        p87::sign(sk, msg)
    }
    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        p87::verify(pk, msg, sig)
    }
    fn pk_len(&self) -> usize {
        PK87
    }
    fn sig_len(&self) -> usize {
        SIG87
    }
    fn keypair_from_bytes(&self, candidate: &[u8; 32]) -> Option<KeyPair> {
        p87::keygen(candidate)
    }
}

/// The ordering service's ML-DSA-87 batch signer.
pub struct MlDsa87Attestor {
    seed: [u8; 32],
    pk: Vec<u8>,
}

impl MlDsa87Attestor {
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let pk = p87::keygen(seed).map(|k| k.pk).unwrap_or_default();
        Self { seed: *seed, pk }
    }
}

impl Attestor for MlDsa87Attestor {
    fn public_key(&self) -> Vec<u8> {
        self.pk.clone()
    }
    fn attest(&self, msg: &[u8]) -> Vec<u8> {
        p87::sign(&self.seed, msg).unwrap_or_default()
    }
}

/// Verify an attestor (ML-DSA-87) signature over `msg`.
pub fn verify_attestation_87(pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
    p87::verify(pk, msg, sig)
}
