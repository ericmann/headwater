// SPDX-License-Identifier: Apache-2.0

//! PROTO 11 (`Sealed`) and PROTO 12 (`Genesis`).

use crate::alg::{self, AlgId, Role};
use crate::canon::{CanonError, Decode, Encode, Reader, Writer, to_bytes};

/// PROTO 12. `domain_id = H("hw/domain/v1", canonical Genesis)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Genesis {
    pub domain_label: String,
    pub ordering_alg: u8,
    pub ordering_pk: Vec<u8>,
    pub seal_classical_pk: [u8; 32],
    pub seal_kem_pk: Vec<u8>,
    /// Governance public keys; the index is the member number.
    pub governance: Vec<Vec<u8>>,
    pub threshold: u32,
    pub created_at: u64,
}

codec!(Genesis {
    domain_label: String,
    ordering_alg: u8,
    ordering_pk: Vec<u8>,
    seal_classical_pk: [u8; 32],
    seal_kem_pk: Vec<u8>,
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

pub use crate::alg::V1_KEM_CT_LEN;

/// PROTO 11.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sealed {
    pub classical_ephemeral: [u8; 32],
    pub kem_ct: [u8; V1_KEM_CT_LEN],
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
}

codec!(Sealed {
    classical_ephemeral: [u8; 32],
    kem_ct: [u8; V1_KEM_CT_LEN],
    nonce: [u8; 12],
    ciphertext: Vec<u8>,
});

/// How a body submitted to an ordering service is wrapped (PROTO 11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealedForm {
    /// A canonical envelope.
    Plain,
    /// A version-1 `Sealed`.
    Sealed,
    /// A version-2 `Sealed2`.
    Sealed2,
}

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

/// PROTO 12, version 2: a genesis that states its algorithm choices. The three
/// algorithm lists are `list<u8>`, strictly ascending; a list that is not never decodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Genesis2 {
    pub domain_label: String,
    pub ordering_alg: u8,
    pub ordering_pk: Vec<u8>,
    pub seal_alg: u8,
    pub seal_classical_pk: Vec<u8>,
    pub seal_kem_pk: Vec<u8>,
    pub governance_alg: u8,
    pub governance: Vec<Vec<u8>>,
    pub threshold: u32,
    pub root_algs: Vec<u8>,
    pub chain_algs: Vec<u8>,
    pub static_algs: Vec<u8>,
    pub created_at: u64,
}

impl Encode for Genesis2 {
    fn encode(&self, w: &mut Writer) {
        w.put(&self.domain_label)
            .put(&self.ordering_alg)
            .put(&self.ordering_pk)
            .put(&self.seal_alg)
            .put(&self.seal_classical_pk)
            .put(&self.seal_kem_pk)
            .put(&self.governance_alg)
            .put(&self.governance)
            .put(&self.threshold)
            .put(&self.root_algs)
            .put(&self.chain_algs)
            .put(&self.static_algs)
            .put(&self.created_at);
    }
}

impl Decode for Genesis2 {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(Genesis2 {
            domain_label: r.get()?,
            ordering_alg: r.get()?,
            ordering_pk: r.get()?,
            seal_alg: r.get()?,
            seal_classical_pk: r.get()?,
            seal_kem_pk: r.get()?,
            governance_alg: r.get()?,
            governance: r.get()?,
            threshold: r.get()?,
            root_algs: r.ascending_u8_list()?,
            chain_algs: r.ascending_u8_list()?,
            static_algs: r.ascending_u8_list()?,
            created_at: r.get()?,
        })
    }
}

impl crate::canon::ListItem for Genesis2 {}

impl Genesis2 {
    /// The canonical `Genesis2`: the input of `domain_id_v2`.
    pub fn domain_preimage(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

/// Why a `Genesis2` does not name a usable set of algorithms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamsError {
    /// The field holds an identifier that is no row of PROTO section 3.
    UnknownAlg(&'static str),
    /// The field holds a row of another role.
    WrongRole(&'static str),
    /// The list must not be empty.
    Empty(&'static str),
}

impl std::fmt::Display for ParamsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParamsError::UnknownAlg(x) => write!(f, "{x} names no algorithm"),
            ParamsError::WrongRole(x) => write!(f, "{x} names an algorithm of another role"),
            ParamsError::Empty(x) => write!(f, "{x} is empty"),
        }
    }
}

impl std::error::Error for ParamsError {}

/// What a domain's genesis decides, for either genesis version: the view the ledger reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainParams {
    pub version: u8,
    pub domain_label: String,
    pub ordering_alg: AlgId,
    pub ordering_pk: Vec<u8>,
    pub governance_alg: AlgId,
    pub governance: Vec<Vec<u8>>,
    pub threshold: u32,
    pub seal_alg: AlgId,
    pub seal_classical_pk: Vec<u8>,
    pub seal_kem_pk: Vec<u8>,
    pub root_algs: Vec<AlgId>,
    pub chain_algs: Vec<AlgId>,
    pub static_algs: Vec<AlgId>,
    pub created_at: u64,
}

impl From<&Genesis> for DomainParams {
    /// A version-1 genesis accepts the `alg::V1_*` sets whatever its `ordering_alg` byte says.
    fn from(g: &Genesis) -> Self {
        DomainParams {
            version: 1,
            domain_label: g.domain_label.clone(),
            ordering_alg: alg::V1_ORDERING,
            ordering_pk: g.ordering_pk.clone(),
            governance_alg: alg::V1_GOVERNANCE,
            governance: g.governance.clone(),
            threshold: g.threshold,
            seal_alg: alg::V1_SEAL,
            seal_classical_pk: g.seal_classical_pk.to_vec(),
            seal_kem_pk: g.seal_kem_pk.clone(),
            root_algs: alg::V1_ROOT_ALGS.to_vec(),
            chain_algs: alg::V1_CHAIN_ALGS.to_vec(),
            static_algs: alg::V1_STATIC_ALGS.to_vec(),
            created_at: g.created_at,
        }
    }
}

fn row_of(field: &'static str, id: u8, role: Role) -> Result<AlgId, ParamsError> {
    let a = AlgId::from_u8(id).ok_or(ParamsError::UnknownAlg(field))?;
    if a.role() == role {
        Ok(a)
    } else {
        Err(ParamsError::WrongRole(field))
    }
}

fn rows_of(field: &'static str, ids: &[u8], role: Role) -> Result<Vec<AlgId>, ParamsError> {
    ids.iter().map(|id| row_of(field, *id, role)).collect()
}

impl TryFrom<&Genesis2> for DomainParams {
    type Error = ParamsError;

    fn try_from(g: &Genesis2) -> Result<Self, ParamsError> {
        let root_algs = rows_of("root_algs", &g.root_algs, Role::Root)?;
        let chain_algs = rows_of("chain_algs", &g.chain_algs, Role::ChainLane)?;
        let static_algs = rows_of("static_algs", &g.static_algs, Role::StaticLane)?;
        if root_algs.is_empty() {
            return Err(ParamsError::Empty("root_algs"));
        }
        if static_algs.is_empty() {
            return Err(ParamsError::Empty("static_algs"));
        }
        Ok(DomainParams {
            version: 2,
            domain_label: g.domain_label.clone(),
            ordering_alg: row_of("ordering_alg", g.ordering_alg, Role::Ordering)?,
            ordering_pk: g.ordering_pk.clone(),
            governance_alg: row_of("governance_alg", g.governance_alg, Role::Governance)?,
            governance: g.governance.clone(),
            threshold: g.threshold,
            seal_alg: row_of("seal_alg", g.seal_alg, Role::Seal)?,
            seal_classical_pk: g.seal_classical_pk.clone(),
            seal_kem_pk: g.seal_kem_pk.clone(),
            root_algs,
            chain_algs,
            static_algs,
            created_at: g.created_at,
        })
    }
}

impl DomainParams {
    /// Whether the domain accepts `alg` in `role`: a member of the role's list, or the
    /// domain's one ordering, governance or sealing row.
    pub fn accepts(&self, role: Role, alg: AlgId) -> bool {
        match role {
            Role::Root => self.root_algs.contains(&alg),
            Role::ChainLane => self.chain_algs.contains(&alg),
            Role::StaticLane => self.static_algs.contains(&alg),
            Role::Ordering => self.ordering_alg == alg,
            Role::Governance => self.governance_alg == alg,
            Role::Seal => self.seal_alg == alg,
            Role::Baseline => false,
        }
    }

    /// The accepted `Chain` algorithms that are classical: what a quantum day retires.
    pub fn classical_algs(&self) -> Vec<AlgId> {
        self.chain_algs
            .iter()
            .copied()
            .filter(|a| a.is_classical())
            .collect()
    }
}

/// A genesis of either version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DomainGenesis {
    V1(Genesis),
    V2(Genesis2),
}

impl From<Genesis> for DomainGenesis {
    fn from(g: Genesis) -> Self {
        DomainGenesis::V1(g)
    }
}

impl From<Genesis2> for DomainGenesis {
    fn from(g: Genesis2) -> Self {
        DomainGenesis::V2(g)
    }
}

impl DomainGenesis {
    /// The version-1 genesis, when this is one.
    pub fn v1(&self) -> Option<&Genesis> {
        match self {
            DomainGenesis::V1(g) => Some(g),
            DomainGenesis::V2(_) => None,
        }
    }

    /// The version-2 genesis, when this is one.
    pub fn v2(&self) -> Option<&Genesis2> {
        match self {
            DomainGenesis::V1(_) => None,
            DomainGenesis::V2(g) => Some(g),
        }
    }

    /// The canonical bytes of the genesis, which never carry the version (D11).
    pub fn canonical_bytes(&self) -> Vec<u8> {
        match self {
            DomainGenesis::V1(g) => g.domain_preimage(),
            DomainGenesis::V2(g) => g.domain_preimage(),
        }
    }

    pub fn version(&self) -> u8 {
        match self {
            DomainGenesis::V1(_) => 1,
            DomainGenesis::V2(_) => 2,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            DomainGenesis::V1(g) => &g.domain_label,
            DomainGenesis::V2(g) => &g.domain_label,
        }
    }

    pub fn ordering_pk(&self) -> &[u8] {
        match self {
            DomainGenesis::V1(g) => &g.ordering_pk,
            DomainGenesis::V2(g) => &g.ordering_pk,
        }
    }

    pub fn params(&self) -> Result<DomainParams, ParamsError> {
        match self {
            DomainGenesis::V1(g) => Ok(DomainParams::from(g)),
            DomainGenesis::V2(g) => DomainParams::try_from(g),
        }
    }
}
