// SPDX-License-Identifier: Apache-2.0

//! PROTO 11 (`Sealed`) and PROTO 12 (`Genesis`).

use crate::canon::to_bytes;

/// PROTO 12. `domain_id = H("hw/domain/v1", canonical Genesis)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Genesis {
    pub domain_label: String,
    pub ordering_alg: u8,
    pub ordering_pk: Vec<u8>,
    pub seal_x25519_pk: [u8; 32],
    pub seal_mlkem_pk: Vec<u8>,
    /// ML-DSA-65 public keys; the index is the member number.
    pub governance: Vec<Vec<u8>>,
    pub threshold: u32,
    pub created_at: u64,
}

codec!(Genesis {
    domain_label: String,
    ordering_alg: u8,
    ordering_pk: Vec<u8>,
    seal_x25519_pk: [u8; 32],
    seal_mlkem_pk: Vec<u8>,
    governance: Vec<Vec<u8>>,
    threshold: u32,
    created_at: u64,
});

impl Genesis {
    /// The canonical `Genesis`: the input of `domain_id`.
    pub fn domain_preimage(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

/// Length of an ML-KEM-768 ciphertext.
pub const MLKEM_CT_LEN: usize = 1088;

/// PROTO 11.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sealed {
    pub x25519_ephemeral: [u8; 32],
    pub mlkem_ct: [u8; MLKEM_CT_LEN],
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
}

codec!(Sealed {
    x25519_ephemeral: [u8; 32],
    mlkem_ct: [u8; MLKEM_CT_LEN],
    nonce: [u8; 12],
    ciphertext: Vec<u8>,
});

/// PROTO 11, version 2: the form for a domain whose genesis names a `seal_alg`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sealed2 {
    pub alg: u8,
    pub classical_ephemeral: Vec<u8>,
    pub kem_ct: Vec<u8>,
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
}

codec!(Sealed2 {
    alg: u8,
    classical_ephemeral: Vec<u8>,
    kem_ct: Vec<u8>,
    nonce: [u8; 12],
    ciphertext: Vec<u8>,
});
