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
    MlDsa87 = 9,
    P384 = 10,
    StaticMlDsa65 = 11,
    StaticMlDsa87 = 12,
    OrderingMlDsa87 = 13,
    GovernanceMlDsa87 = 14,
    HybridSealP384 = 15,
}

/// What a row of PROTO section 3 is for. A name such as `ml-dsa-65` is in more than one
/// role, so a name is resolved in a role (`AlgId::by_role`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Root,
    ChainLane,
    StaticLane,
    Ordering,
    Governance,
    Seal,
    Baseline,
}

/// PROTO section 12, version 1: the party root rows a version-1 domain accepts.
pub const V1_ROOT_ALGS: [AlgId; 2] = [AlgId::SlhDsaSha2_128s, AlgId::MlDsa65];
/// PROTO section 12, version 1: the chain lane rows (the classical ones).
pub const V1_CHAIN_ALGS: [AlgId; 2] = [AlgId::P256, AlgId::Ed25519];
/// PROTO section 12, version 1: the static lane rows.
pub const V1_STATIC_ALGS: [AlgId; 1] = [AlgId::MlDsa44];
/// PROTO section 12, version 1: the ordering row.
pub const V1_ORDERING: AlgId = AlgId::OrderingMlDsa65;
/// PROTO section 12, version 1: the governance row.
pub const V1_GOVERNANCE: AlgId = AlgId::GovernanceMlDsa65;
/// PROTO section 12, version 1: the seal row.
pub const V1_SEAL: AlgId = AlgId::HybridSeal;
/// Length of the key encapsulation ciphertext of the version-1 seal row (`V1_SEAL`).
pub const V1_KEM_CT_LEN: usize = 1088;

impl AlgId {
    pub const ALL: [AlgId; 16] = [
        AlgId::SlhDsaSha2_128s,
        AlgId::MlDsa65,
        AlgId::P256,
        AlgId::Ed25519,
        AlgId::MlDsa44,
        AlgId::OrderingMlDsa65,
        AlgId::GovernanceMlDsa65,
        AlgId::HybridSeal,
        AlgId::FnDsa512,
        AlgId::MlDsa87,
        AlgId::P384,
        AlgId::StaticMlDsa65,
        AlgId::StaticMlDsa87,
        AlgId::OrderingMlDsa87,
        AlgId::GovernanceMlDsa87,
        AlgId::HybridSealP384,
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
            AlgId::MlDsa87 => "ml-dsa-87",
            AlgId::P384 => "p384",
            AlgId::StaticMlDsa65 => "ml-dsa-65",
            AlgId::StaticMlDsa87 => "ml-dsa-87",
            AlgId::OrderingMlDsa87 => "ordering-ml-dsa-87",
            AlgId::GovernanceMlDsa87 => "governance-ml-dsa-87",
            AlgId::HybridSealP384 => "p384+ml-kem-1024",
        }
    }

    /// The identifier as the PROTO section 3 table writes it, without the role prefix
    /// `name` adds for the ordering and governance rows.
    pub fn bare_name(self) -> &'static str {
        match self {
            AlgId::OrderingMlDsa65 | AlgId::GovernanceMlDsa65 => "ml-dsa-65",
            AlgId::OrderingMlDsa87 | AlgId::GovernanceMlDsa87 => "ml-dsa-87",
            other => other.name(),
        }
    }

    /// The first row in table order with this name. A name shared by several roles
    /// resolves to the earliest; use `by_role` to ask for a role.
    pub fn from_name(s: &str) -> Option<AlgId> {
        AlgId::ALL.iter().copied().find(|a| a.name() == s)
    }

    /// The role of this row.
    pub fn role(self) -> Role {
        match self {
            AlgId::SlhDsaSha2_128s | AlgId::MlDsa65 | AlgId::MlDsa87 => Role::Root,
            AlgId::P256 | AlgId::Ed25519 | AlgId::P384 => Role::ChainLane,
            AlgId::MlDsa44 | AlgId::StaticMlDsa65 | AlgId::StaticMlDsa87 => Role::StaticLane,
            AlgId::OrderingMlDsa65 | AlgId::OrderingMlDsa87 => Role::Ordering,
            AlgId::GovernanceMlDsa65 | AlgId::GovernanceMlDsa87 => Role::Governance,
            AlgId::HybridSeal | AlgId::HybridSealP384 => Role::Seal,
            AlgId::FnDsa512 => Role::Baseline,
        }
    }

    /// The row of `role` named `name`, written either as `name()` or as `bare_name()`.
    pub fn by_role(role: Role, name: &str) -> Option<AlgId> {
        AlgId::ALL
            .iter()
            .copied()
            .find(|a| a.role() == role && (a.name() == name || a.bare_name() == name))
    }

    /// Public key size of a signing row, from PROTO section 3.
    pub fn pk_len(self) -> Option<usize> {
        match self {
            AlgId::SlhDsaSha2_128s => Some(32),
            AlgId::MlDsa65
            | AlgId::StaticMlDsa65
            | AlgId::OrderingMlDsa65
            | AlgId::GovernanceMlDsa65 => Some(1952),
            AlgId::MlDsa87
            | AlgId::StaticMlDsa87
            | AlgId::OrderingMlDsa87
            | AlgId::GovernanceMlDsa87 => Some(2592),
            AlgId::P256 => Some(33),
            AlgId::Ed25519 => Some(32),
            AlgId::P384 => Some(49),
            AlgId::MlDsa44 => Some(1312),
            AlgId::FnDsa512 => Some(897),
            AlgId::HybridSeal | AlgId::HybridSealP384 => None,
        }
    }

    /// Signature size of a signing row, from PROTO section 3.
    pub fn sig_len(self) -> Option<usize> {
        match self {
            AlgId::SlhDsaSha2_128s => Some(7856),
            AlgId::MlDsa65
            | AlgId::StaticMlDsa65
            | AlgId::OrderingMlDsa65
            | AlgId::GovernanceMlDsa65 => Some(3309),
            AlgId::MlDsa87
            | AlgId::StaticMlDsa87
            | AlgId::OrderingMlDsa87
            | AlgId::GovernanceMlDsa87 => Some(4627),
            AlgId::P256 | AlgId::Ed25519 => Some(64),
            AlgId::P384 => Some(96),
            AlgId::MlDsa44 => Some(2420),
            AlgId::FnDsa512 => Some(666),
            AlgId::HybridSeal | AlgId::HybridSealP384 => None,
        }
    }

    /// Size of the classical public key of a seal row (PROTO section 11).
    pub fn classical_pk_len(self) -> Option<usize> {
        match self {
            AlgId::HybridSeal => Some(32),
            AlgId::HybridSealP384 => Some(49),
            _ => None,
        }
    }

    /// Size of the classical ephemeral value of a `Sealed` or `Sealed2`.
    pub fn classical_ephemeral_len(self) -> Option<usize> {
        self.classical_pk_len()
    }

    /// Size of the KEM public key of a seal row.
    pub fn kem_pk_len(self) -> Option<usize> {
        match self {
            AlgId::HybridSeal => Some(1184),
            AlgId::HybridSealP384 => Some(1568),
            _ => None,
        }
    }

    /// Size of the KEM ciphertext of a seal row.
    pub fn kem_ct_len(self) -> Option<usize> {
        match self {
            AlgId::HybridSeal => Some(1088),
            AlgId::HybridSealP384 => Some(1568),
            _ => None,
        }
    }

    /// Classical means `p256`, `ed25519` and `p384` (PROTO section 3).
    pub fn is_classical(self) -> bool {
        matches!(self, AlgId::P256 | AlgId::Ed25519 | AlgId::P384)
    }

    /// True only for the hash-based root row, whose signatures cost about 160 ms.
    pub fn is_slow_to_sign(self) -> bool {
        matches!(self, AlgId::SlhDsaSha2_128s)
    }

    /// A party root scheme.
    pub fn is_root(self) -> bool {
        self.role() == Role::Root
    }

    /// A chain lane scheme.
    pub fn is_chain_lane(self) -> bool {
        self.role() == Role::ChainLane
    }
}

/// A named choice of one row per role (PROTO section 3). A convenience of configuration;
/// it does not appear on the ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Profile {
    Default,
    Cnsa,
}

impl Profile {
    pub const ALL: [Profile; 2] = [Profile::Default, Profile::Cnsa];

    pub fn name(self) -> &'static str {
        match self {
            Profile::Default => "default",
            Profile::Cnsa => "cnsa",
        }
    }

    pub fn from_name(s: &str) -> Option<Profile> {
        Profile::ALL.iter().copied().find(|p| p.name() == s)
    }

    /// The row the profile chooses for `role`. The baseline role has one row and no choice.
    pub fn row(self, role: Role) -> AlgId {
        match (self, role) {
            (_, Role::Baseline) => AlgId::FnDsa512,
            (Profile::Default, Role::Root) => AlgId::SlhDsaSha2_128s,
            (Profile::Default, Role::ChainLane) => AlgId::P256,
            (Profile::Default, Role::StaticLane) => AlgId::MlDsa44,
            (Profile::Default, Role::Ordering) => AlgId::OrderingMlDsa65,
            (Profile::Default, Role::Governance) => AlgId::GovernanceMlDsa65,
            (Profile::Default, Role::Seal) => AlgId::HybridSeal,
            (Profile::Cnsa, Role::Root) => AlgId::MlDsa87,
            (Profile::Cnsa, Role::ChainLane) => AlgId::P384,
            (Profile::Cnsa, Role::StaticLane) => AlgId::StaticMlDsa87,
            (Profile::Cnsa, Role::Ordering) => AlgId::OrderingMlDsa87,
            (Profile::Cnsa, Role::Governance) => AlgId::GovernanceMlDsa87,
            (Profile::Cnsa, Role::Seal) => AlgId::HybridSealP384,
        }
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
