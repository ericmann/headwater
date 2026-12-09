// SPDX-License-Identifier: Apache-2.0

//! Every protocol hash: a tag from `hw_types::tags` over a preimage from `hw-types`.

use hw_crypto::hash::h;
use hw_types::batch::{BatchHeader, Entry};
use hw_types::canon::{Writer, to_bytes};
use hw_types::contract::Contract;
use hw_types::genesis::{DomainGenesis, Genesis, Genesis2};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{
    Authorization, Command, Delegation, DomainLink, DomainLink2, PartyRegistration, QuantumDay,
    Revocation, party_id_preimage,
};
use hw_types::tags;

pub fn party_id(root_alg: u8, root_pk: &[u8]) -> PartyId {
    PartyId(h(tags::PARTY_ID, &party_id_preimage(root_alg, root_pk)))
}

pub fn domain_id(genesis: &Genesis) -> DomainId {
    DomainId(h(tags::DOMAIN, &genesis.domain_preimage()))
}

/// `H("hw/domain/v2", canonical Genesis2)`.
pub fn domain_id_v2(genesis: &Genesis2) -> DomainId {
    DomainId(h(tags::DOMAIN_V2, &genesis.domain_preimage()))
}

/// The domain identifier of a genesis of either version.
pub fn genesis_id(genesis: &DomainGenesis) -> DomainId {
    match genesis {
        DomainGenesis::V1(g) => domain_id(g),
        DomainGenesis::V2(g) => domain_id_v2(g),
    }
}

/// Also the value the root signs.
pub fn delegation_id(d: &Delegation) -> DelegationId {
    DelegationId(delegation_hash(d))
}

pub fn delegation_hash(d: &Delegation) -> [u8; 32] {
    h(tags::DELEGATION, &d.signing_preimage())
}

pub fn party_reg_hash(r: &PartyRegistration) -> [u8; 32] {
    h(tags::PARTY_REG, &r.signing_preimage())
}

pub fn revocation_hash(r: &Revocation) -> [u8; 32] {
    h(tags::REVOCATION, &r.signing_preimage())
}

pub fn command_hash(c: &Command) -> [u8; 32] {
    h(tags::COMMAND, &c.canonical_bytes())
}

pub fn tx_hash(
    auth: &Authorization,
    domain: &DomainId,
    submission_id: &SubmissionId,
    max_sequencing_time: u64,
    command_hash: &[u8; 32],
) -> [u8; 32] {
    h(
        tags::TX,
        &auth.signing_preimage(domain, submission_id, max_sequencing_time, command_hash),
    )
}

pub fn quantum_day_hash(q: &QuantumDay) -> [u8; 32] {
    h(tags::QUANTUM_DAY, &q.signing_preimage())
}

pub fn batch_hash(header: &BatchHeader) -> [u8; 32] {
    h(tags::BATCH, &header.canonical_bytes())
}

pub fn contract_id(submission_id: &SubmissionId, create_index: u32) -> ContractId {
    let mut w = Writer::new();
    w.array(&submission_id.0).u32(create_index);
    ContractId(h(tags::CONTRACT_ID, &w.finish()))
}

pub fn leaf_hash(entry: &Entry) -> [u8; 32] {
    h(tags::LEAF, &entry.canonical_bytes())
}

pub fn node_hash(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut w = Writer::new();
    w.array(left).array(right);
    h(tags::NODE, &w.finish())
}

/// PROTO 14.2: what each approval of a link record signs. The peer's id is derived from
/// the genesis the record carries.
pub fn domain_link_hash(l: &DomainLink) -> [u8; 32] {
    h(
        tags::DOMAIN_LINK,
        &l.signing_preimage(&domain_id(&l.peer_genesis)),
    )
}

/// PROTO 14.2: what each approval of a `DomainLink2` signs, under the same tag as a
/// `DomainLink`; the peer's id is the version-2 id of the genesis the record carries.
pub fn domain_link2_hash(l: &DomainLink2) -> [u8; 32] {
    h(
        tags::DOMAIN_LINK,
        &l.signing_preimage(&domain_id_v2(&l.peer_genesis)),
    )
}

/// PROTO 15: the digest an `Unassign` carries.
pub fn contract_digest(contract: &Contract) -> [u8; 32] {
    h(tags::CONTRACT, &to_bytes(contract))
}

/// PROTO 15: `H(S || T || contract_id || u64(t_u))`, with `t_u` the record time the
/// source gave the accepted `Unassign`. It is bytes here and is compared with nothing.
pub fn reassignment_id(
    source: &DomainId,
    target: &DomainId,
    contract_id: &ContractId,
    t_u: u64,
) -> ReassignmentId {
    let mut w = Writer::new();
    w.array(&source.0)
        .array(&target.0)
        .array(&contract_id.0)
        .u64(t_u);
    ReassignmentId(h(tags::REASSIGN_ID, &w.finish()))
}
