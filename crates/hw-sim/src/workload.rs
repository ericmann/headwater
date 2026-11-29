// SPDX-License-Identifier: Apache-2.0

//! The seeded workload: which step to take next, given what the model says is possible.
//! Every weight and bound is a named constant here or comes from `Config`; none of them
//! is a SPEC 5 tunable.

use crate::model::{LaneKind, Model, ModelContract};
use crate::rng::SimRng;
use hw_types::config::Config;
use hw_types::ids::{ContractId, DelegationId, PartyId};
use hw_types::records::LaneStatus;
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
}

impl StepKind {
    pub const ALL: [StepKind; 17] = [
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
                // Once a quantum day is scheduled a classical lane is not relied on.
                && (l.kind == LaneKind::Static || model.quantum_day().is_none())
                && l.not_before <= now
                && now.saturating_add(guard) <= l.not_after
                && l.uses.saturating_add(1) < l.max_uses
        })
        .map(|(id, _)| id)
        .collect()
}

/// Open, unpinned `Chain` lanes of `party`.
fn open_chain_lanes(model: &Model, dir: &Directory, party: &PartyId) -> Vec<DelegationId> {
    model
        .lanes_of(party)
        .into_iter()
        .filter(|(id, l)| {
            l.status == LaneStatus::Open && l.kind == LaneKind::Chain && !dir.is_pinned(id)
        })
        .map(|(id, _)| id)
        .collect()
}

/// A party the workload may act for: registered, hosted, with a usable lane, and, once a
/// quantum day is scheduled, with no classical lane left that a participant might pick.
fn ready(model: &Model, dir: &Directory, party: &PartyId) -> bool {
    model.is_registered(party)
        && dir.host_of(party).is_some()
        && !usable_lanes(model, dir, party).is_empty()
        && (model.quantum_day().is_none() || open_chain_lanes(model, dir, party).is_empty())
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
    steps: u64,
    min_notice_micros: u64,
}

impl Generator {
    pub fn new(rng: &mut SimRng, config: &Config) -> Generator {
        Generator {
            quantum_day_planned: rng.chance_ppm(QUANTUM_DAY_RUN_PPM),
            quantum_day_scheduled: false,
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

    /// The steps taken so far.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// The next step: a kind possible in the model's present state, chosen by weight, with
    /// its arguments. `None` only when nothing at all is possible.
    pub fn next_step(&mut self, rng: &mut SimRng, model: &Model, dir: &Directory) -> Option<Step> {
        // A pending quantum day first moves every party to Static lanes.
        if model.quantum_day().is_some()
            && rng.chance_ppm(MIGRATION_PRIORITY_PPM)
            && let Some(step) = self.migration_step(rng, model, dir)
        {
            self.steps += 1;
            return Some(step);
        }
        let mut options: Vec<(StepKind, Vec<Step>)> = Vec::new();
        for kind in StepKind::ALL {
            let steps = self.options(kind, model, dir);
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
                let step = self.fill(rng, dir, steps[at].clone());
                if matches!(step, Step::ScheduleQuantumDay { .. }) {
                    self.quantum_day_scheduled = true;
                }
                self.steps += 1;
                return Some(step);
            }
            pick -= kind.weight();
        }
        None
    }

    /// After a quantum day is scheduled: revoke a party's classical lanes once it has a
    /// Static one, and give it a Static one first.
    fn migration_step(&self, rng: &mut SimRng, model: &Model, dir: &Directory) -> Option<Step> {
        let mut candidates = Vec::new();
        for (party, _) in dir.hosted() {
            if !model.is_registered(party) {
                continue;
            }
            let chains = open_chain_lanes(model, dir, party);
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
        let cutover = model.quantum_day_effective_at(now);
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
                    if model.quantum_day().is_none() {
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
                if model.quantum_day().is_none() {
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
                    && !self.quantum_day_scheduled
                    && model.quantum_day().is_none()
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
                if cutover {
                    let guard = dir.guard();
                    for (party, _) in dir.hosted().filter(|(p, _)| !dir.party_tainted(p)) {
                        for (id, l) in model.lanes_of(party) {
                            if l.kind == LaneKind::Chain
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
        }
        out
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
