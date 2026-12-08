// SPDX-License-Identifier: Apache-2.0

//! Reassignment (PROTO 15): a contract leaves one domain and arrives on another. No
//! record time of another domain is compared with anything here; one is only ever
//! hashed into a `reassignment_id` (PROTO 7).

use crate::hashes::{contract_digest, reassignment_id};
use crate::state::State;
use hw_contracts::Registry;
use hw_types::batch::Evidence;
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, DomainId, PartyId, ReassignmentId};
use hw_types::records::{Command, Envelope, Submission};
use hw_types::reject::Reject;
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
        Command::Assign { .. } | Command::Reclaim { .. } => Err(Reject::Malformed),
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
