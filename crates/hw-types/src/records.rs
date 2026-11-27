// SPDX-License-Identifier: Apache-2.0

//! One type per record of PROTO sections 4, 5 and 9, with canonical encoding and the
//! signing preimages (the bytes that go into `H`; `hw-types` cannot hash).
//!
//! A preimage is the listed fields in order, encoded as `canon` encodes a struct:
//! fixed arrays raw, byte strings, strings and lists length-prefixed.

use crate::canon::{CanonError, Decode, Encode, ListItem, Reader, Writer, to_bytes};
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

/// PROTO 5. Variant indexes 0 (`Create`) and 1 (`Exercise`).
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
        }
    }
}

impl Decode for Command {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        match r.variant(2)? {
            0 => Ok(Command::Create {
                template: r.get()?,
                args: r.get()?,
            }),
            _ => Ok(Command::Exercise {
                contract_id: r.get()?,
                choice: r.get()?,
                args: r.get()?,
            }),
        }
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

/// What the ordering service orders. Variant indexes 0 to 4.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Envelope {
    PartyRegistration(PartyRegistration),
    Delegation(Delegation),
    Revocation(Revocation),
    Submission(Submission),
    QuantumDay(QuantumDay),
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
        }
    }
}

impl Decode for Envelope {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(match r.variant(5)? {
            0 => Envelope::PartyRegistration(r.get()?),
            1 => Envelope::Delegation(r.get()?),
            2 => Envelope::Revocation(r.get()?),
            3 => Envelope::Submission(r.get()?),
            _ => Envelope::QuantumDay(r.get()?),
        })
    }
}

impl ListItem for Envelope {}
