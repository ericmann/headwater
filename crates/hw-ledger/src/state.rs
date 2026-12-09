// SPDX-License-Identifier: Apache-2.0

//! The ledger state and its construction from genesis and configuration.

use crate::hashes::{domain_id, genesis_id};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::{DomainGenesis, DomainParams, Genesis, ParamsError};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{Delegation, Inbound, LaneState};
use std::collections::{BTreeMap, BTreeSet};

/// Values copied from `Config` and `Genesis` once, so no rule needs a literal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub max_record_bytes: u32,
    pub max_authorizations: u32,
    pub governance_threshold: u32,
    pub min_notice_ms: u64,
    pub allow_classical_static: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyRecord {
    pub root_alg: u8,
    pub root_pk: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lane {
    pub delegation: Delegation,
    pub state: LaneState,
    pub seen: BTreeSet<SubmissionId>,
}

/// PROTO 14.2: what this domain holds about one peer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkState {
    /// The peer's ordering key, kept when the peer is unlinked.
    pub ordering_pk: Vec<u8>,
    /// The algorithm the peer's attestations are made under (D14): the row its genesis
    /// names; the version-1 ordering row for a `DomainLink`, which 0.3 wrote.
    pub ordering_alg: AlgId,
    pub inbound: Inbound,
    pub active: bool,
    /// The nonces of every accepted record for this peer.
    pub used_nonces: BTreeSet<[u8; 16]>,
}

/// PROTO 15: how a target decided one reassignment. It never changes (PROTO 15.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InboundDecision {
    Assigned,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub domain: DomainId,
    /// What the genesis decides: the algorithms the domain accepts and its keys.
    pub params: DomainParams,
    pub rules: Rules,
    pub governance: Vec<Vec<u8>>,
    pub parties: BTreeMap<PartyId, PartyRecord>,
    pub lanes: BTreeMap<DelegationId, Lane>,
    pub contracts: BTreeMap<ContractId, Contract>,
    /// The retirement time of each classical algorithm the domain has scheduled (PROTO 9).
    /// Not part of `state_digest`.
    pub retirement: BTreeMap<AlgId, u64>,
    /// Link state by peer domain (PROTO 14.2). Not part of `state_digest`.
    pub links: BTreeMap<DomainId, LinkState>,
    /// Contracts unassigned from here (PROTO 15). Not part of `state_digest`.
    pub outbound: BTreeMap<ReassignmentId, Contract>,
    /// Reassignments decided here (PROTO 15). Not part of `state_digest`.
    pub inbound: BTreeMap<ReassignmentId, InboundDecision>,
}

/// The state of a domain with a version-1 genesis.
pub fn genesis_state(genesis: &Genesis, config: &Config) -> State {
    genesis_state_params(domain_id(genesis), &DomainParams::from(genesis), config)
}

/// The state of a domain with a genesis of either version.
pub fn genesis_state_of(genesis: &DomainGenesis, config: &Config) -> Result<State, ParamsError> {
    Ok(genesis_state_params(
        genesis_id(genesis),
        &genesis.params()?,
        config,
    ))
}

/// The state of a domain from what its genesis decides. `domain` is the genesis's
/// identifier, which the parameters do not carry.
pub fn genesis_state_params(domain: DomainId, params: &DomainParams, config: &Config) -> State {
    State {
        domain,
        params: params.clone(),
        rules: Rules {
            max_record_bytes: config.limits.max_record_bytes,
            max_authorizations: config.limits.max_authorizations,
            governance_threshold: params.threshold,
            min_notice_ms: config.quantum_day.min_notice_ms,
            allow_classical_static: config.bench.allow_classical_static,
        },
        governance: params.governance.clone(),
        parties: BTreeMap::new(),
        lanes: BTreeMap::new(),
        contracts: BTreeMap::new(),
        retirement: BTreeMap::new(),
        links: BTreeMap::new(),
        outbound: BTreeMap::new(),
        inbound: BTreeMap::new(),
    }
}
