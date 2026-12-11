// SPDX-License-Identifier: Apache-2.0

//! Party registration, delegation and revocation.

use crate::hashes::{delegation_id, party_id, party_reg_hash, revocation_hash};
use crate::quantum_day::retired_at;
use crate::state::{Lane, PartyRecord, State};
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_types::alg::{AlgId, Role};
use hw_types::records::{
    Delegation, DelegationKind, LaneState, LaneStatus, PartyRegistration, Revocation,
};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

/// The longest registration label, in bytes (PROTO 4.1).
const MAX_LABEL_BYTES: usize = 64;

pub fn apply_registration(
    state: &mut State,
    _record_time: u64,
    reg: &PartyRegistration,
) -> Outcome {
    if reg.label.len() > MAX_LABEL_BYTES {
        return Outcome::Rejected(Reject::Malformed);
    }
    let Some(scheme) = AlgId::from_u8(reg.root_alg)
        .filter(|a| state.params.accepts(Role::Root, *a))
        .and_then(root_scheme)
    else {
        return Outcome::Rejected(Reject::Algorithm);
    };
    if !scheme.verify(&reg.root_pk, &party_reg_hash(reg), &reg.self_sig) {
        return Outcome::Rejected(Reject::BadRootSignature);
    }
    let id = party_id(reg.root_alg, &reg.root_pk);
    if state.parties.contains_key(&id) {
        return Outcome::Rejected(Reject::Duplicate);
    }
    state.parties.insert(
        id,
        PartyRecord {
            root_alg: reg.root_alg,
            root_pk: reg.root_pk.clone(),
        },
    );
    Outcome::Accepted
}

pub fn apply_delegation(state: &mut State, record_time: u64, d: &Delegation) -> Outcome {
    let Some(party) = state.parties.get(&d.party) else {
        return Outcome::Rejected(Reject::UnknownParty);
    };
    if d.domain != state.domain {
        return Outcome::Rejected(Reject::WrongDomain);
    }
    if !delegation_alg_ok(state, d) {
        return Outcome::Rejected(Reject::Algorithm);
    }
    if !delegation_shape_ok(d) {
        return Outcome::Rejected(Reject::Malformed);
    }
    let id = delegation_id(d);
    let root_ok = AlgId::from_u8(party.root_alg)
        .and_then(root_scheme)
        .is_some_and(|s| s.verify(&party.root_pk, &id.0, &d.root_sig));
    if !root_ok {
        return Outcome::Rejected(Reject::BadRootSignature);
    }
    if let DelegationKind::Chain { alg, .. } = &d.kind
        && AlgId::from_u8(*alg).is_some_and(|a| retired_at(state, a, record_time))
    {
        return Outcome::Rejected(Reject::QuantumDay);
    }
    if state.lanes.contains_key(&id) {
        return Outcome::Rejected(Reject::Duplicate);
    }
    let open_commit = match &d.kind {
        DelegationKind::Chain { c1, .. } => *c1,
        DelegationKind::Static { .. } => [0u8; 32],
    };
    if let Some(old) = d.supersedes
        && let Some(lane) = state.lanes.get_mut(&old)
        && lane.delegation.party == d.party
    {
        lane.state.status = LaneStatus::Revoked;
    }
    state.lanes.insert(
        id,
        Lane {
            delegation: d.clone(),
            state: LaneState {
                status: LaneStatus::Open,
                open_commit,
                uses: 0,
            },
            seen: BTreeSet::new(),
        },
    );
    Outcome::Accepted
}

/// The delegation's `alg` is a row the genesis accepts for its kind (PROTO 4.2).
fn delegation_alg_ok(state: &State, d: &Delegation) -> bool {
    match &d.kind {
        DelegationKind::Chain { alg, .. } => {
            AlgId::from_u8(*alg).is_some_and(|a| state.params.accepts(Role::ChainLane, a))
        }
        DelegationKind::Static { alg, .. } => AlgId::from_u8(*alg).is_some_and(|a| {
            state.params.accepts(Role::StaticLane, a)
                || (state.rules.allow_classical_static && state.params.accepts(Role::ChainLane, a))
        }),
    }
}

fn delegation_shape_ok(d: &Delegation) -> bool {
    if d.not_before > d.not_after || d.max_uses < 1 {
        return false;
    }
    match &d.kind {
        DelegationKind::Chain { .. } => true,
        DelegationKind::Static { alg, pk } => AlgId::from_u8(*alg)
            .and_then(lane_scheme)
            .is_some_and(|s| s.pk_len() == pk.len()),
    }
}

pub fn apply_revocation(state: &mut State, _record_time: u64, r: &Revocation) -> Outcome {
    let Some(party) = state.parties.get(&r.party) else {
        return Outcome::Rejected(Reject::UnknownParty);
    };
    let owns = state
        .lanes
        .get(&r.delegation_id)
        .is_some_and(|l| l.delegation.party == r.party);
    if !owns {
        return Outcome::Rejected(Reject::UnknownDelegation);
    }
    let root_ok = AlgId::from_u8(party.root_alg)
        .and_then(root_scheme)
        .is_some_and(|s| s.verify(&party.root_pk, &revocation_hash(r), &r.root_sig));
    if !root_ok {
        return Outcome::Rejected(Reject::BadRootSignature);
    }
    if let Some(lane) = state.lanes.get_mut(&r.delegation_id) {
        lane.state.status = LaneStatus::Revoked;
    }
    Outcome::Accepted
}
