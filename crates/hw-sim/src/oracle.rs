// SPDX-License-Identifier: Apache-2.0

//! What each step must produce, written from `docs/protocol.md`. It reads only the model.

use crate::model::{Model, ModelContract};
use crate::workload::Step;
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
    }
}
