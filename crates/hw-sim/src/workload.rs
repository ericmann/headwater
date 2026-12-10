// SPDX-License-Identifier: Apache-2.0

//! The seeded workload: which step to take next, given what the model says is possible.
//! Every weight and bound is a named constant here or comes from `Config`; none of them
//! is a SPEC 5 tunable.

use crate::model::{LaneKind, Model, ModelContract, reassignment_id};
use crate::oracle::{
    AssignClaim, Expect, LinkClaim, ReclaimClaim, UnassignClaim, expect, expect_assign,
    expect_link, expect_reclaim, expect_unassign,
};
use crate::rng::SimRng;
use hw_types::alg::{AlgId, Role};
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{Inbound, LaneStatus};
use std::collections::{BTreeMap, BTreeSet};

/// Microseconds per millisecond.
const MICROS_PER_MS: u64 = 1_000;

/// At most this many parties live on one participant.
const MAX_PARTIES_PER_NODE: usize = 3;
/// At most this many open, unpinned lanes of one kind per party.
const MAX_LANES_PER_PARTY: usize = 3;
/// At most this many short-lived pinned lanes are open at once, per party.
const MAX_PINNED_LANES_PER_PARTY: usize = 2;
/// A pinned lane lives this long, so that it expires within a few steps.
const PINNED_LANE_TTL_MS: u64 = 200;
/// At most this many treasuries exist at once.
const MAX_TREASURIES: usize = 2;
/// At most this many proposals are open at once.
const MAX_PROPOSALS: usize = 3;
/// A treasury has between two and this many members.
const MAX_MEMBERS: usize = 3;
/// Amounts of an `Iou` are between one and this.
const MAX_AMOUNT: u64 = 1_000;
/// A proposal that should stay open for the run.
const PROPOSAL_EXPIRY_LONG_MS: u64 = 3_600_000;
/// A proposal that expires within a few steps.
const PROPOSAL_EXPIRY_SHORT_MS: u64 = 300;
/// One proposal in this many parts per million is short-lived.
const SHORT_PROPOSAL_PPM: u32 = 300_000;
/// A lane is used only if it stays valid for this long after now.
const LANE_GUARD_MS: u64 = 50;
/// A time within this distance of a deadline is not used to expect an outcome.
const DEADLINE_GUARD_MS: u64 = 5;
/// The share of runs, in parts per million, that schedule a quantum day.
const QUANTUM_DAY_RUN_PPM: u32 = 400_000;
/// A quantum day is not scheduled before this many steps have been taken.
const QUANTUM_DAY_MIN_STEPS: u64 = 40;
/// A quantum day's effective time is this much past the notice period, at most.
const QUANTUM_DAY_MARGIN_MS: u64 = 2_000;
/// Chance, in parts per million, that a pending quantum day makes the generator finish
/// migrating a party before taking any other step.
const MIGRATION_PRIORITY_PPM: u32 = 800_000;
/// Bytes of a malformed submission, at most.
const MAX_MALFORMED_BYTES: u64 = 64;
/// A new link record accepts only post-quantum moves this often, in parts per million.
const PQ_ONLY_PPM: u32 = 200_000;
/// A link record is short of approvals this often.
const SHORT_LINK_PPM: u32 = 100_000;
/// An `Assign` carries tampered evidence this often.
const TAMPERED_PPM: u32 = 80_000;
/// An `Assign` of a contract already on the target is made from a second attestation by
/// the source's own key this often.
const SECOND_COPY_PPM: u32 = 400_000;
/// How many times likelier a stakeholder is than a stranger to present an `Assign`.
const STAKEHOLDER_WEIGHT: usize = 12;
/// How many times likelier an undecided reassignment is to be presented than a decided
/// one.
const UNDECIDED_WEIGHT: usize = 8;
/// How many times likelier a linked target is than an unlinked one for an `Unassign`.
const LINKED_WEIGHT: usize = 5;
/// At most this many swaps are open at once on a domain.
const MAX_SWAPS: usize = 3;
/// A swap's expiry, far enough off that most settle in time.
const SWAP_EXPIRY_MS: u64 = 60_000;
/// A renewed proposal's new expiry.
const RENEW_EXPIRY_MS: u64 = 3_600_000;
/// No algorithm is sunset before this many steps have been taken on a domain.
const SUNSET_MIN_STEPS: u64 = 25;
/// A party with more open lanes than this gets no `DelegateEach`, which opens one for
/// every algorithm the domain accepts.
const MAX_LANES_BEFORE_EACH: usize = 4;
/// A sunset's effective time is this much past the notice, at most: short, so that the
/// run sees what follows it.
const SUNSET_MARGIN_MS: u64 = 500;
/// A domain's pending times are moved at most this often, so that they arrive.
const MAX_RESCHEDULES: u64 = 2;
/// An algorithm byte that names no row of PROTO section 3.
const NO_ROW: u8 = u8::MAX;

/// What one step does, without its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepKind {
    RegisterParty,
    CreateLanes,
    IssueIou,
    Transfer,
    Redeem,
    TreasuryCreate,
    Propose,
    Approve,
    Execute,
    RevokeLane,
    ScheduleQuantumDay,
    WrongParty,
    SpentKey,
    ExpiredWindow,
    RevokedLane,
    ClassicalAfterCutover,
    MalformedBytes,
    Link,
    Unlink,
    Relink,
    Relay,
    Unassign,
    Assign,
    Reclaim,
    SwapCreate,
    Settle,
    Renew,
    Sunset,
    Reschedule,
    DelegateEach,
    UnacceptedDelegation,
}

impl StepKind {
    /// The kinds that act on one domain alone.
    pub const LOCAL: [StepKind; 17] = [
        StepKind::RegisterParty,
        StepKind::CreateLanes,
        StepKind::IssueIou,
        StepKind::Transfer,
        StepKind::Redeem,
        StepKind::TreasuryCreate,
        StepKind::Propose,
        StepKind::Approve,
        StepKind::Execute,
        StepKind::RevokeLane,
        StepKind::ScheduleQuantumDay,
        StepKind::WrongParty,
        StepKind::SpentKey,
        StepKind::ExpiredWindow,
        StepKind::RevokedLane,
        StepKind::ClassicalAfterCutover,
        StepKind::MalformedBytes,
    ];

    /// The kinds drawn only in a world of several domains, so that one-domain runs stay
    /// as they were.
    pub const NETWORK: [StepKind; 10] = [
        StepKind::Link,
        StepKind::Unlink,
        StepKind::Relink,
        StepKind::Relay,
        StepKind::Unassign,
        StepKind::Assign,
        StepKind::Reclaim,
        StepKind::SwapCreate,
        StepKind::Settle,
        StepKind::Renew,
    ];

    /// The kinds about a domain's algorithms, drawn only on a version-2 domain, so that
    /// version-1 runs stay as they were.
    pub const ALGORITHM: [StepKind; 4] = [
        StepKind::Sunset,
        StepKind::Reschedule,
        StepKind::DelegateEach,
        StepKind::UnacceptedDelegation,
    ];

    /// Every kind: `LOCAL`, then `NETWORK`, then `ALGORITHM`.
    pub const ALL: [StepKind; 31] = {
        let mut all = [StepKind::Link; 31];
        let mut i = 0;
        while i < 17 {
            all[i] = StepKind::LOCAL[i];
            i += 1;
        }
        while i < 27 {
            all[i] = StepKind::NETWORK[i - 17];
            i += 1;
        }
        while i < 31 {
            all[i] = StepKind::ALGORITHM[i - 27];
            i += 1;
        }
        all
    };

    /// A step the ledger is expected to reject (or the sequencer to refuse).
    pub fn is_invalid(self) -> bool {
        matches!(
            self,
            StepKind::WrongParty
                | StepKind::SpentKey
                | StepKind::ExpiredWindow
                | StepKind::RevokedLane
                | StepKind::ClassicalAfterCutover
                | StepKind::MalformedBytes
        )
    }

    /// Relative weight among the kinds that are possible.
    fn weight(self) -> u64 {
        match self {
            StepKind::RegisterParty => 6,
            StepKind::CreateLanes => 10,
            StepKind::IssueIou => 16,
            StepKind::Transfer => 14,
            StepKind::Redeem => 5,
            StepKind::TreasuryCreate => 3,
            StepKind::Propose => 5,
            StepKind::Approve => 6,
            StepKind::Execute => 5,
            StepKind::RevokeLane => 3,
            StepKind::ScheduleQuantumDay => 3,
            StepKind::WrongParty => 3,
            StepKind::SpentKey => 3,
            StepKind::ExpiredWindow => 2,
            StepKind::RevokedLane => 2,
            StepKind::ClassicalAfterCutover => 3,
            StepKind::MalformedBytes => 2,
            StepKind::Link => 12,
            StepKind::Unlink => 1,
            StepKind::Relink => 4,
            StepKind::Relay => 16,
            StepKind::Unassign => 12,
            StepKind::Assign => 18,
            StepKind::Reclaim => 9,
            StepKind::SwapCreate => 6,
            StepKind::Settle => 8,
            StepKind::Renew => 6,
            StepKind::Sunset => 3,
            StepKind::Reschedule => 6,
            StepKind::DelegateEach => 3,
            StepKind::UnacceptedDelegation => 3,
        }
    }
}

/// One concrete step. A party is named by its id; the directory says which
/// participant holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    RegisterParty {
        node: usize,
    },
    CreateLanes {
        party: PartyId,
        kind: LaneKind,
        count: u32,
        /// A lane with an explicit window, used only when a step names it.
        pinned_ttl_ms: Option<u64>,
    },
    IssueIou {
        issuer: PartyId,
        owner: PartyId,
        amount: u64,
    },
    Transfer {
        actor: PartyId,
        contract: ContractId,
        new_owner: PartyId,
    },
    Redeem {
        actor: PartyId,
        contract: ContractId,
    },
    /// One submission with an authorization from the treasury party and every member.
    TreasuryCreate {
        treasury_party: PartyId,
        members: Vec<PartyId>,
        threshold: u32,
    },
    Propose {
        member: PartyId,
        treasury: ContractId,
        owner: PartyId,
        amount: u64,
        expires_at: u64,
    },
    Approve {
        member: PartyId,
        proposal: ContractId,
    },
    Execute {
        member: PartyId,
        proposal: ContractId,
        /// The simulated time the step was issued at, in microseconds.
        at: u64,
    },
    RevokeLane {
        party: PartyId,
        lane: DelegationId,
    },
    ScheduleQuantumDay {
        effective: u64,
        /// The simulated time the step was issued at, in microseconds.
        issued_at: u64,
        /// The notice period the record must honour, in microseconds.
        notice_micros: u64,
    },
    /// `actor` is not the owner of `contract` and tries to transfer it.
    WrongParty {
        actor: PartyId,
        contract: ContractId,
    },
    /// A command signed with the key of an index the lane has already consumed.
    SpentKey {
        party: PartyId,
        lane: DelegationId,
        index: u64,
    },
    ExpiredWindow {
        party: PartyId,
        lane: DelegationId,
    },
    RevokedLane {
        party: PartyId,
        lane: DelegationId,
    },
    ClassicalAfterCutover {
        party: PartyId,
        lane: DelegationId,
    },
    MalformedBytes {
        bytes: Vec<u8>,
    },
    /// Governance retires the classical algorithms of `affected` (PROTO 9): an algorithm
    /// sunset when some others stay in service.
    Sunset {
        affected: Vec<u8>,
        effective: u64,
        /// The simulated time the step was issued at, in microseconds.
        issued_at: u64,
        notice_micros: u64,
    },
    /// A record that replaces the pending retirement time of `affected`.
    Reschedule {
        affected: Vec<u8>,
        effective: u64,
        issued_at: u64,
        notice_micros: u64,
    },
    /// One delegation for every `Chain` and `Static` algorithm the domain accepts.
    DelegateEach {
        party: PartyId,
    },
    /// A root-signed delegation naming an algorithm the genesis does not list.
    UnacceptedDelegation {
        party: PartyId,
        kind: LaneKind,
        alg: u8,
    },
    /// This domain's governance records `peer` (PROTO 14.2).
    Link {
        peer: usize,
        inbound: Inbound,
        nonce: [u8; 16],
        short_of_approvals: bool,
    },
    /// The same, with `active` false.
    Unlink {
        peer: usize,
        nonce: [u8; 16],
    },
    /// The same, for a peer that was unlinked.
    Relink {
        peer: usize,
        inbound: Inbound,
        nonce: [u8; 16],
    },
    /// The registration of a party of domain `from` is relayed here.
    Relay {
        party: PartyId,
        from: usize,
    },
    Unassign {
        actor: PartyId,
        contract: ContractId,
        target: usize,
    },
    /// Present here the unassign that began `reassignment`, on a named lane.
    Assign {
        actor: PartyId,
        lane: DelegationId,
        reassignment: ReassignmentId,
        forgery: Option<Forgery>,
    },
    /// Present here, on the source, an `Assign` the target decided or turned down.
    Reclaim {
        actor: PartyId,
        lane: DelegationId,
        reassignment: ReassignmentId,
    },
    /// One submission authorized by both parties.
    SwapCreate {
        party_a: PartyId,
        party_b: PartyId,
        iou_a: ContractId,
        iou_b: ContractId,
        expires_at: u64,
    },
    Settle {
        by: PartyId,
        swap: ContractId,
        /// The simulated time the step was issued at, in microseconds.
        at: u64,
    },
    Renew {
        member: PartyId,
        proposal: ContractId,
        /// The simulated time the step was issued at, in microseconds.
        at: u64,
        expires_at: u64,
    },
}

/// A named forgery the workload builds, and tells the oracle about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forgery {
    /// A bit of the attestation is flipped.
    Tampered,
    /// The source's ordering key attests a second unassign of a contract that is
    /// already on the target: what a dishonest operator can sign (PROTO 14.3).
    SecondCopy,
}

/// One reassignment the run has seen begin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub reassignment: ReassignmentId,
    pub source: usize,
    pub target: usize,
    /// The contract that left, as PROTO 10 defines the record.
    pub contract: Contract,
    /// The accepted `Unassign` on the source.
    pub unassign: SubmissionId,
    /// Whether every authorization of it used a `Static` lane.
    pub post_quantum: bool,
    /// An `Assign` of it that the target refused.
    pub refused: Option<SubmissionId>,
    /// An `Assign` of it with any other outcome.
    pub presented: Option<SubmissionId>,
}

impl Move {
    fn stakeholders(&self) -> Vec<PartyId> {
        self.contract
            .signatories
            .iter()
            .chain(&self.contract.observers)
            .copied()
            .collect()
    }
}

/// Every domain as the workload sees it, for the kinds that involve two.
pub struct Network<'a> {
    /// The domain the step is for.
    pub at: usize,
    pub ids: &'a [DomainId],
    pub models: Vec<&'a Model>,
    pub dirs: Vec<&'a Directory>,
    pub moves: &'a [Move],
}

impl Network<'_> {
    fn find(&self, reassignment: &ReassignmentId) -> Option<&Move> {
        self.moves.iter().find(|m| m.reassignment == *reassignment)
    }

    fn retired_lane(&self, lane: &DelegationId) -> bool {
        let (model, dir) = (self.models[self.at], self.dirs[self.at]);
        model
            .lane(lane)
            .is_some_and(|l| model.retired_at(l.alg, dir.now()))
    }

    fn static_lane(&self, lane: &DelegationId) -> bool {
        self.models[self.at]
            .lane(lane)
            .is_some_and(|l| l.kind == LaneKind::Static)
    }

    /// What the ledger must say about `step`, from the oracle and what the workload
    /// knows it built.
    pub fn expect(&self, step: &Step) -> Expect {
        let model = self.models[self.at];
        let link = |peer: usize, nonce: [u8; 16], short: bool| {
            expect_link(
                model,
                &LinkClaim {
                    peer: self.ids[peer],
                    nonce,
                    wrong_domain: false,
                    self_peer: false,
                    bad_ordering_alg: false,
                    below_threshold: short,
                },
            )
        };
        match step {
            Step::Link {
                peer,
                nonce,
                short_of_approvals,
                ..
            } => link(*peer, *nonce, *short_of_approvals),
            Step::Unlink { peer, nonce } | Step::Relink { peer, nonce, .. } => {
                link(*peer, *nonce, false)
            }
            Step::Unassign {
                actor,
                contract,
                target,
            } => expect_unassign(
                model,
                &UnassignClaim {
                    contract: *contract,
                    target: self.ids[*target],
                    actor: *actor,
                    target_is_here: *target == self.at,
                    wrong_digest: false,
                },
            ),
            Step::Assign {
                actor,
                lane,
                reassignment,
                forgery,
            } => {
                let Some(m) = self.find(reassignment) else {
                    return Expect::Rejected(hw_types::reject::Reject::BadEvidence);
                };
                let source = self.ids[m.source];
                let second = *forgery == Some(Forgery::SecondCopy);
                let id = if second {
                    // A second attestation is a reassignment of its own.
                    reassignment_id(&source, &self.ids[self.at], &m.contract.id, u64::MAX)
                } else {
                    m.reassignment
                };
                expect_assign(
                    model,
                    &AssignClaim {
                        source,
                        reassignment: id,
                        contract: m.contract.id,
                        stakeholders: m.stakeholders(),
                        actor: *actor,
                        // Evidence for another target is bad evidence here.
                        bad_evidence: *forgery == Some(Forgery::Tampered) || m.target != self.at,
                        // The forged unassign carries no authorization at all.
                        post_quantum: (second || m.post_quantum) && self.static_lane(lane),
                        on_retired_lane: self.retired_lane(lane),
                    },
                    self.dirs[self.at].now(),
                )
            }
            Step::Reclaim {
                actor,
                reassignment,
                ..
            } => {
                let Some(m) = self.find(reassignment) else {
                    return Expect::Rejected(hw_types::reject::Reject::BadEvidence);
                };
                expect_reclaim(
                    model,
                    &ReclaimClaim {
                        peer: self.ids[m.target],
                        reassignment: *reassignment,
                        actor: *actor,
                        bad_evidence: false,
                        refused: m.refused.is_some(),
                    },
                )
            }
            local => expect(model, local),
        }
    }

    /// A party and a lane of the current domain that could present an `Assign`.
    pub fn presenters(&self) -> Vec<(PartyId, DelegationId)> {
        self.dirs[self.at]
            .hosted()
            .filter(|(p, _)| self.models[self.at].is_registered(p))
            .flat_map(|(p, _)| self.assign_lanes(p).into_iter().map(move |l| (*p, l)))
            .collect()
    }

    /// Open lanes of either kind a party may present an `Assign` on here. A fault leaves
    /// a `Chain` lane's next key in doubt, so a faulted party offers only `Static` ones.
    fn assign_lanes(&self, party: &PartyId) -> Vec<DelegationId> {
        let (model, dir) = (self.models[self.at], self.dirs[self.at]);
        let now = dir.now();
        model
            .lanes_of(party)
            .into_iter()
            .filter(|(id, l)| {
                l.status == LaneStatus::Open
                    && !l.unknown
                    && !dir.is_pinned(id)
                    && !dir.lane_tainted(id)
                    && (l.kind == LaneKind::Static || !dir.party_tainted(party))
                    && l.not_before <= now
                    && now.saturating_add(dir.guard()) <= l.not_after
                    && l.uses.saturating_add(1) < l.max_uses
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// Every concrete step of a network kind that is possible now.
    fn options(&self, kind: StepKind) -> Vec<Step> {
        let a = self.at;
        let (model, dir) = (self.models[a], self.dirs[a]);
        let peers = || (0..self.ids.len()).filter(|p| *p != a);
        let mut out = Vec::new();
        if self.ids.len() < 2 {
            return out;
        }
        match kind {
            StepKind::Link => {
                for peer in peers().filter(|p| model.link(&self.ids[*p]).is_none()) {
                    out.push(Step::Link {
                        peer,
                        inbound: Inbound::Any,
                        nonce: [0; 16],
                        short_of_approvals: false,
                    });
                }
            }
            StepKind::Unlink => {
                for peer in peers().filter(|p| model.link(&self.ids[*p]).is_some_and(|l| l.active))
                {
                    out.push(Step::Unlink {
                        peer,
                        nonce: [0; 16],
                    });
                }
            }
            StepKind::Relink => {
                for peer in peers().filter(|p| {
                    !dir.link_held(*p) && model.link(&self.ids[*p]).is_some_and(|l| !l.active)
                }) {
                    out.push(Step::Relink {
                        peer,
                        inbound: Inbound::Any,
                        nonce: [0; 16],
                    });
                }
            }
            StepKind::Relay => {
                for from in peers() {
                    for (party, _) in self.dirs[from].hosted() {
                        if self.models[from].is_registered(party)
                            && !model.is_registered(party)
                            && dir.host_of(party).is_none()
                        {
                            out.push(Step::Relay {
                                party: *party,
                                from,
                            });
                        }
                    }
                }
            }
            StepKind::Unassign => {
                let ready = ready_parties(model, dir);
                for iou in model.ious() {
                    if !ready.contains(&iou.owner) || dir.contract_tainted(&iou.id) {
                        continue;
                    }
                    for target in peers() {
                        let linked = model.link(&self.ids[target]).is_some_and(|l| l.active);
                        let weight = if linked { LINKED_WEIGHT } else { 1 };
                        for _ in 0..weight {
                            out.push(Step::Unassign {
                                actor: iou.owner,
                                contract: iou.id,
                                target,
                            });
                        }
                    }
                }
            }
            StepKind::Assign => {
                // Not so close to a quantum day that the record time decides.
                if model.retirement_near(dir.now(), dir.guard()) {
                    return out;
                }
                for m in self.moves.iter().filter(|m| m.target == a) {
                    if dir.reassignment_tainted(&m.reassignment) {
                        continue;
                    }
                    let stakeholders = m.stakeholders();
                    for (party, _) in dir.hosted() {
                        if !model.is_registered(party) {
                            continue;
                        }
                        let mut weight = if stakeholders.contains(party) {
                            STAKEHOLDER_WEIGHT
                        } else {
                            1
                        };
                        if !model.inbound().contains_key(&m.reassignment) {
                            weight *= UNDECIDED_WEIGHT;
                        }
                        for lane in self.assign_lanes(party) {
                            for _ in 0..weight {
                                out.push(Step::Assign {
                                    actor: *party,
                                    lane,
                                    reassignment: m.reassignment,
                                    forgery: None,
                                });
                            }
                        }
                    }
                }
            }
            StepKind::Reclaim => {
                for m in self.moves.iter().filter(|m| m.source == a) {
                    if m.refused.is_none() && m.presented.is_none() {
                        continue;
                    }
                    if dir.reassignment_tainted(&m.reassignment) {
                        continue;
                    }
                    let weight = if m.refused.is_some() {
                        STAKEHOLDER_WEIGHT
                    } else {
                        1
                    };
                    for party in ready_parties(model, dir) {
                        let lanes = usable_lanes(model, dir, &party);
                        // A faulted party's `Chain` lanes are not relied on.
                        let lane = lanes.into_iter().find(|id| {
                            !dir.lane_tainted(id)
                                && (!dir.party_tainted(&party)
                                    || model.lane(id).is_some_and(|l| l.kind == LaneKind::Static))
                        });
                        if let Some(lane) = lane {
                            for _ in 0..weight {
                                out.push(Step::Reclaim {
                                    actor: party,
                                    lane,
                                    reassignment: m.reassignment,
                                });
                            }
                        }
                    }
                }
            }
            StepKind::SwapCreate => {
                let swaps = model
                    .contracts()
                    .values()
                    .filter(|c| matches!(c, ModelContract::Swap { .. }))
                    .count();
                if swaps >= MAX_SWAPS {
                    return out;
                }
                let ready = ready_parties(model, dir);
                let leg = |party: &PartyId| {
                    model
                        .ious_of(party)
                        .into_iter()
                        .find(|i| !dir.contract_tainted(&i.id))
                };
                for a in &ready {
                    for b in ready.iter().filter(|b| *b != a) {
                        if let (Some(x), Some(y)) = (leg(a), leg(b)) {
                            out.push(Step::SwapCreate {
                                party_a: *a,
                                party_b: *b,
                                iou_a: x.id,
                                iou_b: y.id,
                                expires_at: dir.now() + SWAP_EXPIRY_MS * MICROS_PER_MS,
                            });
                        }
                    }
                }
            }
            StepKind::Settle => {
                let ready = ready_parties(model, dir);
                for (id, c) in model.contracts() {
                    let ModelContract::Swap {
                        party_a,
                        party_b,
                        iou_a,
                        iou_b,
                        expires_at,
                    } = c
                    else {
                        continue;
                    };
                    let tainted = [id, iou_a, iou_b]
                        .into_iter()
                        .any(|c| dir.contract_tainted(c));
                    if tainted || expires_at.abs_diff(dir.now()) <= dir.guard() {
                        continue;
                    }
                    for by in [party_a, party_b] {
                        if ready.contains(by) {
                            out.push(Step::Settle {
                                by: *by,
                                swap: *id,
                                at: dir.now(),
                            });
                        }
                    }
                }
            }
            StepKind::Renew => {
                let ready = ready_parties(model, dir);
                for (id, c) in model.proposals() {
                    let ModelContract::Proposal {
                        members,
                        expires_at,
                        ..
                    } = c
                    else {
                        continue;
                    };
                    if dir.contract_tainted(&id) || expires_at.abs_diff(dir.now()) <= dir.guard() {
                        continue;
                    }
                    for member in members.iter().filter(|m| ready.contains(m)) {
                        out.push(Step::Renew {
                            member: *member,
                            proposal: id,
                            at: dir.now(),
                            expires_at: dir.now() + RENEW_EXPIRY_MS * MICROS_PER_MS,
                        });
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// The values the seed chooses for a network step.
    fn fill(&self, rng: &mut SimRng, step: Step) -> Step {
        let mut nonce = [0u8; 16];
        match step {
            Step::Link { peer, .. } => {
                rng.fill(&mut nonce);
                let inbound = if rng.chance_ppm(PQ_ONLY_PPM) {
                    Inbound::PqOnly
                } else {
                    Inbound::Any
                };
                Step::Link {
                    peer,
                    inbound,
                    nonce,
                    short_of_approvals: rng.chance_ppm(SHORT_LINK_PPM),
                }
            }
            Step::Unlink { peer, .. } => {
                rng.fill(&mut nonce);
                Step::Unlink { peer, nonce }
            }
            Step::Relink { peer, .. } => {
                rng.fill(&mut nonce);
                let inbound = if rng.chance_ppm(PQ_ONLY_PPM) {
                    Inbound::PqOnly
                } else {
                    Inbound::Any
                };
                Step::Relink {
                    peer,
                    inbound,
                    nonce,
                }
            }
            Step::Assign {
                actor,
                lane,
                reassignment,
                ..
            } => {
                // A delayed command could still move the contract away in the same batch.
                let on_target = self.find(&reassignment).is_some_and(|m| {
                    self.models[self.at].contract(&m.contract.id).is_some()
                        && !self.dirs[self.at].contract_tainted(&m.contract.id)
                });
                let forgery = if on_target && rng.chance_ppm(SECOND_COPY_PPM) {
                    Some(Forgery::SecondCopy)
                } else if rng.chance_ppm(TAMPERED_PPM) {
                    Some(Forgery::Tampered)
                } else {
                    None
                };
                Step::Assign {
                    actor,
                    lane,
                    reassignment,
                    forgery,
                }
            }
            other => other,
        }
    }
}

impl Step {
    pub fn kind(&self) -> StepKind {
        match self {
            Step::RegisterParty { .. } => StepKind::RegisterParty,
            Step::CreateLanes { .. } => StepKind::CreateLanes,
            Step::IssueIou { .. } => StepKind::IssueIou,
            Step::Transfer { .. } => StepKind::Transfer,
            Step::Redeem { .. } => StepKind::Redeem,
            Step::TreasuryCreate { .. } => StepKind::TreasuryCreate,
            Step::Propose { .. } => StepKind::Propose,
            Step::Approve { .. } => StepKind::Approve,
            Step::Execute { .. } => StepKind::Execute,
            Step::RevokeLane { .. } => StepKind::RevokeLane,
            Step::ScheduleQuantumDay { .. } => StepKind::ScheduleQuantumDay,
            Step::WrongParty { .. } => StepKind::WrongParty,
            Step::SpentKey { .. } => StepKind::SpentKey,
            Step::ExpiredWindow { .. } => StepKind::ExpiredWindow,
            Step::RevokedLane { .. } => StepKind::RevokedLane,
            Step::ClassicalAfterCutover { .. } => StepKind::ClassicalAfterCutover,
            Step::MalformedBytes { .. } => StepKind::MalformedBytes,
            Step::Link { .. } => StepKind::Link,
            Step::Unlink { .. } => StepKind::Unlink,
            Step::Relink { .. } => StepKind::Relink,
            Step::Relay { .. } => StepKind::Relay,
            Step::Unassign { .. } => StepKind::Unassign,
            Step::Assign { .. } => StepKind::Assign,
            Step::Reclaim { .. } => StepKind::Reclaim,
            Step::SwapCreate { .. } => StepKind::SwapCreate,
            Step::Settle { .. } => StepKind::Settle,
            Step::Renew { .. } => StepKind::Renew,
            Step::Sunset { .. } => StepKind::Sunset,
            Step::Reschedule { .. } => StepKind::Reschedule,
            Step::DelegateEach { .. } => StepKind::DelegateEach,
            Step::UnacceptedDelegation { .. } => StepKind::UnacceptedDelegation,
        }
    }
}

/// Which participant holds which party, which lanes were made with an explicit window,
/// and what time it is in the simulation.
#[derive(Clone, Debug, Default)]
pub struct Directory {
    now_micros: u64,
    guard_micros: Option<u64>,
    nodes: usize,
    hosts: BTreeMap<PartyId, usize>,
    pinned: BTreeSet<DelegationId>,
    /// Lanes and contracts a fault may still change behind the workload's back: a command
    /// that was dropped or held can arrive, or be sent again, later.
    tainted_lanes: BTreeSet<DelegationId>,
    tainted_contracts: BTreeSet<ContractId>,
    /// Parties whose lanes a fault may have put out of step: a participant that repairs a
    /// lane supersedes it, so a step that depends on the lane staying open is not generated.
    tainted_parties: BTreeSet<PartyId>,
    tainted_reassignments: BTreeSet<ReassignmentId>,
    held_links: BTreeSet<usize>,
}

impl Directory {
    pub fn new(nodes: usize) -> Directory {
        Directory {
            nodes,
            ..Directory::default()
        }
    }

    /// How far past `now` a command may be sequenced, in microseconds: a time within this
    /// distance of a deadline is not used to expect an outcome. Defaults to
    /// `LANE_GUARD_MS`; the runner sets it from the batch interval.
    pub fn guard(&self) -> u64 {
        self.guard_micros.unwrap_or(LANE_GUARD_MS * MICROS_PER_MS)
    }

    pub fn set_guard(&mut self, micros: u64) {
        self.guard_micros = Some(micros);
    }

    pub fn nodes(&self) -> usize {
        self.nodes
    }

    pub fn now(&self) -> u64 {
        self.now_micros
    }

    pub fn set_now(&mut self, micros: u64) {
        self.now_micros = micros;
    }

    pub fn assign(&mut self, party: PartyId, node: usize) {
        self.hosts.insert(party, node);
    }

    pub fn host_of(&self, party: &PartyId) -> Option<usize> {
        self.hosts.get(party).copied()
    }

    pub fn hosted(&self) -> impl Iterator<Item = (&PartyId, &usize)> {
        self.hosts.iter()
    }

    pub fn mark_pinned(&mut self, lane: DelegationId) {
        self.pinned.insert(lane);
    }

    pub fn is_pinned(&self, lane: &DelegationId) -> bool {
        self.pinned.contains(lane)
    }

    /// Stop the workload naming `lane` in a step that depends on its exact state.
    pub fn taint_lane(&mut self, lane: DelegationId) {
        self.tainted_lanes.insert(lane);
    }

    /// Stop the workload naming `contract`.
    pub fn taint_contract(&mut self, contract: ContractId) {
        self.tainted_contracts.insert(contract);
    }

    /// Stop the workload presenting `reassignment`: a submission about it may still
    /// arrive.
    pub fn taint_reassignment(&mut self, reassignment: ReassignmentId) {
        self.tainted_reassignments.insert(reassignment);
    }

    pub fn reassignment_tainted(&self, reassignment: &ReassignmentId) -> bool {
        self.tainted_reassignments.contains(reassignment)
    }

    /// Hold off linking `peer` again while a submission that expects it unlinked is on
    /// its way.
    pub fn hold_link(&mut self, peer: usize) {
        self.held_links.insert(peer);
    }

    pub fn release_link(&mut self, peer: usize) {
        self.held_links.remove(&peer);
    }

    pub fn link_held(&self, peer: usize) -> bool {
        self.held_links.contains(&peer)
    }

    pub fn taint_party(&mut self, party: PartyId) {
        self.tainted_parties.insert(party);
    }

    pub fn party_tainted(&self, party: &PartyId) -> bool {
        self.tainted_parties.contains(party)
    }

    pub fn lane_tainted(&self, lane: &DelegationId) -> bool {
        self.tainted_lanes.contains(lane)
    }

    pub fn contract_tainted(&self, contract: &ContractId) -> bool {
        self.tainted_contracts.contains(contract)
    }
}

/// An open, known lane of `party` that a participant may pick for an ordinary command now.
fn usable_lanes(model: &Model, dir: &Directory, party: &PartyId) -> Vec<DelegationId> {
    let now = dir.now();
    let guard = dir.guard();
    model
        .lanes_of(party)
        .into_iter()
        .filter(|(id, l)| {
            l.status == LaneStatus::Open
                && !l.unknown
                && !dir.is_pinned(id)
                // Once its retirement is scheduled a lane is not relied on.
                && (l.kind == LaneKind::Static || model.retirement_time(l.alg).is_none())
                && l.not_before <= now
                && now.saturating_add(guard) <= l.not_after
                && l.uses.saturating_add(1) < l.max_uses
        })
        .map(|(id, _)| id)
        .collect()
}

/// Whether a `Chain` lane can be opened: the domain accepts a `Chain` algorithm that has
/// no retirement time.
fn accepts_a_chain_lane(model: &Model) -> bool {
    let rows = match model.params() {
        Some(p) => p.chain_algs.clone(),
        None => model.classical_algs(),
    };
    rows.into_iter()
        .any(|a| model.retirement_time(a.to_u8()).is_none())
}

/// Open, unpinned `Chain` lanes of `party` whose algorithm has a retirement time.
fn retiring_chain_lanes(model: &Model, dir: &Directory, party: &PartyId) -> Vec<DelegationId> {
    model
        .lanes_of(party)
        .into_iter()
        .filter(|(id, l)| {
            l.status == LaneStatus::Open
                && l.kind == LaneKind::Chain
                && !dir.is_pinned(id)
                && model.retirement_time(l.alg).is_some()
        })
        .map(|(id, _)| id)
        .collect()
}

/// A party the workload may act for: registered, hosted, with a usable lane, and with no
/// lane of a retiring algorithm left that a participant might pick.
fn ready(model: &Model, dir: &Directory, party: &PartyId) -> bool {
    model.is_registered(party)
        && dir.host_of(party).is_some()
        && !usable_lanes(model, dir, party).is_empty()
        && retiring_chain_lanes(model, dir, party).is_empty()
}

fn ready_parties(model: &Model, dir: &Directory) -> Vec<PartyId> {
    dir.hosted()
        .map(|(p, _)| *p)
        .filter(|p| ready(model, dir, p))
        .collect()
}

/// The workload generator. It is created once per run; whether the run schedules a
/// quantum day is decided then.
#[derive(Clone, Debug)]
pub struct Generator {
    quantum_day_planned: bool,
    quantum_day_scheduled: bool,
    reschedules: u64,
    steps: u64,
    min_notice_micros: u64,
}

impl Generator {
    pub fn new(rng: &mut SimRng, config: &Config) -> Generator {
        Generator {
            quantum_day_planned: rng.chance_ppm(QUANTUM_DAY_RUN_PPM),
            quantum_day_scheduled: false,
            reschedules: 0,
            steps: 0,
            min_notice_micros: config
                .quantum_day
                .min_notice_ms
                .saturating_mul(MICROS_PER_MS),
        }
    }

    /// Whether this run schedules a quantum day at all.
    pub fn plans_a_quantum_day(&self) -> bool {
        self.quantum_day_planned
    }

    /// A quantum day was scheduled on this domain by a fault; the workload schedules no
    /// second one.
    pub fn note_quantum_day(&mut self) {
        self.quantum_day_scheduled = true;
    }

    /// The steps taken so far.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// The next step: a kind possible in the model's present state, chosen by weight, with
    /// its arguments. `None` only when nothing at all is possible.
    pub fn next_step(&mut self, rng: &mut SimRng, model: &Model, dir: &Directory) -> Option<Step> {
        self.choose(rng, model, dir, None)
    }

    /// `next_step` for domain `network.at` of a world of several, where the network
    /// kinds are possible too.
    pub fn next_step_in(&mut self, rng: &mut SimRng, network: &Network<'_>) -> Option<Step> {
        let (model, dir) = (network.models[network.at], network.dirs[network.at]);
        self.choose(rng, model, dir, Some(network))
    }

    fn choose(
        &mut self,
        rng: &mut SimRng,
        model: &Model,
        dir: &Directory,
        network: Option<&Network<'_>>,
    ) -> Option<Step> {
        // A scheduled retirement first moves every party off the retiring lanes.
        if model.retirement_scheduled()
            && rng.chance_ppm(MIGRATION_PRIORITY_PPM)
            && let Some(step) = self.migration_step(rng, model, dir)
        {
            self.steps += 1;
            return Some(step);
        }
        let mut options: Vec<(StepKind, Vec<Step>)> = Vec::new();
        for kind in StepKind::ALL {
            let steps = match network {
                Some(n) if StepKind::NETWORK.contains(&kind) => n.options(kind),
                _ => self.options(kind, model, dir),
            };
            if !steps.is_empty() {
                options.push((kind, steps));
            }
        }
        let total: u64 = options.iter().map(|(k, _)| k.weight()).sum();
        if total == 0 {
            return None;
        }
        let mut pick = rng.below(total);
        for (kind, steps) in options {
            if pick < kind.weight() {
                let at = rng.below(steps.len() as u64) as usize;
                let step = match network {
                    Some(n) if StepKind::NETWORK.contains(&kind) => n.fill(rng, steps[at].clone()),
                    _ => self.fill(rng, dir, steps[at].clone()),
                };
                match step {
                    Step::ScheduleQuantumDay { .. } => self.quantum_day_scheduled = true,
                    Step::Reschedule { .. } => self.reschedules += 1,
                    _ => {}
                }
                self.steps += 1;
                return Some(step);
            }
            pick -= kind.weight();
        }
        None
    }

    /// After a retirement is scheduled: revoke a party's retiring lanes once it has
    /// another usable one, and give it a Static one first.
    fn migration_step(&self, rng: &mut SimRng, model: &Model, dir: &Directory) -> Option<Step> {
        let mut candidates = Vec::new();
        for (party, _) in dir.hosted() {
            if !model.is_registered(party) {
                continue;
            }
            let chains = retiring_chain_lanes(model, dir, party);
            if chains.is_empty() {
                continue;
            }
            let has_static = !usable_lanes(model, dir, party).is_empty();
            if has_static {
                candidates.push(Step::RevokeLane {
                    party: *party,
                    lane: chains[0],
                });
            } else {
                candidates.push(Step::CreateLanes {
                    party: *party,
                    kind: LaneKind::Static,
                    count: 1,
                    pinned_ttl_ms: None,
                });
            }
        }
        if candidates.is_empty() {
            return None;
        }
        let at = rng.below(candidates.len() as u64) as usize;
        Some(candidates[at].clone())
    }

    /// Every concrete step of `kind` that is possible now, with placeholder values for what
    /// the seed still chooses.
    fn options(&self, kind: StepKind, model: &Model, dir: &Directory) -> Vec<Step> {
        let now = dir.now();
        let parties: Vec<PartyId> = model.parties().iter().copied().collect();
        let ready = ready_parties(model, dir);
        let mut out = Vec::new();
        match kind {
            StepKind::RegisterParty => {
                for node in 0..dir.nodes() {
                    let held = dir.hosted().filter(|(_, n)| **n == node).count();
                    if held < MAX_PARTIES_PER_NODE {
                        out.push(Step::RegisterParty { node });
                    }
                }
            }
            StepKind::CreateLanes => {
                for (party, _) in dir.hosted() {
                    if !model.is_registered(party) {
                        continue;
                    }
                    let lanes = model.lanes_of(party);
                    let open = |kind: LaneKind, pinned: bool| {
                        lanes
                            .iter()
                            .filter(|(id, l)| {
                                l.status == LaneStatus::Open
                                    && l.kind == kind
                                    && dir.is_pinned(id) == pinned
                            })
                            .count()
                    };
                    if accepts_a_chain_lane(model) {
                        if open(LaneKind::Chain, false) < MAX_LANES_PER_PARTY {
                            out.push(Step::CreateLanes {
                                party: *party,
                                kind: LaneKind::Chain,
                                count: 1,
                                pinned_ttl_ms: None,
                            });
                        }
                        if open(LaneKind::Chain, true) < MAX_PINNED_LANES_PER_PARTY {
                            out.push(Step::CreateLanes {
                                party: *party,
                                kind: LaneKind::Chain,
                                count: 1,
                                pinned_ttl_ms: Some(PINNED_LANE_TTL_MS),
                            });
                        }
                    }
                    if open(LaneKind::Static, false) < MAX_LANES_PER_PARTY {
                        out.push(Step::CreateLanes {
                            party: *party,
                            kind: LaneKind::Static,
                            count: 1,
                            pinned_ttl_ms: None,
                        });
                    }
                }
            }
            StepKind::IssueIou => {
                for issuer in &ready {
                    for owner in &parties {
                        out.push(Step::IssueIou {
                            issuer: *issuer,
                            owner: *owner,
                            amount: 0,
                        });
                    }
                }
            }
            StepKind::Transfer => {
                for iou in model.ious() {
                    if ready.contains(&iou.owner) && !dir.contract_tainted(&iou.id) {
                        for new_owner in parties.iter().filter(|p| **p != iou.owner) {
                            out.push(Step::Transfer {
                                actor: iou.owner,
                                contract: iou.id,
                                new_owner: *new_owner,
                            });
                        }
                    }
                }
            }
            StepKind::Redeem => {
                for iou in model.ious() {
                    if ready.contains(&iou.owner) && !dir.contract_tainted(&iou.id) {
                        out.push(Step::Redeem {
                            actor: iou.owner,
                            contract: iou.id,
                        });
                    }
                }
            }
            StepKind::TreasuryCreate => {
                if model.treasuries().len() < MAX_TREASURIES && ready.len() >= 3 {
                    for (i, treasury_party) in ready.iter().enumerate() {
                        let members: Vec<PartyId> = ready
                            .iter()
                            .enumerate()
                            .filter(|(j, _)| *j != i)
                            .map(|(_, p)| *p)
                            .take(MAX_MEMBERS)
                            .collect();
                        out.push(Step::TreasuryCreate {
                            treasury_party: *treasury_party,
                            members,
                            threshold: 0,
                        });
                    }
                }
            }
            StepKind::Propose => {
                if model.proposals().len() < MAX_PROPOSALS {
                    for (id, c) in model.treasuries() {
                        if dir.contract_tainted(&id) {
                            continue;
                        }
                        if let ModelContract::Treasury { members, .. } = c {
                            for member in members.iter().filter(|m| ready.contains(m)) {
                                for owner in &parties {
                                    out.push(Step::Propose {
                                        member: *member,
                                        treasury: id,
                                        owner: *owner,
                                        amount: 0,
                                        expires_at: 0,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            StepKind::Approve => {
                for (id, c) in model.proposals() {
                    if dir.contract_tainted(&id) {
                        continue;
                    }
                    if let ModelContract::Proposal {
                        members, approvals, ..
                    } = c
                    {
                        for member in members
                            .iter()
                            .filter(|m| ready.contains(m) && !approvals.contains(m))
                        {
                            out.push(Step::Approve {
                                member: *member,
                                proposal: id,
                            });
                        }
                    }
                }
            }
            StepKind::Execute => {
                let guard = dir.guard();
                for (id, c) in model.proposals() {
                    if dir.contract_tainted(&id) {
                        continue;
                    }
                    if let ModelContract::Proposal {
                        members,
                        expires_at,
                        ..
                    } = c
                    {
                        // Not so close to the deadline that the record time decides.
                        if expires_at.abs_diff(now) <= guard {
                            continue;
                        }
                        for member in members.iter().filter(|m| ready.contains(m)) {
                            out.push(Step::Execute {
                                member: *member,
                                proposal: id,
                                at: now,
                            });
                        }
                    }
                }
            }
            StepKind::RevokeLane => {
                if !model.retirement_scheduled() {
                    for party in &ready {
                        let usable = usable_lanes(model, dir, party);
                        if usable.len() >= 2 {
                            out.push(Step::RevokeLane {
                                party: *party,
                                lane: usable[0],
                            });
                        }
                    }
                }
            }
            StepKind::ScheduleQuantumDay => {
                if self.quantum_day_planned
                    && model.has_classical_algs()
                    && !self.quantum_day_scheduled
                    && !model.retirement_scheduled()
                    && self.steps >= QUANTUM_DAY_MIN_STEPS
                {
                    out.push(Step::ScheduleQuantumDay {
                        effective: 0,
                        issued_at: now,
                        notice_micros: self.min_notice_micros,
                    });
                }
            }
            StepKind::WrongParty => {
                for iou in model.ious().iter().filter(|i| !dir.contract_tainted(&i.id)) {
                    for actor in ready.iter().filter(|p| **p != iou.owner) {
                        out.push(Step::WrongParty {
                            actor: *actor,
                            contract: iou.id,
                        });
                    }
                }
            }
            StepKind::SpentKey => {
                for (party, _) in dir.hosted().filter(|(p, _)| !dir.party_tainted(p)) {
                    for (id, l) in model.lanes_of(party) {
                        if l.kind == LaneKind::Chain
                            && l.status == LaneStatus::Open
                            && !l.unknown
                            && l.uses >= 1
                            && l.not_before <= now
                        {
                            out.push(Step::SpentKey {
                                party: *party,
                                lane: id,
                                index: 0,
                            });
                        }
                    }
                }
            }
            StepKind::ExpiredWindow => {
                let guard = DEADLINE_GUARD_MS * MICROS_PER_MS;
                for (party, _) in dir.hosted() {
                    for (id, l) in model.lanes_of(party) {
                        if dir.is_pinned(&id)
                            && !dir.lane_tainted(&id)
                            && l.status == LaneStatus::Open
                            && !l.unknown
                            && l.kind == LaneKind::Chain
                            && l.not_after.saturating_add(guard) < now
                        {
                            out.push(Step::ExpiredWindow {
                                party: *party,
                                lane: id,
                            });
                        }
                    }
                }
            }
            StepKind::RevokedLane => {
                for (party, _) in dir.hosted() {
                    for (id, l) in model.lanes_of(party) {
                        if l.status == LaneStatus::Revoked && !l.unknown && !dir.lane_tainted(&id) {
                            out.push(Step::RevokedLane {
                                party: *party,
                                lane: id,
                            });
                        }
                    }
                }
            }
            StepKind::ClassicalAfterCutover => {
                if model.retirement_scheduled() {
                    let guard = dir.guard();
                    for (party, _) in dir.hosted().filter(|(p, _)| !dir.party_tainted(p)) {
                        for (id, l) in model.lanes_of(party) {
                            if l.kind == LaneKind::Chain
                                && model.retired_at(l.alg, now)
                                && l.status == LaneStatus::Open
                                && !l.unknown
                                && !dir.lane_tainted(&id)
                                && l.not_before <= now
                                && now.saturating_add(guard) <= l.not_after
                            {
                                out.push(Step::ClassicalAfterCutover {
                                    party: *party,
                                    lane: id,
                                });
                            }
                        }
                    }
                }
            }
            StepKind::MalformedBytes => out.push(Step::MalformedBytes { bytes: Vec::new() }),
            StepKind::Sunset
            | StepKind::Reschedule
            | StepKind::DelegateEach
            | StepKind::UnacceptedDelegation => self.algorithm_options(kind, model, dir, &mut out),
            // Network kinds need every domain: `Network::options`.
            StepKind::Link
            | StepKind::Unlink
            | StepKind::Relink
            | StepKind::Relay
            | StepKind::Unassign
            | StepKind::Assign
            | StepKind::Reclaim
            | StepKind::SwapCreate
            | StepKind::Settle
            | StepKind::Renew => {}
        }
        out
    }

    /// The steps of the `ALGORITHM` kinds: none on a version-1 domain.
    fn algorithm_options(
        &self,
        kind: StepKind,
        model: &Model,
        dir: &Directory,
        out: &mut Vec<Step>,
    ) {
        let Some(params) = model.params().filter(|p| p.version == 2) else {
            return;
        };
        let now = dir.now();
        // Not so close to a retirement that the record time decides.
        if model.retirement_near(now, dir.guard()) {
            return;
        }
        let classical: Vec<u8> = model
            .classical_algs()
            .into_iter()
            .map(|a| a.to_u8())
            .collect();
        let notice = self.min_notice_micros;
        let hosted: Vec<PartyId> = dir
            .hosted()
            .map(|(p, _)| *p)
            .filter(|p| model.is_registered(p))
            .collect();
        match kind {
            // An algorithm in service, or one already retired, which is a duplicate.
            StepKind::Sunset if self.steps >= SUNSET_MIN_STEPS => {
                for alg in classical {
                    if model.retirement_time(alg).is_none() || model.retired_at(alg, now) {
                        out.push(Step::Sunset {
                            affected: vec![alg],
                            effective: 0,
                            issued_at: now,
                            notice_micros: notice,
                        });
                    }
                }
            }
            StepKind::Reschedule if self.reschedules < MAX_RESCHEDULES => {
                for alg in classical {
                    if model.retirement_time(alg).is_some() && !model.retired_at(alg, now) {
                        out.push(Step::Reschedule {
                            affected: vec![alg],
                            effective: 0,
                            issued_at: now,
                            notice_micros: notice,
                        });
                    }
                }
            }
            StepKind::DelegateEach => {
                for party in hosted {
                    let open = model
                        .lanes_of(&party)
                        .into_iter()
                        .filter(|(_, l)| l.status == LaneStatus::Open)
                        .count();
                    if open <= MAX_LANES_BEFORE_EACH {
                        out.push(Step::DelegateEach { party });
                    }
                }
            }
            StepKind::UnacceptedDelegation => {
                for party in hosted {
                    for (lane, role) in [
                        (LaneKind::Chain, Role::ChainLane),
                        (LaneKind::Static, Role::StaticLane),
                    ] {
                        let unlisted = AlgId::ALL
                            .into_iter()
                            .filter(|a| a.role() == role && !params.accepts(role, *a))
                            .map(AlgId::to_u8);
                        for alg in unlisted.chain([NO_ROW]) {
                            out.push(Step::UnacceptedDelegation {
                                party,
                                kind: lane,
                                alg,
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// A retirement time that still gives the notice at whatever record time the record
    /// is sequenced: earlier or later than a pending one, as the seed has it.
    fn effective_after(&self, rng: &mut SimRng, dir: &Directory) -> u64 {
        dir.now()
            .saturating_add(self.min_notice_micros)
            .saturating_add(dir.guard())
            .saturating_add(rng.below(SUNSET_MARGIN_MS) * MICROS_PER_MS)
    }

    /// Fill in the values the seed chooses.
    fn fill(&self, rng: &mut SimRng, dir: &Directory, step: Step) -> Step {
        let now = dir.now();
        match step {
            Step::IssueIou { issuer, owner, .. } => Step::IssueIou {
                issuer,
                owner,
                amount: 1 + rng.below(MAX_AMOUNT),
            },
            Step::TreasuryCreate {
                treasury_party,
                members,
                ..
            } => {
                // Between two members and all of those offered.
                let want = 2 + rng.below((members.len().saturating_sub(1)) as u64) as usize;
                let members: Vec<PartyId> =
                    members.into_iter().take(want.min(MAX_MEMBERS)).collect();
                let threshold = 1 + rng.below(members.len() as u64) as u32;
                Step::TreasuryCreate {
                    treasury_party,
                    members,
                    threshold,
                }
            }
            Step::Propose {
                member,
                treasury,
                owner,
                ..
            } => {
                let ttl_ms = if rng.chance_ppm(SHORT_PROPOSAL_PPM) {
                    PROPOSAL_EXPIRY_SHORT_MS
                } else {
                    PROPOSAL_EXPIRY_LONG_MS
                };
                Step::Propose {
                    member,
                    treasury,
                    owner,
                    amount: 1 + rng.below(MAX_AMOUNT),
                    expires_at: now.saturating_add(ttl_ms * MICROS_PER_MS),
                }
            }
            Step::ScheduleQuantumDay {
                issued_at,
                notice_micros,
                ..
            } => Step::ScheduleQuantumDay {
                effective: now
                    .saturating_add(self.min_notice_micros)
                    .saturating_add(rng.below(QUANTUM_DAY_MARGIN_MS) * MICROS_PER_MS),
                issued_at,
                notice_micros,
            },
            Step::Sunset {
                affected,
                issued_at,
                notice_micros,
                ..
            } => Step::Sunset {
                affected,
                effective: self.effective_after(rng, dir),
                issued_at,
                notice_micros,
            },
            Step::Reschedule {
                affected,
                issued_at,
                notice_micros,
                ..
            } => Step::Reschedule {
                affected,
                effective: self.effective_after(rng, dir),
                issued_at,
                notice_micros,
            },
            Step::SpentKey { party, lane, .. } => Step::SpentKey {
                party,
                lane,
                // Filled by the caller from the lane's uses: index 1 is always spent.
                index: 1,
            },
            Step::MalformedBytes { .. } => {
                let len = 1 + rng.below(MAX_MALFORMED_BYTES) as usize;
                let mut bytes = vec![0u8; len];
                rng.fill(&mut bytes);
                // A first byte that names no envelope variant, so it is never decodable.
                bytes[0] = bytes[0].max(u8::MAX / 2);
                Step::MalformedBytes { bytes }
            }
            other => other,
        }
    }
}
