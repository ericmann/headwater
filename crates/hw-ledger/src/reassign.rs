// SPDX-License-Identifier: Apache-2.0

//! Reassignment (PROTO 15): a contract leaves one domain and arrives on another. No
//! record time of another domain is compared with anything here; one is only ever
//! hashed into a `reassignment_id` (PROTO 7).

use crate::evidence::verify_evidence;
use crate::hashes::{contract_digest, reassignment_id};
use crate::quantum_day::{quantum_day_effective, retired_at};
use crate::state::{InboundDecision, State};
use hw_contracts::Registry;
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, DomainId, PartyId, ReassignmentId};
use hw_types::records::{Authorization, Command, DelegationKind, Envelope, Inbound, Submission};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

/// The template and amount rule 12 checks for a reassignment command: those of the
/// contract being moved. `None` when there is none to be found, which interpretation
/// then reports.
pub fn scope_of(state: &State, command: &Command) -> Option<(String, Option<u64>)> {
    let contract = match command {
        Command::Unassign { contract_id, .. } => state.contracts.get(contract_id)?,
        Command::Assign { contract, .. } => contract,
        Command::Reclaim { evidence } => state.outbound.get(&reclaimed_id(evidence)?)?,
        Command::Create { .. } | Command::Exercise { .. } => return None,
    };
    let template = Registry::builtin().get(&contract.template)?;
    let amount = template.amount(&contract.args).ok()?;
    Some((contract.template.clone(), amount))
}

/// The reassignment a `Reclaim`'s evidence names: its entry is an `Assign` on the
/// target, which carries the evidence of the `Unassign` on the source.
fn reclaimed_id(evidence: &Evidence) -> Option<ReassignmentId> {
    let Envelope::Submission(assign) = &evidence.entry.envelope else {
        return None;
    };
    let Command::Assign {
        contract,
        evidence: unassign,
    } = &assign.command
    else {
        return None;
    };
    Some(reassignment_id(
        &unassign.header.domain,
        &evidence.header.domain,
        &contract.id,
        unassign.entry.record_time,
    ))
}

/// Interpret one of the three reassignment commands with `authority` as the authority
/// set.
pub fn interpret(
    state: &mut State,
    record_time: u64,
    submission: &Submission,
    authority: &BTreeSet<PartyId>,
) -> Result<(), Reject> {
    match &submission.command {
        Command::Unassign {
            contract_id,
            target,
            contract_digest,
        } => unassign(
            state,
            record_time,
            contract_id,
            target,
            contract_digest,
            authority,
        ),
        Command::Assign { contract, evidence } => assign(
            state,
            record_time,
            contract,
            evidence,
            &submission.authorizations,
            authority,
        ),
        Command::Reclaim { evidence } => reclaim(state, evidence, authority),
        Command::Create { .. } | Command::Exercise { .. } => Err(Reject::Malformed),
    }
}

/// The parties who may move `contract`, by its template.
fn reassigners(contract: &Contract) -> Result<BTreeSet<PartyId>, Reject> {
    Registry::builtin()
        .get(&contract.template)
        .ok_or(Reject::UnknownTemplate)?
        .reassigners(&contract.args)
}

/// PROTO 15.1, steps 1 to 4 in order.
fn unassign(
    state: &mut State,
    record_time: u64,
    contract_id: &ContractId,
    target: &DomainId,
    digest: &[u8; 32],
    authority: &BTreeSet<PartyId>,
) -> Result<(), Reject> {
    let contract = state
        .contracts
        .get(contract_id)
        .ok_or(Reject::ContractNotActive)?;
    if *target == state.domain || contract_digest(contract) != *digest {
        return Err(Reject::BadArgs);
    }
    if !state.links.get(target).is_some_and(|l| l.active) {
        return Err(Reject::UnknownDomain);
    }
    let required = reassigners(contract)?;
    if required.is_empty() {
        return Err(Reject::NotReassignable);
    }
    if !required.is_subset(authority) {
        return Err(Reject::Authorization);
    }
    let id = reassignment_id(&state.domain, target, contract_id, record_time);
    if let Some(contract) = state.contracts.remove(contract_id) {
        state.outbound.insert(id, contract);
    }
    Ok(())
}

/// Whether `authority` holds a signatory or an observer of `contract`.
fn stakeholder_in(contract: &Contract, authority: &BTreeSet<PartyId>) -> bool {
    authority
        .iter()
        .any(|p| contract.signatories.contains(p) || contract.observers.contains(p))
}

/// PROTO 15.2 step 2: the evidence proves the source accepted an `Unassign` of exactly
/// this contract towards this domain. Returns the source submission.
fn proven_unassign<'a>(
    state: &State,
    contract: &Contract,
    evidence: &'a Evidence,
    ordering_alg: AlgId,
    ordering_pk: &[u8],
) -> Option<&'a Submission> {
    verify_evidence(evidence, ordering_alg, ordering_pk).ok()?;
    if evidence.entry.outcome() != Some(Outcome::Accepted) {
        return None;
    }
    let Envelope::Submission(source) = &evidence.entry.envelope else {
        return None;
    };
    let Command::Unassign {
        contract_id,
        target,
        contract_digest: digest,
    } = &source.command
    else {
        return None;
    };
    let matches = *target == state.domain
        && *contract_id == contract.id
        && *digest == contract_digest(contract);
    matches.then_some(source)
}

/// An authorization of this domain's own submission that a post-quantum gate lets
/// through: made on a `Static` lane (empty `pk`) of a post-quantum algorithm. A
/// classical `Static` lane exists only under `bench.allow_classical_static`.
fn post_quantum_here(state: &State, a: &Authorization) -> bool {
    a.pk.is_empty()
        && state.lanes.get(&a.delegation_id).is_some_and(|lane| {
            let alg = match &lane.delegation.kind {
                DelegationKind::Chain { alg, .. } | DelegationKind::Static { alg, .. } => *alg,
            };
            AlgId::from_u8(alg).is_some_and(|alg| !alg.is_classical())
        })
}

/// Whether the lane an authorization names is of an algorithm retired at `t`.
fn lane_retired(state: &State, a: &Authorization, t: u64) -> bool {
    state.lanes.get(&a.delegation_id).is_some_and(|lane| {
        let alg = match &lane.delegation.kind {
            DelegationKind::Chain { alg, .. } | DelegationKind::Static { alg, .. } => *alg,
        };
        AlgId::from_u8(alg).is_some_and(|alg| retired_at(state, alg, t))
    })
}

/// PROTO 15.2, steps 1 to 7 in order. Evidence is verified here, with the function
/// `hw evidence verify` calls; nothing is trusted because somebody else checked it.
fn assign(
    state: &mut State,
    record_time: u64,
    contract: &Contract,
    evidence: &Evidence,
    authorizations: &[Authorization],
    authority: &BTreeSet<PartyId>,
) -> Result<(), Reject> {
    let source_domain = evidence.header.domain;
    let link = state
        .links
        .get(&source_domain)
        .filter(|l| l.active)
        .ok_or(Reject::UnknownDomain)?;
    let inbound = link.inbound;
    let source = proven_unassign(
        state,
        contract,
        evidence,
        link.ordering_alg,
        &link.ordering_pk,
    )
    .ok_or(Reject::BadEvidence)?;
    if Registry::builtin().get(&contract.template).is_none() {
        return Err(Reject::UnknownTemplate);
    }
    let id = reassignment_id(
        &source_domain,
        &state.domain,
        &contract.id,
        evidence.entry.record_time,
    );
    if state.inbound.contains_key(&id) {
        return Err(Reject::Replay);
    }
    let registered = contract
        .signatories
        .iter()
        .chain(&contract.observers)
        .all(|p| state.parties.contains_key(p));
    if !registered {
        return Err(Reject::UnknownParty);
    }
    if !stakeholder_in(contract, authority) {
        return Err(Reject::Authorization);
    }
    // PROTO 15.2 step 6, and D2: also when an authorization of this `Assign` is on a lane
    // whose algorithm this domain has retired, even if another classical algorithm is
    // still in service.
    let on_retired_lane = authorizations
        .iter()
        .any(|a| lane_retired(state, a, record_time));
    if inbound == Inbound::PqOnly || quantum_day_effective(state, record_time) || on_retired_lane {
        let post_quantum = source.authorizations.iter().all(|a| a.pk.is_empty())
            && authorizations.iter().all(|a| post_quantum_here(state, a));
        if !post_quantum {
            // The one rejection of an `Assign` that changes state: the target has
            // decided, and the source may reclaim on this outcome.
            state.inbound.insert(id, InboundDecision::Refused);
            return Err(Reject::QuantumDay);
        }
    }
    if state.contracts.contains_key(&contract.id) {
        return Err(Reject::Duplicate);
    }
    state.contracts.insert(contract.id, contract.clone());
    state.inbound.insert(id, InboundDecision::Assigned);
    Ok(())
}

/// Whether the evidence proves the target refused a reassignment: its entry is an
/// `Assign` with outcome `E_QUANTUM_DAY`. Rule 11 does not apply to an `Assign`, so
/// that outcome is only ever the refusal of PROTO 15.2 step 6.
fn proves_refusal(evidence: &Evidence, ordering_alg: AlgId, ordering_pk: &[u8]) -> bool {
    if verify_evidence(evidence, ordering_alg, ordering_pk).is_err() {
        return false;
    }
    let Envelope::Submission(assign) = &evidence.entry.envelope else {
        return false;
    };
    matches!(assign.command, Command::Assign { .. })
        && evidence.entry.outcome() == Some(Outcome::Rejected(Reject::QuantumDay))
}

/// PROTO 15.3, steps 1 to 4 in order.
fn reclaim(
    state: &mut State,
    evidence: &Evidence,
    authority: &BTreeSet<PartyId>,
) -> Result<(), Reject> {
    // A link record on file is enough: an unlinked peer's key is kept for this.
    let link = state
        .links
        .get(&evidence.header.domain)
        .ok_or(Reject::UnknownDomain)?;
    if !proves_refusal(evidence, link.ordering_alg, &link.ordering_pk) {
        return Err(Reject::BadEvidence);
    }
    let id = reclaimed_id(evidence).ok_or(Reject::BadEvidence)?;
    let contract = state.outbound.get(&id).ok_or(Reject::ContractNotActive)?;
    if !stakeholder_in(contract, authority) {
        return Err(Reject::Authorization);
    }
    if let Some(contract) = state.outbound.remove(&id) {
        state.contracts.insert(contract.id, contract);
    }
    Ok(())
}
