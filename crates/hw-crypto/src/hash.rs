// SPDX-License-Identifier: Apache-2.0

//! `H(tag, data) = SHA3-256(u32_be(len(tag)) || tag || data)` (PROTO section 1).

use hw_types::hash::HashFn;
use sha3::{Digest, Sha3_256};

/// Plain SHA3-256.
pub fn sha3_256(data: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out.copy_from_slice(&Sha3_256::digest(data));
    out
}

/// The domain-separated hash used everywhere in the protocol.
pub fn h(tag: &str, data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha3_256::new();
    hasher.update((tag.len() as u32).to_be_bytes());
    hasher.update(tag.as_bytes());
    hasher.update(data);
    let mut out = [0u8; 32];
    out.copy_from_slice(&hasher.finalize());
    out
}

/// `H` as a `HashFn`, for crates that only see the trait.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sha3Hasher;

impl HashFn for Sha3Hasher {
    fn h(&self, tag: &str, data: &[u8]) -> [u8; 32] {
        h(tag, data)
    }
}
