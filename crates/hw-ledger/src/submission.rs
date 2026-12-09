// SPDX-License-Identifier: Apache-2.0

//! Submission validation (PROTO 6.1): structural checks, then the link step.

use crate::hashes::{command_hash, tx_hash};
use crate::interpret::interpret;
use crate::quantum_day::effective_at;
use crate::reassign;
use crate::state::{Lane, State};
use hw_contracts::{Registry, command_scope};
use hw_crypto::lane_key::commit;
use hw_crypto::registry::lane_scheme;
use hw_types::alg::AlgId;
use hw_types::ids::PartyId;
use hw_types::records::{Authorization, Command, DelegationKind, LaneStatus, Scope, Submission};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

pub fn apply_submission(state: &mut State, record_time: u64, s: &Submission) -> Outcome {
    if let Err(r) = structural_checks(state, s) {
        return Outcome::Rejected(r);
    }
    let cmd_hash = command_hash(&s.command);
    let mut first_failure: Option<Reject> = None;
    for auth in &s.authorizations {
        if let Err(r) = link_step(state, s, &cmd_hash, auth)
            && first_failure.is_none()
        {
            first_failure = Some(r);
        }
    }
    if let Some(r) = first_failure {
        return Outcome::Rejected(r);
    }
    window_and_interpret(state, record_time, s)
}

fn structural_checks(state: &State, s: &Submission) -> Result<(), Reject> {
    let n = s.authorizations.len();
    if n < 1 || n as u64 > u64::from(state.rules.max_authorizations) {
        return Err(Reject::Malformed);
    }
    if s.domain != state.domain {
        return Err(Reject::WrongDomain);
    }
    let mut parties: BTreeSet<PartyId> = BTreeSet::new();
    for a in &s.authorizations {
        if !state.parties.contains_key(&a.party) {
            return Err(Reject::UnknownParty);
        }
        let Some(lane) = state.lanes.get(&a.delegation_id) else {
            return Err(Reject::UnknownDelegation);
        };
        if lane.delegation.party != a.party {
            return Err(Reject::UnknownDelegation);
        }
        if !parties.insert(a.party) {
            return Err(Reject::DuplicateParty);
        }
    }
    for a in &s.authorizations {
        if let Some(lane) = state.lanes.get(&a.delegation_id)
            && matches!(lane.delegation.kind, DelegationKind::Static { .. })
            && lane.seen.contains(&s.submission_id)
        {
            return Err(Reject::Replay);
        }
    }
    Ok(())
}

/// Rules 4 to 7 for one authorization.
fn link_step(
    state: &mut State,
    s: &Submission,
    cmd_hash: &[u8; 32],
    auth: &Authorization,
) -> Result<(), Reject> {
    let domain = state.domain;
    let Some(lane) = state.lanes.get_mut(&auth.delegation_id) else {
        return Err(Reject::UnknownDelegation);
    };
    match lane.state.status {
        LaneStatus::Open => {}
        LaneStatus::Closed => return Err(Reject::LaneClosed),
        LaneStatus::Revoked => return Err(Reject::Revoked),
    }
    let digest = tx_hash(
        auth,
        &domain,
        &s.submission_id,
        s.max_sequencing_time,
        cmd_hash,
    );
    match lane.delegation.kind.clone() {
        DelegationKind::Chain { alg, .. } => {
            let Some(alg) = AlgId::from_u8(alg) else {
                return Err(Reject::BadSignature);
            };
            if commit(alg, &auth.pk) != lane.state.open_commit {
                return Err(Reject::CommitmentMismatch);
            }
            let ok = lane_scheme(alg).is_some_and(|sc| sc.verify(&auth.pk, &digest, &auth.sig));
            if !ok {
                lane.state.status = LaneStatus::Closed;
                return Err(Reject::BadSignature);
            }
            lane.state.uses += 1;
            lane.state.open_commit = auth.c_next;
        }
        DelegationKind::Static { alg, pk } => {
            let ok = AlgId::from_u8(alg)
                .and_then(lane_scheme)
                .is_some_and(|sc| sc.verify(&pk, &digest, &auth.sig));
            if !ok {
                return Err(Reject::BadSignature);
            }
            lane.state.uses += 1;
            lane.seen.insert(s.submission_id);
        }
    }
    Ok(())
}

/// Rules 8 to 12, then interpretation. Links consumed earlier stay consumed.
fn window_and_interpret(state: &mut State, record_time: u64, s: &Submission) -> Outcome {
    for auth in &s.authorizations {
        if let Err(r) = window_checks(state, record_time, s, auth) {
            return Outcome::Rejected(r);
        }
    }
    let authority: BTreeSet<PartyId> = s.authorizations.iter().map(|a| a.party).collect();
    let interpreted = match &s.command {
        Command::Create { .. } | Command::Exercise { .. } => {
            interpret(state, record_time, s, &authority)
        }
        Command::Unassign { .. } | Command::Assign { .. } | Command::Reclaim { .. } => {
            reassign::interpret(state, record_time, s, &authority)
        }
    };
    match interpreted {
        Ok(()) => Outcome::Accepted,
        Err(r) => Outcome::Rejected(r),
    }
}

fn window_checks(
    state: &State,
    t: u64,
    s: &Submission,
    auth: &Authorization,
) -> Result<(), Reject> {
    let Some(lane) = state.lanes.get(&auth.delegation_id) else {
        return Err(Reject::UnknownDelegation);
    };
    let d = &lane.delegation;
    if t > s.max_sequencing_time {
        return Err(Reject::MaxSequencingTime);
    }
    if d.not_before > t {
        return Err(Reject::NotYetValid);
    }
    if t > d.not_after {
        return Err(Reject::Expired);
    }
    if lane.state.uses > d.max_uses {
        return Err(Reject::MaxUses);
    }
    // Rule 11 does not apply to an `Assign`: its quantum-day gate is PROTO 15.2 step 6,
    // which records a refusal.
    if !matches!(s.command, Command::Assign { .. }) {
        quantum_day_check(state, t, lane)?;
    }
    scope_check(state, s, &d.scope)
}

/// Rule 12. A command the registry cannot place (unknown template, inactive or
/// undecodable contract) is left for interpretation to report.
fn scope_check(state: &State, s: &Submission, scope: &Scope) -> Result<(), Reject> {
    let placed = match &s.command {
        Command::Create { .. } | Command::Exercise { .. } => {
            command_scope(&Registry::builtin(), &state.contracts, &s.command).ok()
        }
        // For a reassignment, the template and amount are the moved contract's.
        Command::Unassign { .. } | Command::Assign { .. } | Command::Reclaim { .. } => {
            reassign::scope_of(state, &s.command)
        }
    };
    let Some((template, amount)) = placed else {
        return Ok(());
    };
    if !scope.templates.is_empty() && !scope.templates.contains(&template) {
        return Err(Reject::OutOfScope);
    }
    if let (Some(amount), Some(max)) = (amount, scope.max_amount)
        && amount > max
    {
        return Err(Reject::OutOfScope);
    }
    Ok(())
}

/// Rule 11: once a quantum day is effective, a classical lane no longer authorizes.
/// The link stays consumed (link steps ran before this check).
fn quantum_day_check(state: &State, t: u64, lane: &Lane) -> Result<(), Reject> {
    let alg = match &lane.delegation.kind {
        DelegationKind::Chain { alg, .. } | DelegationKind::Static { alg, .. } => *alg,
    };
    let classical = AlgId::from_u8(alg).is_some_and(|a| a.is_classical());
    if classical && effective_at(state, t) {
        return Err(Reject::QuantumDay);
    }
    Ok(())
}
