// SPDX-License-Identifier: Apache-2.0

//! The hash function as a trait. `hw-types` has no hash implementation;
//! `hw-crypto` provides `H(tag, data) = SHA3-256(u32(len(tag)) || tag || data)`.

pub trait HashFn {
    fn h(&self, tag: &str, data: &[u8]) -> [u8; 32];
}
