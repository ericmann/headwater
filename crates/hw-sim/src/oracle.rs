// SPDX-License-Identifier: Apache-2.0

//! What each step must produce, written from `docs/protocol.md`. It reads only the model.
//!
//! For the cross-domain records the workload also says what it built: the facts of a
//! link record or an evidence bundle that the model cannot see for itself, genuine or a
//! named forgery. The rules are applied here in the order PROTO states them.

use crate::model::{LaneKind, Model, ModelContract};
use crate::workload::Step;
use hw_types::alg::{self, AlgId, Role};
use hw_types::ids::{ContractId, DomainId, PartyId, ReassignmentId};
use hw_types::records::Inbound;
use hw_types::reject::Reject;

/// What the ledger must say about a step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expect {
    Accepted,
    Rejected(Reject),
    /// The sequencer refuses the bytes when they are submitted; they never reach a batch.
    RefusedAtIntake,
}

/// The expected result of `step` in the model's present state.
pub fn expect(model: &Model, step: &Step) -> Expect {
    match step {
        // PROTO 4.1, 4.2: registrations and delegations a valid generator makes are accepted.
        Step::RegisterParty { .. } | Step::CreateLanes { .. } => Expect::Accepted,
        // PROTO 10, Iou: the issuer is the signatory and is in the authority set.
        Step::IssueIou { .. } => Expect::Accepted,
        // PROTO 10, Iou.Transfer and Iou.Redeem: the controller is the owner.
        Step::Transfer {
            actor, contract, ..
        }
        | Step::Redeem { actor, contract } => match model.contract(contract) {
            Some(ModelContract::Iou { owner, .. }) if owner == actor => Expect::Accepted,
            Some(ModelContract::Iou { .. }) => Expect::Rejected(Reject::Authorization),
            _ => Expect::Rejected(Reject::ContractNotActive),
        },
        // PROTO 10: a Treasury create whose threshold is outside 1..=len(members) or whose
        // members repeat is E_BAD_ARGS.
        Step::TreasuryCreate {
            treasury_party,
            members,
            threshold,
        } => {
            let distinct: std::collections::BTreeSet<_> = members.iter().collect();
            let in_range = *threshold >= 1 && (*threshold as usize) <= members.len();
            if !in_range || distinct.len() != members.len() || members.contains(treasury_party) {
                Expect::Rejected(Reject::BadArgs)
            } else {
                Expect::Accepted
            }
        }
        // PROTO 10, Treasury.Propose: the controller is the member the argument names.
        Step::Propose {
            member, treasury, ..
        } => match model.contract(treasury) {
            Some(ModelContract::Treasury { members, .. }) if members.contains(member) => {
                Expect::Accepted
            }
            Some(ModelContract::Treasury { .. }) => Expect::Rejected(Reject::ChoiceFailed),
            _ => Expect::Rejected(Reject::ContractNotActive),
        },
        // PROTO 10, Proposal.Approve: the member must be in `members` and not in `approvals`.
        Step::Approve { member, proposal } => match model.contract(proposal) {
            Some(ModelContract::Proposal {
                members, approvals, ..
            }) if members.contains(member) && !approvals.contains(member) => Expect::Accepted,
            Some(ModelContract::Proposal { .. }) => Expect::Rejected(Reject::ChoiceFailed),
            _ => Expect::Rejected(Reject::ContractNotActive),
        },
        // PROTO 10, Proposal.Execute: `len(approvals) >= threshold` and record time
        // `< expires_at`; otherwise E_CHOICE_FAILED.
        Step::Execute {
            member,
            proposal,
            at,
        } => match model.contract(proposal) {
            Some(ModelContract::Proposal {
                members,
                threshold,
                approvals,
                expires_at,
                ..
            }) => {
                if members.contains(member)
                    && approvals.len() >= *threshold as usize
                    && *at < *expires_at
                {
                    Expect::Accepted
                } else {
                    Expect::Rejected(Reject::ChoiceFailed)
                }
            }
            _ => Expect::Rejected(Reject::ContractNotActive),
        },
        // PROTO 4.3: a root-signed revocation of the party's own lane.
        Step::RevokeLane { .. } => Expect::Accepted,
        // PROTO 9: enough governance members, notice honoured, no earlier day effective.
        Step::ScheduleQuantumDay {
            effective,
            issued_at,
            notice_micros,
        } => {
            let already_effective = model.quantum_day().is_some_and(|day| day <= *issued_at);
            if already_effective {
                Expect::Rejected(Reject::Duplicate)
            } else if *effective < issued_at.saturating_add(*notice_micros) {
                Expect::Rejected(Reject::Governance)
            } else {
                Expect::Accepted
            }
        }
        // PROTO 10: the controller of Transfer is the owner; another party's authority
        // fails the controller check: E_AUTHORIZATION.
        Step::WrongParty { actor, contract } => match model.contract(contract) {
            Some(ModelContract::Iou { owner, .. }) if owner != actor => {
                Expect::Rejected(Reject::Authorization)
            }
            Some(ModelContract::Iou { .. }) => Expect::Accepted,
            _ => Expect::Rejected(Reject::ContractNotActive),
        },
        // PROTO 6.1 rule 5: a key already revealed does not match the open commitment.
        Step::SpentKey { .. } => Expect::Rejected(Reject::CommitmentMismatch),
        // PROTO 6.1 rule 9: `t <= not_after` fails for a lane whose window has passed.
        Step::ExpiredWindow { .. } => Expect::Rejected(Reject::Expired),
        // PROTO 6.1 rule 4: a revoked lane is E_REVOKED.
        Step::RevokedLane { .. } => Expect::Rejected(Reject::Revoked),
        // PROTO 6.1 rule 11 and PROTO 9: a classical lane after the effective time.
        Step::ClassicalAfterCutover { .. } => Expect::Rejected(Reject::QuantumDay),
        // PROTO 6.3: bytes that do not decode are E_MALFORMED at intake and never ordered.
        Step::MalformedBytes { .. } => Expect::RefusedAtIntake,
        // A relayed registration is the party's own envelope (PROTO 14.1).
        Step::Relay { .. } => Expect::Accepted,
        // These need two domains: `workload::Network::expect` builds their claims for
        // the functions below.
        Step::Link { .. }
        | Step::Unlink { .. }
        | Step::Relink { .. }
        | Step::Unassign { .. }
        | Step::Assign { .. }
        | Step::Reclaim { .. } => Expect::Accepted,
        // PROTO 10, Swap: a create authorized by both parties.
        Step::SwapCreate { .. } => Expect::Accepted,
        // PROTO 9, from the record's own contents.
        Step::Sunset {
            affected,
            effective,
            issued_at,
            notice_micros,
        }
        | Step::Reschedule {
            affected,
            effective,
            issued_at,
            notice_micros,
        } => expect_retirement(model, affected, *effective, *issued_at, *notice_micros),
        // One expectation per delegation: `expect_delegation`.
        Step::DelegateEach { .. } => Expect::Accepted,
        Step::UnacceptedDelegation {
            party: _,
            kind,
            alg,
        } => expect_delegation(model, *kind, *alg, 0),
        // PROTO 10, Swap.Settle: before the expiry, with each party still owning its leg.
        Step::Settle { swap, at, .. } => match model.contract(swap) {
            Some(ModelContract::Swap {
                party_a,
                party_b,
                iou_a,
                iou_b,
                expires_at,
            }) => {
                let owns = |id, party| matches!(model.contract(id), Some(ModelContract::Iou { owner, .. }) if owner == party);
                if *at < *expires_at && owns(iou_a, party_a) && owns(iou_b, party_b) {
                    Expect::Accepted
                } else {
                    Expect::Rejected(Reject::ChoiceFailed)
                }
            }
            _ => Expect::Rejected(Reject::ContractNotActive),
        },
        // PROTO 10, Proposal.Renew: only a lapsed proposal, only to a later time.
        Step::Renew {
            member,
            proposal,
            at,
            expires_at: new_expiry,
        } => match model.contract(proposal) {
            Some(ModelContract::Proposal {
                members,
                expires_at,
                ..
            }) => {
                if members.contains(member) && *at >= *expires_at && *new_expiry > *at {
                    Expect::Accepted
                } else {
                    Expect::Rejected(Reject::ChoiceFailed)
                }
            }
            _ => Expect::Rejected(Reject::ContractNotActive),
        },
    }
}

/// PROTO 4.2 for a delegation that is otherwise valid, of a lane of `kind` and algorithm
/// byte `alg`, at record time `at`: an algorithm the genesis does not list is
/// `E_ALGORITHM`, and a retired `Chain` algorithm `E_QUANTUM_DAY`.
pub fn expect_delegation(model: &Model, kind: LaneKind, alg: u8, at: u64) -> Expect {
    let accepted = AlgId::from_u8(alg).is_some_and(|a| match model.params() {
        Some(p) => match kind {
            LaneKind::Chain => p.accepts(Role::ChainLane, a),
            LaneKind::Static => p.accepts(Role::StaticLane, a),
        },
        None => match kind {
            LaneKind::Chain => alg::V1_CHAIN_ALGS.contains(&a),
            LaneKind::Static => alg::V1_STATIC_ALGS.contains(&a),
        },
    });
    if !accepted {
        Expect::Rejected(Reject::Algorithm)
    } else if kind == LaneKind::Chain && model.retired_at(alg, at) {
        Expect::Rejected(Reject::QuantumDay)
    } else {
        Expect::Accepted
    }
}

/// PROTO 9 for a record with `threshold` valid approvals, at record time `at`. A
/// version-1 genesis keeps 0.3's checks: `affected` is exactly its two classical
/// algorithms, and a second record is a duplicate once the quantum day is effective.
pub fn expect_retirement(
    model: &Model,
    affected: &[u8],
    effective: u64,
    at: u64,
    notice_micros: u64,
) -> Expect {
    let version_1 = model.params().is_none_or(|p| p.version == 1);
    let distinct: std::collections::BTreeSet<u8> = affected.iter().copied().collect();
    let classical: std::collections::BTreeSet<u8> = model
        .classical_algs()
        .into_iter()
        .map(AlgId::to_u8)
        .collect();
    if version_1 {
        if affected.len() != 2 || distinct != classical {
            return Expect::Rejected(Reject::Malformed);
        }
    } else if affected.is_empty()
        || distinct.len() != affected.len()
        || !distinct.is_subset(&classical)
    {
        return Expect::Rejected(Reject::BadArgs);
    }
    if effective < at.saturating_add(notice_micros) {
        return Expect::Rejected(Reject::Governance);
    }
    let already = if version_1 {
        model.quantum_day_effective_at(at)
    } else {
        affected.iter().any(|a| model.retired_at(*a, at))
    };
    if already {
        Expect::Rejected(Reject::Duplicate)
    } else {
        Expect::Accepted
    }
}

/// What the workload built into a `DomainLink` record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkClaim {
    pub peer: DomainId,
    pub nonce: [u8; 16],
    /// The record names another domain than the one it is sent to.
    pub wrong_domain: bool,
    /// The peer genesis is this domain's own.
    pub self_peer: bool,
    /// The peer genesis names an ordering algorithm other than the version-1 ordering row.
    pub bad_ordering_alg: bool,
    /// Fewer than `governance.threshold` distinct members signed it validly.
    pub below_threshold: bool,
}

/// PROTO 14.2, the five conditions in order.
pub fn expect_link(model: &Model, claim: &LinkClaim) -> Expect {
    if claim.wrong_domain {
        Expect::Rejected(Reject::WrongDomain)
    } else if claim.self_peer || claim.bad_ordering_alg {
        Expect::Rejected(Reject::BadArgs)
    } else if claim.below_threshold {
        Expect::Rejected(Reject::Governance)
    } else if model
        .link(&claim.peer)
        .is_some_and(|l| l.nonces.contains(&claim.nonce))
    {
        Expect::Rejected(Reject::Duplicate)
    } else {
        Expect::Accepted
    }
}

/// What the workload built into an `Unassign`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnassignClaim {
    pub contract: ContractId,
    pub target: DomainId,
    pub actor: PartyId,
    /// The target is the domain the command is sent to.
    pub target_is_here: bool,
    pub wrong_digest: bool,
}

/// PROTO 15.1, steps 1 to 4 in order.
pub fn expect_unassign(model: &Model, claim: &UnassignClaim) -> Expect {
    let Some(contract) = model.contract(&claim.contract) else {
        return Expect::Rejected(Reject::ContractNotActive);
    };
    if claim.target_is_here || claim.wrong_digest {
        return Expect::Rejected(Reject::BadArgs);
    }
    if !model.link(&claim.target).is_some_and(|l| l.active) {
        return Expect::Rejected(Reject::UnknownDomain);
    }
    // `reassigners`: the owner of an `Iou`; no other template moves.
    match contract {
        ModelContract::Iou { owner, .. } if *owner == claim.actor => Expect::Accepted,
        ModelContract::Iou { .. } => Expect::Rejected(Reject::Authorization),
        _ => Expect::Rejected(Reject::NotReassignable),
    }
}

/// What the workload built into an `Assign`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssignClaim {
    pub source: DomainId,
    pub reassignment: ReassignmentId,
    pub contract: ContractId,
    /// The contract's signatories and observers.
    pub stakeholders: Vec<PartyId>,
    pub actor: PartyId,
    /// The evidence is not what PROTO 15.2 step 2 requires: tampered, for another
    /// target, for another contract, or of a command the source rejected.
    pub bad_evidence: bool,
    /// Every authorization of the source submission and of this one used a `Static`
    /// lane.
    pub post_quantum: bool,
    /// This submission's lane is of an algorithm the target has retired.
    pub on_retired_lane: bool,
}

/// PROTO 15.2, steps 1 to 7 in order, at record time `at`.
pub fn expect_assign(model: &Model, claim: &AssignClaim, at: u64) -> Expect {
    let Some(link) = model.link(&claim.source).filter(|l| l.active) else {
        return Expect::Rejected(Reject::UnknownDomain);
    };
    if claim.bad_evidence {
        return Expect::Rejected(Reject::BadEvidence);
    }
    if model.inbound().contains_key(&claim.reassignment) {
        return Expect::Rejected(Reject::Replay);
    }
    if !claim.stakeholders.iter().all(|p| model.is_registered(p)) {
        return Expect::Rejected(Reject::UnknownParty);
    }
    if !claim.stakeholders.contains(&claim.actor) {
        return Expect::Rejected(Reject::Authorization);
    }
    // Step 6, and also (D2) a lane of an algorithm this domain has retired.
    let gated = link.inbound == Inbound::PqOnly
        || model.quantum_day_effective_at(at)
        || claim.on_retired_lane;
    if gated && !claim.post_quantum {
        return Expect::Rejected(Reject::QuantumDay);
    }
    if model.contract(&claim.contract).is_some() {
        return Expect::Rejected(Reject::Duplicate);
    }
    Expect::Accepted
}

/// What the workload built into a `Reclaim`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReclaimClaim {
    pub peer: DomainId,
    pub reassignment: ReassignmentId,
    pub actor: PartyId,
    /// The evidence is tampered, or its entry is not an `Assign`.
    pub bad_evidence: bool,
    /// The proven `Assign` has outcome `E_QUANTUM_DAY`.
    pub refused: bool,
}

/// PROTO 15.3, steps 1 to 4 in order.
pub fn expect_reclaim(model: &Model, claim: &ReclaimClaim) -> Expect {
    // A link record on file is enough, active or not.
    if model.link(&claim.peer).is_none() {
        return Expect::Rejected(Reject::UnknownDomain);
    }
    if claim.bad_evidence || !claim.refused {
        return Expect::Rejected(Reject::BadEvidence);
    }
    let Some(moved) = model.outbound().get(&claim.reassignment) else {
        return Expect::Rejected(Reject::ContractNotActive);
    };
    let stakeholder = match &moved.contract {
        ModelContract::Iou { issuer, owner, .. } => claim.actor == *issuer || claim.actor == *owner,
        _ => false,
    };
    if stakeholder {
        Expect::Accepted
    } else {
        Expect::Rejected(Reject::Authorization)
    }
}
