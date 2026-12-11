// SPDX-License-Identifier: Apache-2.0

//! One type per record of PROTO sections 4, 5, 9 and 14, with canonical encoding and the
//! signing preimages (the bytes that go into `H`; `hw-types` cannot hash).
//!
//! A preimage is the listed fields in order, encoded as `canon` encodes a struct:
//! fixed arrays raw, byte strings, strings and lists length-prefixed.

use crate::batch::Evidence;
use crate::canon::{CanonError, Decode, Encode, ListItem, Reader, Writer, to_bytes};
use crate::contract::Contract;
use crate::genesis::{Genesis, Genesis2};
use crate::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};

/// Implement `Encode`, `Decode` and `ListItem` for a struct from its field list.
macro_rules! record {
    ($(#[$m:meta])* pub struct $name:ident { $(pub $f:ident : $t:ty),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name { $(pub $f: $t),+ }

        impl Encode for $name {
            fn encode(&self, w: &mut Writer) {
                $(self.$f.encode(w);)+
            }
        }

        impl Decode for $name {
            fn decode(r: &mut Reader) -> Result<Self, CanonError> {
                Ok(Self { $($f: <$t as Decode>::decode(r)?),+ })
            }
        }

        impl ListItem for $name {}
    };
}

record! {
    /// PROTO 4.1.
    pub struct PartyRegistration {
        pub root_alg: u8,
        pub root_pk: Vec<u8>,
        pub label: String,
        pub self_sig: Vec<u8>,
    }
}

impl PartyRegistration {
    /// `root_alg || root_pk || label`, the input of the self signature.
    pub fn signing_preimage(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(self.root_alg).bytes(&self.root_pk).str(&self.label);
        w.finish()
    }
}

/// `u8(root_alg) || root_pk`, the input of `party_id`.
pub fn party_id_preimage(root_alg: u8, root_pk: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(root_alg).bytes(root_pk);
    w.finish()
}

/// `u8(alg) || pk`, the input of a single-use key commitment.
pub fn commit_preimage(alg: u8, pk: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(alg).bytes(pk);
    w.finish()
}

/// PROTO 4.2 lane kind. Variant indexes 0 (`Chain`) and 1 (`Static`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DelegationKind {
    Chain { alg: u8, c1: [u8; 32] },
    Static { alg: u8, pk: Vec<u8> },
}

impl Encode for DelegationKind {
    fn encode(&self, w: &mut Writer) {
        match self {
            DelegationKind::Chain { alg, c1 } => {
                w.variant(0).u8(*alg).array(c1);
            }
            DelegationKind::Static { alg, pk } => {
                w.variant(1).u8(*alg).bytes(pk);
            }
        }
    }
}

impl Decode for DelegationKind {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        match r.variant(2)? {
            0 => Ok(DelegationKind::Chain {
                alg: r.u8()?,
                c1: r.array()?,
            }),
            _ => Ok(DelegationKind::Static {
                alg: r.u8()?,
                pk: r.get()?,
            }),
        }
    }
}

record! {
    /// What a lane may do.
    pub struct Scope {
        pub templates: Vec<String>,
        pub max_amount: Option<u64>,
    }
}

record! {
    /// PROTO 4.2. A delegation is a lane.
    pub struct Delegation {
        pub party: PartyId,
        pub domain: DomainId,
        pub kind: DelegationKind,
        pub scope: Scope,
        pub not_before: u64,
        pub not_after: u64,
        pub max_uses: u64,
        pub supersedes: Option<DelegationId>,
        pub nonce: [u8; 16],
        pub root_sig: Vec<u8>,
    }
}

impl ListItem for DelegationKind {}

impl Delegation {
    /// Every field except `root_sig`: the signing input and, hashed, the `delegation_id`.
    pub fn signing_preimage(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.party.encode(&mut w);
        self.domain.encode(&mut w);
        self.kind.encode(&mut w);
        self.scope.encode(&mut w);
        w.u64(self.not_before)
            .u64(self.not_after)
            .u64(self.max_uses);
        w.option(&self.supersedes);
        w.array(&self.nonce);
        w.finish()
    }
}

record! {
    /// PROTO 4.3.
    pub struct Revocation {
        pub party: PartyId,
        pub delegation_id: DelegationId,
        pub root_sig: Vec<u8>,
    }
}

impl Revocation {
    /// `party || delegation_id`.
    pub fn signing_preimage(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.array(&self.party.0).array(&self.delegation_id.0);
        w.finish()
    }
}

/// PROTO 4.4. Variant indexes 0 to 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneStatus {
    Open,
    Closed,
    Revoked,
}

impl Encode for LaneStatus {
    fn encode(&self, w: &mut Writer) {
        w.variant(match self {
            LaneStatus::Open => 0,
            LaneStatus::Closed => 1,
            LaneStatus::Revoked => 2,
        });
    }
}

impl Decode for LaneStatus {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(match r.variant(3)? {
            0 => LaneStatus::Open,
            1 => LaneStatus::Closed,
            _ => LaneStatus::Revoked,
        })
    }
}

record! {
    /// PROTO 4.4. `open_commit` is meaningful for `Chain` lanes only.
    pub struct LaneState {
        pub status: LaneStatus,
        pub open_commit: [u8; 32],
        pub uses: u64,
    }
}

/// PROTO 5. Variant indexes 0 (`Create`) to 4 (`Reclaim`), in the order listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Create {
        template: String,
        args: Vec<u8>,
    },
    Exercise {
        contract_id: ContractId,
        choice: String,
        args: Vec<u8>,
    },
    /// PROTO 15.1.
    Unassign {
        contract_id: ContractId,
        target: DomainId,
        contract_digest: [u8; 32],
    },
    /// PROTO 15.2.
    Assign {
        contract: Contract,
        evidence: Box<Evidence>,
    },
    /// PROTO 15.3.
    Reclaim {
        evidence: Box<Evidence>,
    },
}

impl Encode for Command {
    fn encode(&self, w: &mut Writer) {
        match self {
            Command::Create { template, args } => {
                w.variant(0).str(template).bytes(args);
            }
            Command::Exercise {
                contract_id,
                choice,
                args,
            } => {
                w.variant(1).array(&contract_id.0).str(choice).bytes(args);
            }
            Command::Unassign {
                contract_id,
                target,
                contract_digest,
            } => {
                w.variant(2)
                    .array(&contract_id.0)
                    .array(&target.0)
                    .array(contract_digest);
            }
            Command::Assign { contract, evidence } => {
                w.variant(3).put(contract).put(evidence.as_ref());
            }
            Command::Reclaim { evidence } => {
                w.variant(4).put(evidence.as_ref());
            }
        }
    }
}

impl Decode for Command {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(match r.u8()? {
            0 => Command::Create {
                template: r.get()?,
                args: r.get()?,
            },
            1 => Command::Exercise {
                contract_id: r.get()?,
                choice: r.get()?,
                args: r.get()?,
            },
            2 => Command::Unassign {
                contract_id: r.get()?,
                target: r.get()?,
                contract_digest: r.array()?,
            },
            3 => Command::Assign {
                contract: r.get()?,
                evidence: Box::new(r.nested()?),
            },
            4 => Command::Reclaim {
                evidence: Box::new(r.nested()?),
            },
            _ => return Err(CanonError::UnknownVariant),
        })
    }
}

impl Command {
    /// The canonical Command, the input of `command_hash`.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

record! {
    /// PROTO 5.
    pub struct Authorization {
        pub party: PartyId,
        pub delegation_id: DelegationId,
        pub index: u64,
        pub pk: Vec<u8>,
        pub c_next: [u8; 32],
        pub sig: Vec<u8>,
    }
}

impl Authorization {
    /// `domain || submission_id || u64(max_sequencing_time) || command_hash || party
    /// || delegation_id || u64(index) || c_next`.
    pub fn signing_preimage(
        &self,
        domain: &DomainId,
        submission_id: &SubmissionId,
        max_sequencing_time: u64,
        command_hash: &[u8; 32],
    ) -> Vec<u8> {
        let mut w = Writer::new();
        w.array(&domain.0)
            .array(&submission_id.0)
            .u64(max_sequencing_time)
            .array(command_hash)
            .array(&self.party.0)
            .array(&self.delegation_id.0)
            .u64(self.index)
            .array(&self.c_next);
        w.finish()
    }
}

record! {
    /// PROTO 5.
    pub struct Submission {
        pub domain: DomainId,
        pub submission_id: SubmissionId,
        pub max_sequencing_time: u64,
        pub command: Command,
        pub authorizations: Vec<Authorization>,
    }
}

impl ListItem for Command {}

record! {
    /// One governance member's approval of a quantum day.
    pub struct Approval {
        pub member: u32,
        pub sig: Vec<u8>,
    }
}

record! {
    /// PROTO 9.
    pub struct QuantumDay {
        pub domain: DomainId,
        pub effective_record_time: u64,
        pub affected: Vec<u8>,
        pub nonce: [u8; 16],
        pub approvals: Vec<Approval>,
    }
}

impl QuantumDay {
    /// `domain || u64(effective_record_time) || affected || nonce`, the input each
    /// approval signs.
    pub fn signing_preimage(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.array(&self.domain.0)
            .u64(self.effective_record_time)
            .bytes(&self.affected)
            .array(&self.nonce);
        w.finish()
    }
}

/// PROTO 14.2: what a domain accepts from a linked peer. Variant indexes 0 and 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inbound {
    Any,
    PqOnly,
}

impl Inbound {
    /// The byte of the encoding and of the signing preimage.
    pub fn to_u8(self) -> u8 {
        match self {
            Inbound::Any => 0,
            Inbound::PqOnly => 1,
        }
    }
}

impl Encode for Inbound {
    fn encode(&self, w: &mut Writer) {
        w.variant(self.to_u8());
    }
}

impl Decode for Inbound {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        match r.u8()? {
            0 => Ok(Inbound::Any),
            1 => Ok(Inbound::PqOnly),
            _ => Err(CanonError::UnknownVariant),
        }
    }
}

record! {
    /// PROTO 14.2.
    pub struct DomainLink {
        pub domain: DomainId,
        pub peer_genesis: Genesis,
        pub inbound: Inbound,
        pub active: bool,
        pub nonce: [u8; 16],
        pub approvals: Vec<Approval>,
    }
}

impl DomainLink {
    /// `domain || peer_id || u8(inbound) || u8(active) || nonce`, the input each
    /// approval signs. `peer_id` is the hash of `peer_genesis`, which this crate
    /// cannot compute.
    pub fn signing_preimage(&self, peer_id: &DomainId) -> Vec<u8> {
        let mut w = Writer::new();
        w.array(&self.domain.0)
            .array(&peer_id.0)
            .u8(self.inbound.to_u8())
            .u8(u8::from(self.active))
            .array(&self.nonce);
        w.finish()
    }
}

record! {
    /// PROTO 14.2: the link record for a peer with a version-2 genesis. `DomainLink`
    /// stays as 0.3 wrote it; this is a separate, appended envelope variant.
    pub struct DomainLink2 {
        pub domain: DomainId,
        pub peer_genesis: Genesis2,
        pub inbound: Inbound,
        pub active: bool,
        pub nonce: [u8; 16],
        pub approvals: Vec<Approval>,
    }
}

impl DomainLink2 {
    /// The input each approval signs: the same layout as `DomainLink`, with `peer_id`
    /// the hash of the version-2 `peer_genesis`.
    pub fn signing_preimage(&self, peer_id: &DomainId) -> Vec<u8> {
        let mut w = Writer::new();
        w.array(&self.domain.0)
            .array(&peer_id.0)
            .u8(self.inbound.to_u8())
            .u8(u8::from(self.active))
            .array(&self.nonce);
        w.finish()
    }
}

/// What the ordering service orders. Variant indexes 0 to 6.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Envelope {
    PartyRegistration(PartyRegistration),
    Delegation(Delegation),
    Revocation(Revocation),
    Submission(Submission),
    QuantumDay(QuantumDay),
    DomainLink(DomainLink),
    DomainLink2(DomainLink2),
}

impl Encode for Envelope {
    fn encode(&self, w: &mut Writer) {
        match self {
            Envelope::PartyRegistration(x) => {
                w.variant(0).put(x);
            }
            Envelope::Delegation(x) => {
                w.variant(1).put(x);
            }
            Envelope::Revocation(x) => {
                w.variant(2).put(x);
            }
            Envelope::Submission(x) => {
                w.variant(3).put(x);
            }
            Envelope::QuantumDay(x) => {
                w.variant(4).put(x);
            }
            Envelope::DomainLink(x) => {
                w.variant(5).put(x);
            }
            Envelope::DomainLink2(x) => {
                w.variant(6).put(x);
            }
        }
    }
}

impl Decode for Envelope {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(match r.u8()? {
            0 => Envelope::PartyRegistration(r.get()?),
            1 => Envelope::Delegation(r.get()?),
            2 => Envelope::Revocation(r.get()?),
            3 => Envelope::Submission(r.get()?),
            4 => Envelope::QuantumDay(r.get()?),
            5 => Envelope::DomainLink(r.get()?),
            6 => Envelope::DomainLink2(r.get()?),
            _ => return Err(CanonError::UnknownVariant),
        })
    }
}

impl ListItem for Envelope {}
