// SPDX-License-Identifier: Apache-2.0

//! Algorithm identifiers: the 0-based rows of PROTO section 3.

use crate::canon::{CanonError, Decode, Encode, ListItem, Reader, Writer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum AlgId {
    SlhDsaSha2_128s = 0,
    MlDsa65 = 1,
    P256 = 2,
    Ed25519 = 3,
    MlDsa44 = 4,
    OrderingMlDsa65 = 5,
    GovernanceMlDsa65 = 6,
    HybridSeal = 7,
    FnDsa512 = 8,
}

impl AlgId {
    pub const ALL: [AlgId; 9] = [
        AlgId::SlhDsaSha2_128s,
        AlgId::MlDsa65,
        AlgId::P256,
        AlgId::Ed25519,
        AlgId::MlDsa44,
        AlgId::OrderingMlDsa65,
        AlgId::GovernanceMlDsa65,
        AlgId::HybridSeal,
        AlgId::FnDsa512,
    ];

    pub fn to_u8(self) -> u8 {
        self as u8
    }

    pub fn from_u8(v: u8) -> Option<AlgId> {
        AlgId::ALL.get(v as usize).copied()
    }

    /// The PROTO section 3 identifier. Roles that share a scheme (ordering,
    /// governance) carry the role as a prefix so every row has its own name.
    pub fn name(self) -> &'static str {
        match self {
            AlgId::SlhDsaSha2_128s => "slh-dsa-sha2-128s",
            AlgId::MlDsa65 => "ml-dsa-65",
            AlgId::P256 => "p256",
            AlgId::Ed25519 => "ed25519",
            AlgId::MlDsa44 => "ml-dsa-44",
            AlgId::OrderingMlDsa65 => "ordering-ml-dsa-65",
            AlgId::GovernanceMlDsa65 => "governance-ml-dsa-65",
            AlgId::HybridSeal => "x25519+ml-kem-768",
            AlgId::FnDsa512 => "fn-dsa-512",
        }
    }

    pub fn from_name(s: &str) -> Option<AlgId> {
        AlgId::ALL.iter().copied().find(|a| a.name() == s)
    }

    /// Classical means `p256` and `ed25519`.
    pub fn is_classical(self) -> bool {
        matches!(self, AlgId::P256 | AlgId::Ed25519)
    }

    /// A party root scheme.
    pub fn is_root(self) -> bool {
        matches!(self, AlgId::SlhDsaSha2_128s | AlgId::MlDsa65)
    }

    /// A chain lane scheme.
    pub fn is_chain_lane(self) -> bool {
        matches!(self, AlgId::P256 | AlgId::Ed25519)
    }
}

impl std::fmt::Display for AlgId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl Encode for AlgId {
    fn encode(&self, w: &mut Writer) {
        w.u8(self.to_u8());
    }
}

impl Decode for AlgId {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        AlgId::from_u8(r.u8()?).ok_or(CanonError::UnknownVariant)
    }
}

impl ListItem for AlgId {}
