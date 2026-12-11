// SPDX-License-Identifier: Apache-2.0

//! The scheme traits. Everything above `hw-crypto` reaches a scheme through these.
//! Signing is deterministic and key generation is seeded; `verify` and `open` return
//! `false` or `None` on any malformed input and never panic.

use hw_types::alg::AlgId;
use hw_types::genesis::{Sealed, Sealed2};

/// A public and secret key as raw bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPair {
    pub pk: Vec<u8>,
    pub sk: Vec<u8>,
}

/// A party root signature scheme.
pub trait RootScheme: Sync {
    fn alg(&self) -> AlgId;
    fn seed_len(&self) -> usize;
    fn keygen(&self, seed: &[u8]) -> Option<KeyPair>;
    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>>;
    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool;
    fn pk_len(&self) -> usize;
    fn sig_len(&self) -> usize;
}

/// A single-use or static lane signature scheme.
pub trait LaneScheme: Sync {
    fn alg(&self) -> AlgId;
    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>>;
    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool;
    fn pk_len(&self) -> usize;
    fn sig_len(&self) -> usize;
    /// `None` when the bytes are not a valid non-zero scalar for the scheme.
    fn keypair_from_bytes(&self, candidate: &[u8; 32]) -> Option<KeyPair>;
    /// Length of the candidate scalar bytes PROTO section 4.5 derives for this scheme.
    fn candidate_len(&self) -> usize {
        32
    }
    /// Like `keypair_from_bytes` for a candidate of `candidate_len` bytes. The default
    /// takes a 32-byte candidate and refuses any other length.
    fn keypair_from_candidate(&self, candidate: &[u8]) -> Option<KeyPair> {
        let c: &[u8; 32] = candidate.try_into().ok()?;
        self.keypair_from_bytes(c)
    }
}

/// The ordering service's batch signer.
pub trait Attestor {
    fn public_key(&self) -> Vec<u8>;
    fn attest(&self, msg: &[u8]) -> Vec<u8>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealKeyPair {
    pub x25519_pk: [u8; 32],
    pub x25519_sk: [u8; 32],
    pub mlkem_pk: Vec<u8>,
    pub mlkem_sk: Vec<u8>,
}

impl SealKeyPair {
    /// The classical public key, as `Genesis.seal_classical_pk` carries it.
    pub fn classical_pk(&self) -> &[u8; 32] {
        &self.x25519_pk
    }

    /// The KEM public key, as `Genesis.seal_kem_pk` carries it.
    pub fn kem_pk(&self) -> &[u8] {
        &self.mlkem_pk
    }
}

/// Hybrid sealed submissions (PROTO section 11).
pub trait Seal: Sync {
    fn keygen(&self, seed: &[u8; 96]) -> SealKeyPair;
    fn seal(
        &self,
        x25519_pk: &[u8; 32],
        mlkem_pk: &[u8],
        plaintext: &[u8],
        eph_sk: &[u8; 32],
        kem_rnd: &[u8; 32],
        nonce: &[u8; 12],
    ) -> Option<Sealed>;
    fn open(&self, keys: &SealKeyPair, sealed: &Sealed) -> Option<Vec<u8>>;
}

/// The keys of a `Sealed2` recipient: a classical key pair and a KEM key pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seal2KeyPair {
    pub classical_pk: Vec<u8>,
    pub classical_sk: Vec<u8>,
    pub kem_pk: Vec<u8>,
    pub kem_sk: Vec<u8>,
}

/// Version-2 sealed submissions (PROTO section 11), one implementation per seal row.
pub trait Seal2: Sync {
    fn alg(&self) -> AlgId;
    fn seed_len(&self) -> usize;
    fn keygen(&self, seed: &[u8]) -> Option<Seal2KeyPair>;
    fn seal(
        &self,
        classical_pk: &[u8],
        kem_pk: &[u8],
        plaintext: &[u8],
        eph_seed: &[u8],
        kem_rnd: &[u8; 32],
        nonce: &[u8; 12],
    ) -> Option<Sealed2>;
    fn open(&self, keys: &Seal2KeyPair, sealed: &Sealed2) -> Option<Vec<u8>>;
}
