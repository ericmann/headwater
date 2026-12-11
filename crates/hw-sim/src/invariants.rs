// SPDX-License-Identifier: Apache-2.0

//! Invariants I1 to I7 of SPEC 6.3, I9 to I12 of SPEC 6.6 and I13 and I14 of 0.4
//! SPEC 6.4. Each check takes an
//! observation and returns the violation it finds. I8 (no step panics) lives in the
//! runner. I9 to I11 look across domains, at states replayed from their logs.

use crate::model::{LaneKind, Model};
use crate::oracle::Expect;
use crate::runner::{FaultRecord, Intent, Violation};
use crate::workload::{Step, StepKind};
use hw_contracts::iou::{IouArgs, decode_args};
use hw_crypto::hash::h;
use hw_crypto::registry::verify_attestation;
use hw_ledger::evidence::{try_evidence, verify_evidence};
use hw_ledger::hashes::{batch_hash, reassignment_id};
use hw_ledger::state::genesis_state_of;
use hw_ledger::{Applier, InboundDecision, State};
use hw_types::alg::{AlgId, Role};
use hw_types::batch::{Batch, Entry, Evidence};
use hw_types::canon::{Writer, from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::{DomainGenesis, DomainParams};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope};
use hw_types::reject::{Outcome, Reject};
use hw_types::tags;
use std::collections::{BTreeMap, BTreeSet};

/// What one participant shows after syncing.
#[derive(Clone, Debug)]
pub struct NodeView {
    pub index: usize,
    /// The height it has replayed.
    pub height: u64,
    /// The `state_digest` it reports for that height.
    pub digest: [u8; 32],
    pub halted: bool,
    /// Its store of active contracts.
    pub contracts: Vec<Contract>,
}

fn violation(invariant: &str, height: Option<u64>, detail: String) -> Violation {
    Violation {
        invariant: invariant.to_string(),
        step: None,
        height,
        detail,
    }
}

/// `H("hw/state/v1", canonical list of active contracts ordered by id)`, computed here.
pub fn recompute_digest(contracts: &[Contract]) -> [u8; 32] {
    let mut sorted: Vec<&Contract> = contracts.iter().collect();
    sorted.sort_by_key(|c| c.id);
    let mut w = Writer::new();
    w.count(sorted.len());
    for c in sorted {
        w.put(c);
    }
    h(tags::STATE, &w.finish())
}

/// I1: every participant that has replayed height `h` reports the digest in the header at
/// `h`, none has halted, and the digest recomputed from its contract store is the header's.
/// `headers[h - 1]` is the state digest of the header at height `h`.
pub fn check_i1(headers: &[[u8; 32]], nodes: &[NodeView]) -> Option<Violation> {
    for n in nodes {
        if n.halted {
            return Some(violation(
                "I1",
                Some(n.height),
                format!("participant {} has halted at height {}", n.index, n.height),
            ));
        }
        if n.height == 0 {
            continue;
        }
        let Some(want) = headers.get(n.height as usize - 1) else {
            return Some(violation(
                "I1",
                Some(n.height),
                format!("participant {} is ahead of the log", n.index),
            ));
        };
        if n.digest != *want {
            return Some(violation(
                "I1",
                Some(n.height),
                format!(
                    "participant {} reports a digest that is not the header's",
                    n.index
                ),
            ));
        }
        if recompute_digest(&n.contracts) != *want {
            return Some(violation(
                "I1",
                Some(n.height),
                format!(
                    "the digest recomputed from participant {}'s contracts is not the header's",
                    n.index
                ),
            ));
        }
    }
    None
}

/// I3: for each issuer, the amounts of the active `Iou` contracts in a synced participant's
/// store add up to the model's issued minus redeemed.
pub fn check_i3(model: &Model, node: &NodeView) -> Option<Violation> {
    let mut sums: BTreeMap<PartyId, u64> = BTreeMap::new();
    for c in node.contracts.iter().filter(|c| c.template == "Iou") {
        match decode_args::<IouArgs>(&c.args) {
            Ok(args) => {
                let slot = sums.entry(args.issuer).or_insert(0);
                *slot = slot.saturating_add(args.amount);
            }
            Err(_) => {
                return Some(violation(
                    "I3",
                    Some(node.height),
                    format!("participant {} holds an undecodable Iou", node.index),
                ));
            }
        }
    }
    let issuers: BTreeSet<PartyId> = sums
        .keys()
        .copied()
        .chain(model.parties().iter().copied())
        .collect();
    for issuer in issuers {
        let have = sums.get(&issuer).copied().unwrap_or(0);
        let want = model.supply(&issuer);
        if have != want {
            return Some(violation(
                "I3",
                Some(node.height),
                format!(
                    "participant {} holds {have} of an issuer's Iou, the model says {want}",
                    node.index
                ),
            ));
        }
    }
    None
}

/// I2's memory: per lane, the last accepted index and the keys already revealed.
#[derive(Clone, Debug, Default)]
pub struct IndexBook {
    last: BTreeMap<DelegationId, u64>,
    revealed: BTreeSet<(DelegationId, Vec<u8>)>,
}

impl IndexBook {
    pub fn new() -> IndexBook {
        IndexBook::default()
    }

    /// I2: no revealed key and no index is accepted twice on a lane, and accepted indexes
    /// are strictly increasing. Only `Chain` lanes have indexes. `model` is consulted for
    /// the lane kind and must already know the lanes of `entries`.
    pub fn check(&mut self, model: &Model, height: u64, entries: &[Entry]) -> Option<Violation> {
        for e in entries {
            let Envelope::Submission(s) = &e.envelope else {
                continue;
            };
            if e.outcome() != Some(Outcome::Accepted) {
                continue;
            }
            for a in &s.authorizations {
                let chain = model
                    .lane(&a.delegation_id)
                    .is_some_and(|l| l.kind == LaneKind::Chain);
                if !chain {
                    continue;
                }
                if !self.revealed.insert((a.delegation_id, a.pk.clone())) {
                    return Some(violation(
                        "I2",
                        Some(height),
                        format!("a key was accepted twice on a lane (index {})", a.index),
                    ));
                }
                if let Some(last) = self.last.get(&a.delegation_id)
                    && a.index <= *last
                {
                    return Some(violation(
                        "I2",
                        Some(height),
                        format!(
                            "index {} was accepted after index {} on one lane",
                            a.index, last
                        ),
                    ));
                }
                self.last.insert(a.delegation_id, a.index);
            }
        }
        None
    }
}

/// I5: after a domain's quantum day is effective, which is when every classical algorithm
/// it accepts is retired (PROTO 9), no accepted entry is authorized by a classical lane.
pub fn check_i5(model: &Model, height: u64, entries: &[Entry]) -> Option<Violation> {
    for e in entries {
        let Envelope::Submission(s) = &e.envelope else {
            continue;
        };
        if e.outcome() != Some(Outcome::Accepted) || !model.quantum_day_effective_at(e.record_time)
        {
            continue;
        }
        for a in &s.authorizations {
            let classical = model
                .lane(&a.delegation_id)
                .and_then(|l| AlgId::from_u8(l.alg))
                .is_some_and(|alg| alg.is_classical());
            if classical {
                return Some(violation(
                    "I5",
                    Some(height),
                    "a classical lane authorized an accepted entry after the quantum day"
                        .to_string(),
                ));
            }
        }
    }
    None
}

/// I13: nothing a domain accepts is authorized, rooted or attested under an algorithm its
/// genesis does not list. `model` has observed `batch`.
pub fn check_i13(params: &DomainParams, model: &Model, batch: &Batch) -> Option<Violation> {
    let height = batch.header.height;
    let fail = |detail: &str| Some(violation("I13", Some(height), detail.to_string()));
    let listed = |role: Role, id: u8| AlgId::from_u8(id).is_some_and(|a| params.accepts(role, a));
    if !verify_attestation(
        params.ordering_alg,
        &params.ordering_pk,
        &batch_hash(&batch.header),
        &batch.attestation,
    ) {
        return fail("a batch is not attested under the ordering algorithm of the genesis");
    }
    for e in &batch.entries {
        if e.outcome() != Some(Outcome::Accepted) {
            continue;
        }
        match &e.envelope {
            Envelope::PartyRegistration(r) if !listed(Role::Root, r.root_alg) => {
                return fail("a party was registered under an unlisted root algorithm");
            }
            Envelope::Delegation(d) => {
                let ok = match &d.kind {
                    DelegationKind::Chain { alg, .. } => listed(Role::ChainLane, *alg),
                    DelegationKind::Static { alg, .. } => listed(Role::StaticLane, *alg),
                };
                if !ok {
                    return fail("a lane of an unlisted algorithm was delegated");
                }
            }
            Envelope::Submission(s) => {
                for a in &s.authorizations {
                    let ok = model.lane(&a.delegation_id).is_none_or(|l| match l.kind {
                        LaneKind::Chain => listed(Role::ChainLane, l.alg),
                        LaneKind::Static => listed(Role::StaticLane, l.alg),
                    });
                    if !ok {
                        return fail("a lane of an unlisted algorithm authorized an entry");
                    }
                }
            }
            _ => {}
        }
    }
    None
}

/// I14, first half: no accepted entry is authorized on a lane of an algorithm retired at
/// its record time.
pub fn check_i14(model: &Model, height: u64, entries: &[Entry]) -> Option<Violation> {
    for e in entries {
        let Envelope::Submission(s) = &e.envelope else {
            continue;
        };
        if e.outcome() != Some(Outcome::Accepted) {
            continue;
        }
        for a in &s.authorizations {
            let retired = model
                .lane(&a.delegation_id)
                .is_some_and(|l| model.retired_at(l.alg, e.record_time));
            if retired {
                return Some(violation(
                    "I14",
                    Some(height),
                    "a lane of a retired algorithm authorized an accepted entry".to_string(),
                ));
            }
        }
    }
    None
}

/// I14, second half: every entry accepted on a lane before that lane's algorithm was
/// retired stays accepted when the log is replayed from genesis. The state digest holds
/// nothing about algorithms (D11), so only a replay can say so.
pub fn check_i14_replay(
    genesis: &DomainGenesis,
    config: &Config,
    applier: &dyn Applier,
    batches: &[Batch],
) -> Option<Violation> {
    let unusable = |e: String| Some(violation("I14", None, format!("the genesis: {e}")));
    let mut model = match Model::for_genesis(genesis.version(), &genesis.canonical_bytes()) {
        Ok(model) => model,
        Err(e) => return unusable(e),
    };
    let mut state = match genesis_state_of(genesis, config) {
        Ok(state) => state,
        Err(e) => return unusable(e.to_string()),
    };
    for e in batches.iter().flat_map(|b| &b.entries) {
        if let Some(outcome) = e.outcome() {
            model.observe(e.record_time, &e.envelope, outcome);
        }
    }
    for b in batches {
        for e in &b.entries {
            let got = applier.apply(&mut state, e.record_time, &e.envelope);
            let Envelope::Submission(s) = &e.envelope else {
                continue;
            };
            let before_a_retirement = s.authorizations.iter().any(|a| {
                model
                    .lane(&a.delegation_id)
                    .and_then(|l| model.retirement_time(l.alg))
                    .is_some_and(|t| e.record_time < t)
            });
            if before_a_retirement
                && e.outcome() == Some(Outcome::Accepted)
                && got != Outcome::Accepted
            {
                return Some(violation(
                    "I14",
                    Some(b.header.height),
                    format!("an entry accepted before a retirement replays as {got}"),
                ));
            }
        }
    }
    None
}

/// I6 with the verifier given: the bundle for `index` verifies, and the same bundle with
/// bit `flip % (8 * len)` flipped in its canonical bytes does not.
pub fn check_i6_with(
    batch: &Batch,
    index: u32,
    flip: u64,
    verifies: &dyn Fn(&[u8]) -> bool,
) -> Option<Violation> {
    let height = batch.header.height;
    let Some(evidence) = try_evidence(batch, index) else {
        return Some(violation(
            "I6",
            Some(height),
            format!("no evidence for entry {index}"),
        ));
    };
    let bytes = to_bytes(&evidence);
    if !verifies(&bytes) {
        return Some(violation(
            "I6",
            Some(height),
            format!("the evidence for entry {index} does not verify"),
        ));
    }
    let bit = (flip % (bytes.len() as u64 * 8)) as usize;
    let mut flipped = bytes;
    flipped[bit / 8] ^= 1 << (bit % 8);
    if verifies(&flipped) {
        return Some(violation(
            "I6",
            Some(height),
            format!("the evidence for entry {index} still verifies with bit {bit} flipped"),
        ));
    }
    None
}

/// I6: the bundle decodes and verifies under the ordering key of a version-1 domain.
pub fn check_i6(batch: &Batch, index: u32, flip: u64, ordering_pk: &[u8]) -> Option<Violation> {
    check_i6_under(batch, index, flip, hw_types::alg::V1_ORDERING, ordering_pk)
}

/// `check_i6` under the ordering row the domain's genesis names.
pub fn check_i6_under(
    batch: &Batch,
    index: u32,
    flip: u64,
    ordering_alg: AlgId,
    ordering_pk: &[u8],
) -> Option<Violation> {
    check_i6_with(batch, index, flip, &|bytes| {
        from_bytes::<Evidence>(bytes, u32::MAX)
            .map(|e| verify_evidence(&e, ordering_alg, ordering_pk).is_ok())
            .unwrap_or(false)
    })
}

/// I4: replay the whole log from genesis through `applier`; every recorded outcome must
/// be the one the replay gives.
pub fn check_i4(
    genesis: &DomainGenesis,
    config: &Config,
    applier: &dyn Applier,
    batches: &[Batch],
) -> Option<Violation> {
    let mut state = match genesis_state_of(genesis, config) {
        Ok(state) => state,
        Err(e) => {
            return Some(violation(
                "I4",
                None,
                format!("the genesis is not usable: {e}"),
            ));
        }
    };
    for b in batches {
        for (i, e) in b.entries.iter().enumerate() {
            let got = applier.apply(&mut state, e.record_time, &e.envelope);
            if e.outcome() != Some(got) {
                return Some(violation(
                    "I4",
                    Some(b.header.height),
                    format!(
                        "entry {i} was recorded as outcome {} but a replay gives {}",
                        e.outcome,
                        got.to_u8()
                    ),
                ));
            }
        }
    }
    None
}

/// A step that submits one command to the ledger.
pub fn is_command(kind: StepKind) -> bool {
    matches!(
        kind,
        StepKind::IssueIou
            | StepKind::Transfer
            | StepKind::Redeem
            | StepKind::TreasuryCreate
            | StepKind::Propose
            | StepKind::Approve
            | StepKind::Execute
    )
}

/// I7: after the drain, every intent expected to be accepted was accepted exactly once
/// across its submission ids (following `resubmitted`), or not at all with a fault recorded
/// against its step; an intent expected to be rejected was never accepted and, where
/// sequenced, carries the expected code; one expected to be refused at intake is in no batch.
pub fn check_i7(
    intents: &[Intent],
    entries: &[Entry],
    faults: &[FaultRecord],
    resubmitted: &BTreeMap<SubmissionId, SubmissionId>,
) -> Option<Violation> {
    let mut by_id: BTreeMap<SubmissionId, Vec<u8>> = BTreeMap::new();
    let mut multi_party: BTreeSet<SubmissionId> = BTreeSet::new();
    for e in entries {
        if let Envelope::Submission(s) = &e.envelope {
            by_id.entry(s.submission_id).or_default().push(e.outcome);
            let parties: BTreeSet<_> = s.authorizations.iter().map(|a| a.party).collect();
            if parties.len() > 1 {
                multi_party.insert(s.submission_id);
            }
        }
    }
    let fail = |intent: &Intent, detail: String| {
        Some(Violation {
            invariant: "I7".to_string(),
            step: Some(intent.step_no),
            height: None,
            detail: format!("step {} ({:?}): {detail}", intent.step_no, intent.kind),
        })
    };
    for intent in intents {
        // The submission ids this step led to, following every resubmission.
        let mut ids = Vec::new();
        let mut chains: Vec<Vec<SubmissionId>> = Vec::new();
        for first in &intent.submissions {
            let mut at = *first;
            let mut chain = vec![at];
            let mut hops = 0;
            while let Some(next) = resubmitted.get(&at) {
                at = *next;
                chain.push(at);
                hops += 1;
                if hops > resubmitted.len() {
                    break;
                }
            }
            ids.extend(chain.iter().copied());
            chains.push(chain);
        }
        let accepted: usize = ids
            .iter()
            .map(|id| {
                by_id
                    .get(id)
                    .map_or(0, |v| v.iter().filter(|o| **o == 0).count())
            })
            .sum();
        let faulted = faults.iter().any(|f| f.step_no == intent.step_no);
        match &intent.expect {
            Expect::Accepted => {
                if accepted > 1 {
                    return fail(intent, format!("accepted {accepted} times"));
                }
                // In a run with faults, a command whose every send was refused for a
                // lane-level reason (a revealed key that does not match the open commitment)
                // met a lane an injected fault had put out of step: the participant does not
                // re-sign a submission assembled from several parties' links. Only a
                // sequenced submission carrying authorizations from more than one party
                // is excused.
                let desynced = !faults.is_empty()
                    && ids.iter().any(|id| multi_party.contains(id))
                    && ids.iter().any(|id| by_id.contains_key(id))
                    && ids.iter().all(|id| {
                        by_id.get(id).is_none_or(|v| {
                            v.iter().all(|o| {
                                *o == Outcome::Rejected(Reject::CommitmentMismatch).to_u8()
                            })
                        })
                    });
                if accepted == 0
                    && !faulted
                    && !desynced
                    && (is_command(intent.kind) || !intent.submissions.is_empty())
                {
                    return fail(
                        intent,
                        "expected to be accepted, never was, and no fault was injected".to_string(),
                    );
                }
            }
            Expect::Rejected(want) => {
                if accepted > 0 {
                    return fail(
                        intent,
                        "expected to be rejected but was accepted".to_string(),
                    );
                }
                // A fault recorded against the step may move it to a later state of the
                // ledger, where another rule rejects it first; it is still never accepted.
                // Otherwise the verdict is the last sequenced submission of the chain: a
                // lane-level rejection of the first send is followed by a resubmission.
                if faulted {
                    continue;
                }
                for chain in &chains {
                    let last = chain.iter().rev().find_map(|id| by_id.get(id));
                    if let Some(outcomes) = last
                        && let Some(got) = outcomes.first()
                        && *got != Outcome::Rejected(*want).to_u8()
                    {
                        return fail(
                            intent,
                            format!(
                                "expected outcome {} but the log has {got}",
                                Outcome::Rejected(*want).to_u8()
                            ),
                        );
                    }
                }
            }
            Expect::RefusedAtIntake => {
                if intent.refused_at_intake != Some(true) {
                    return fail(intent, "the bytes were not refused at intake".to_string());
                }
                if let Step::MalformedBytes { bytes } = &intent.step
                    && entries.iter().any(|e| to_bytes(&e.envelope) == *bytes)
                {
                    return fail(intent, "refused bytes appear in a batch".to_string());
                }
            }
        }
    }
    None
}

/// I9: a contract id is active on at most one domain.
pub fn check_i9(states: &[&State]) -> Option<Violation> {
    let mut holder: BTreeMap<ContractId, usize> = BTreeMap::new();
    for (d, state) in states.iter().enumerate() {
        for id in state.contracts.keys() {
            if let Some(other) = holder.insert(*id, d) {
                return Some(violation(
                    "I9",
                    None,
                    format!(
                        "contract {} is active on d{other} and on d{d}",
                        hw_types::hexfmt::encode(&id.0)
                    ),
                ));
            }
        }
    }
    None
}

/// What I10 and I11 remember: where each reassignment went, what its target has
/// decided, and which are still held by their source.
#[derive(Clone, Debug, Default)]
pub struct DecisionBook {
    targets: BTreeMap<ReassignmentId, DomainId>,
    decided: BTreeMap<(DomainId, ReassignmentId), InboundDecision>,
    outstanding: BTreeSet<(DomainId, ReassignmentId)>,
}

impl DecisionBook {
    pub fn new() -> DecisionBook {
        DecisionBook::default()
    }

    /// Learn each accepted `Unassign`'s target.
    pub fn observe(&mut self, entries: &[Entry]) {
        for e in entries {
            let Envelope::Submission(s) = &e.envelope else {
                continue;
            };
            if let Command::Unassign {
                contract_id,
                target,
                ..
            } = &s.command
                && e.outcome() == Some(Outcome::Accepted)
            {
                let id = reassignment_id(&s.domain, target, contract_id, e.record_time);
                self.targets.insert(id, *target);
            }
        }
    }

    fn target_decision(&self, states: &[&State], id: &ReassignmentId) -> Option<InboundDecision> {
        let target = self.targets.get(id)?;
        states
            .iter()
            .find(|s| s.domain == *target)
            .and_then(|s| s.inbound.get(id).copied())
    }

    /// I10: for every `reassignment_id` the target's decision, once made, never changes;
    /// and the source reactivated the contract only if that decision is `Refused`.
    pub fn check_i10(&mut self, states: &[&State]) -> Option<Violation> {
        let fail = |detail: String| Some(violation("I10", None, detail));
        for state in states {
            for (id, decision) in &state.inbound {
                self.decided.entry((state.domain, *id)).or_insert(*decision);
            }
        }
        for ((domain, id), decision) in &self.decided {
            let now = states
                .iter()
                .find(|s| s.domain == *domain)
                .and_then(|s| s.inbound.get(id));
            if now != Some(decision) {
                return fail(format!(
                    "a reassignment decided {decision:?} is now {now:?}"
                ));
            }
        }
        let gone: Vec<(DomainId, ReassignmentId)> = self
            .outstanding
            .iter()
            .filter(|(domain, id)| {
                states
                    .iter()
                    .any(|s| s.domain == *domain && !s.outbound.contains_key(id))
            })
            .copied()
            .collect();
        for (domain, id) in gone {
            self.outstanding.remove(&(domain, id));
            let decision = self.target_decision(states, &id);
            if decision != Some(InboundDecision::Refused) {
                return fail(format!(
                    "the source reactivated a contract whose target decided {decision:?}"
                ));
            }
        }
        for state in states {
            self.outstanding
                .extend(state.outbound.keys().map(|id| (state.domain, *id)));
        }
        None
    }

    /// I11: per issuer, the `Iou` amounts in every domain's store and in every
    /// `outbound` entry the target has not decided `Assigned` equal what the model says
    /// is issued and not redeemed.
    pub fn check_i11(
        &self,
        states: &[&State],
        supply: &BTreeMap<PartyId, u64>,
    ) -> Option<Violation> {
        let mut held: BTreeMap<PartyId, u64> = BTreeMap::new();
        for state in states {
            let in_transit = state.outbound.iter().filter(|(id, _)| {
                self.target_decision(states, id) != Some(InboundDecision::Assigned)
            });
            for c in state.contracts.values().chain(in_transit.map(|(_, c)| c)) {
                if c.template != "Iou" {
                    continue;
                }
                if let Ok(a) = decode_args::<IouArgs>(&c.args) {
                    let slot = held.entry(a.issuer).or_insert(0);
                    *slot = slot.saturating_add(a.amount);
                }
            }
        }
        let issuers: BTreeSet<&PartyId> = held.keys().chain(supply.keys()).collect();
        for issuer in issuers {
            let have = held.get(issuer).copied().unwrap_or(0);
            let want = supply.get(issuer).copied().unwrap_or(0);
            if have != want {
                return Some(violation(
                    "I11",
                    None,
                    format!("the domains hold {have} of an issuer's Iou, the model says {want}"),
                ));
            }
        }
        None
    }
}

/// I12: after a domain's quantum day is effective, nothing it accepts was authorized
/// classically, here or, for an `Assign`, on the source; and every `Assign` rejected
/// `E_QUANTUM_DAY` recorded `Refused`. `ledger` is the domain's state after `entries`.
pub fn check_i12(
    model: &Model,
    ledger: &State,
    height: u64,
    entries: &[Entry],
) -> Option<Violation> {
    let fail = |detail: &str| Some(violation("I12", Some(height), detail.to_string()));
    let refusal = Outcome::Rejected(Reject::QuantumDay);
    for e in entries {
        let Envelope::Submission(s) = &e.envelope else {
            continue;
        };
        let assign = match &s.command {
            Command::Assign { contract, evidence } => Some((contract, evidence)),
            _ => None,
        };
        if e.outcome() == Some(Outcome::Accepted) && model.quantum_day_effective_at(e.record_time) {
            let classical = s.authorizations.iter().any(|a| {
                !a.pk.is_empty()
                    || model
                        .lane(&a.delegation_id)
                        .and_then(|l| AlgId::from_u8(l.alg))
                        .is_some_and(|alg| alg.is_classical())
            });
            if classical {
                return fail("a classical authorization was accepted after the quantum day");
            }
            if let Some((_, evidence)) = assign
                && let Envelope::Submission(source) = &evidence.entry.envelope
                && source.authorizations.iter().any(|a| !a.pk.is_empty())
            {
                return fail(
                    "an assign of a classical unassign was accepted after the quantum day",
                );
            }
        }
        if let Some((contract, evidence)) = assign
            && e.outcome() == Some(refusal)
        {
            let id = reassignment_id(
                &evidence.header.domain,
                &s.domain,
                &contract.id,
                evidence.entry.record_time,
            );
            if ledger.inbound.get(&id) != Some(&InboundDecision::Refused) {
                return fail("an assign was rejected E_QUANTUM_DAY without recording a refusal");
            }
        }
    }
    None
}
