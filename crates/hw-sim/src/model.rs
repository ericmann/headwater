// SPDX-License-Identifier: Apache-2.0

//! An independent model of ledger state, written from `docs/protocol.md` (sections 4,
//! 6.1, 9, 10, 14 and 15). It sees only what a replica sees: each sequenced entry with the
//! outcome the ledger gave it. It never calls the ledger crate, so a mistake in the
//! ledger cannot hide in the model too.

use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_contracts::proposal::{Action, MemberArg, RenewArg};
use hw_contracts::swap::SwapArgs;
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_crypto::hash::h;
use hw_types::alg::{self, AlgId};
use hw_types::batch::Evidence;
use hw_types::canon::{Decode, Writer, from_bytes};
use hw_types::contract::Contract;
use hw_types::genesis::{DomainGenesis, DomainParams, Genesis, Genesis2};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{
    Authorization, Command, DelegationKind, Envelope, Inbound, LaneStatus, Scope, Submission,
};
use hw_types::reject::{Outcome, Reject};
use hw_types::tags;
use std::collections::{BTreeMap, BTreeSet};

/// Which kind of key a lane authorizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneKind {
    Chain,
    Static,
}

/// PROTO 4.4, as far as the model tracks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelLane {
    pub party: PartyId,
    pub kind: LaneKind,
    pub alg: u8,
    pub status: LaneStatus,
    pub uses: u64,
    /// `Chain` lanes only: the commitment the next reveal must match.
    pub open_commit: Option<[u8; 32]>,
    pub not_before: u64,
    pub not_after: u64,
    pub max_uses: u64,
    pub scope: Scope,
    /// The record time of the superseding delegation or revocation, once there is one.
    pub revoked_at: Option<u64>,
    /// A submission with several authorizations was rejected: what happened to this
    /// lane's link is not modelled, so the workload stops relying on the lane.
    pub unknown: bool,
}

/// The contracts of PROTO section 10.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelContract {
    Iou {
        issuer: PartyId,
        owner: PartyId,
        amount: u64,
    },
    Treasury {
        treasury_party: PartyId,
        members: Vec<PartyId>,
        threshold: u32,
        label: String,
    },
    Proposal {
        treasury: ContractId,
        treasury_party: PartyId,
        members: Vec<PartyId>,
        threshold: u32,
        proposer: PartyId,
        /// `IssueIou { owner, amount }`, the only action.
        owner: PartyId,
        amount: u64,
        expires_at: u64,
        approvals: Vec<PartyId>,
    },
    Swap {
        party_a: PartyId,
        party_b: PartyId,
        iou_a: ContractId,
        iou_b: ContractId,
        expires_at: u64,
    },
}

/// An active `Iou`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IouView {
    pub id: ContractId,
    pub issuer: PartyId,
    pub owner: PartyId,
    pub amount: u64,
}

/// PROTO 14.2: what a domain holds about one peer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelLink {
    pub ordering_pk: Vec<u8>,
    pub inbound: Inbound,
    pub active: bool,
    /// The nonces of every accepted record for the peer.
    pub nonces: BTreeSet<[u8; 16]>,
}

/// PROTO 15: how a target decided a reassignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Assigned,
    Refused,
}

/// A contract that has left this domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub id: ContractId,
    pub contract: ModelContract,
    pub created_at: u64,
    pub target: DomainId,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    /// What the domain's genesis decides; `None` is the version-1 sets.
    params: Option<DomainParams>,
    parties: BTreeSet<PartyId>,
    lanes: BTreeMap<DelegationId, ModelLane>,
    contracts: BTreeMap<ContractId, ModelContract>,
    /// PROTO 9: each classical algorithm's retirement time, by identifier byte.
    retirement: BTreeMap<u8, u64>,
    issued: BTreeMap<PartyId, u64>,
    redeemed: BTreeMap<PartyId, u64>,
    last_record_time: u64,
    /// When each active contract was created (on whichever domain that was).
    created: BTreeMap<ContractId, u64>,
    links: BTreeMap<DomainId, ModelLink>,
    outbound: BTreeMap<ReassignmentId, Moved>,
    inbound: BTreeMap<ReassignmentId, Decision>,
    /// `Iou` amounts that arrived from, and left for, other domains, per issuer.
    arrived: BTreeMap<PartyId, u64>,
    departed: BTreeMap<PartyId, u64>,
}

fn decode<T: Decode>(bytes: &[u8]) -> Option<T> {
    from_bytes::<T>(bytes, u32::MAX).ok()
}

/// `H("hw/party-id/v1", u8(root_alg) || bytes(root_pk))`.
fn party_id(root_alg: u8, root_pk: &[u8]) -> PartyId {
    let mut w = Writer::new();
    w.u8(root_alg).bytes(root_pk);
    PartyId(h(tags::PARTY_ID, &w.finish()))
}

/// `H("hw/domain/v1", canonical Genesis)`.
pub fn domain_id(genesis: &Genesis) -> DomainId {
    let mut w = Writer::new();
    w.str(&genesis.domain_label)
        .u8(genesis.ordering_alg)
        .bytes(&genesis.ordering_pk)
        .array(&genesis.seal_classical_pk)
        .bytes(&genesis.seal_kem_pk)
        .count(genesis.governance.len());
    for member in &genesis.governance {
        w.bytes(member);
    }
    w.u32(genesis.threshold).u64(genesis.created_at);
    DomainId(h(tags::DOMAIN, &w.finish()))
}

/// `H("hw/domain/v2", canonical Genesis2)`.
pub fn domain_id_v2(genesis: &Genesis2) -> DomainId {
    let mut w = Writer::new();
    w.str(&genesis.domain_label)
        .u8(genesis.ordering_alg)
        .bytes(&genesis.ordering_pk)
        .u8(genesis.seal_alg)
        .bytes(&genesis.seal_classical_pk)
        .bytes(&genesis.seal_kem_pk)
        .u8(genesis.governance_alg)
        .count(genesis.governance.len());
    for member in &genesis.governance {
        w.bytes(member);
    }
    w.u32(genesis.threshold);
    for list in [
        &genesis.root_algs,
        &genesis.chain_algs,
        &genesis.static_algs,
    ] {
        w.count(list.len());
        for alg in list {
            w.u8(*alg);
        }
    }
    w.u64(genesis.created_at);
    DomainId(h(tags::DOMAIN_V2, &w.finish()))
}

/// The domain identifier of a genesis of either version.
pub fn genesis_domain_id(genesis: &DomainGenesis) -> DomainId {
    match genesis {
        DomainGenesis::V1(g) => domain_id(g),
        DomainGenesis::V2(g) => domain_id_v2(g),
    }
}

/// PROTO 15: `H("hw/contract/v1", canonical Contract)`, fields in the order PROTO 10
/// lists them, sets in ascending order.
pub fn contract_digest(c: &Contract) -> [u8; 32] {
    let mut w = Writer::new();
    w.array(&c.id.0).str(&c.template).bytes(&c.args);
    for set in [&c.signatories, &c.observers] {
        w.count(set.len());
        for party in set {
            w.array(&party.0);
        }
    }
    w.u64(c.created_at);
    h(tags::CONTRACT, &w.finish())
}

/// PROTO 15: `H("hw/reassign-id/v1", S || T || contract_id || u64(t_u))`.
pub fn reassignment_id(
    source: &DomainId,
    target: &DomainId,
    contract: &ContractId,
    t_u: u64,
) -> ReassignmentId {
    let mut w = Writer::new();
    w.array(&source.0)
        .array(&target.0)
        .array(&contract.0)
        .u64(t_u);
    ReassignmentId(h(tags::REASSIGN_ID, &w.finish()))
}

/// The reassignment a `Reclaim`'s evidence names: the `Assign` it proves, and inside
/// that the evidence of the `Unassign`.
pub fn reclaimed_id(refusal: &Evidence) -> Option<ReassignmentId> {
    let Envelope::Submission(s) = &refusal.entry.envelope else {
        return None;
    };
    let Command::Assign { contract, evidence } = &s.command else {
        return None;
    };
    Some(reassignment_id(
        &evidence.header.domain,
        &refusal.header.domain,
        &contract.id,
        evidence.entry.record_time,
    ))
}

/// `H("hw/contract-id/v1", submission_id || u32(create index))`.
pub fn contract_id(submission_id: &SubmissionId, index: u32) -> ContractId {
    let mut w = Writer::new();
    w.array(&submission_id.0).u32(index);
    ContractId(h(tags::CONTRACT_ID, &w.finish()))
}

impl Model {
    pub fn new() -> Model {
        Model::default()
    }

    /// The model of a domain from its genesis bytes, as a participant learns them: the
    /// version beside the canonical bytes, decoded, and read through `DomainParams`.
    pub fn for_genesis(version: u8, bytes: &[u8]) -> Result<Model, String> {
        let genesis = match version {
            1 => decode::<Genesis>(bytes).map(DomainGenesis::V1),
            2 => decode::<Genesis2>(bytes).map(DomainGenesis::V2),
            v => return Err(format!("unknown genesis version {v}")),
        }
        .ok_or("undecodable genesis")?;
        Ok(Model {
            params: Some(genesis.params().map_err(|e| e.to_string())?),
            ..Model::default()
        })
    }

    pub fn params(&self) -> Option<&DomainParams> {
        self.params.as_ref()
    }

    /// Whether the domain accepts any classical algorithm, so that there are `Chain`
    /// lanes to open and a quantum day to schedule.
    pub fn has_classical_algs(&self) -> bool {
        !self.classical_algs().is_empty()
    }

    /// Apply the state effect PROTO gives one sequenced entry.
    pub fn observe(&mut self, record_time: u64, envelope: &Envelope, outcome: Outcome) {
        self.last_record_time = record_time;
        let accepted = outcome == Outcome::Accepted;
        match envelope {
            Envelope::PartyRegistration(r) if accepted => {
                self.parties.insert(party_id(r.root_alg, &r.root_pk));
            }
            Envelope::Delegation(d) if accepted => {
                let id = DelegationId(h(tags::DELEGATION, &d.signing_preimage()));
                let (kind, alg, open_commit) = match &d.kind {
                    DelegationKind::Chain { alg, c1 } => (LaneKind::Chain, *alg, Some(*c1)),
                    DelegationKind::Static { alg, .. } => (LaneKind::Static, *alg, None),
                };
                self.lanes.insert(
                    id,
                    ModelLane {
                        party: d.party,
                        kind,
                        alg,
                        status: LaneStatus::Open,
                        uses: 0,
                        open_commit,
                        not_before: d.not_before,
                        not_after: d.not_after,
                        max_uses: d.max_uses,
                        scope: d.scope.clone(),
                        revoked_at: None,
                        unknown: false,
                    },
                );
                if let Some(old) = d.supersedes
                    && let Some(lane) = self.lanes.get_mut(&old)
                    && lane.party == d.party
                {
                    lane.status = LaneStatus::Revoked;
                    lane.revoked_at = Some(record_time);
                }
            }
            Envelope::Revocation(r) if accepted => {
                if let Some(lane) = self.lanes.get_mut(&r.delegation_id) {
                    lane.status = LaneStatus::Revoked;
                    lane.revoked_at = Some(record_time);
                }
            }
            Envelope::QuantumDay(q) if accepted => {
                for alg in &q.affected {
                    self.retirement.insert(*alg, q.effective_record_time);
                }
            }
            Envelope::DomainLink(l) if accepted => self.observe_link(
                domain_id(&l.peer_genesis),
                &l.peer_genesis.ordering_pk,
                l.inbound,
                l.active,
                l.nonce,
            ),
            Envelope::DomainLink2(l) if accepted => self.observe_link(
                domain_id_v2(&l.peer_genesis),
                &l.peer_genesis.ordering_pk,
                l.inbound,
                l.active,
                l.nonce,
            ),
            Envelope::Submission(s) => self.observe_submission(record_time, s, outcome),
            _ => {}
        }
    }

    /// PROTO 14.2: an accepted record replaces the peer's entry; an unlinking one keeps
    /// the ordering key.
    fn observe_link(
        &mut self,
        peer: DomainId,
        ordering_pk: &[u8],
        inbound: Inbound,
        active: bool,
        nonce: [u8; 16],
    ) {
        let mut nonces = self
            .links
            .remove(&peer)
            .map(|link| link.nonces)
            .unwrap_or_default();
        nonces.insert(nonce);
        self.links.insert(
            peer,
            ModelLink {
                ordering_pk: ordering_pk.to_vec(),
                inbound,
                active,
                nonces,
            },
        );
    }

    /// PROTO 15: the effects of the three reassignment commands.
    fn observe_reassignment(&mut self, record_time: u64, s: &Submission, outcome: Outcome) {
        match &s.command {
            Command::Unassign {
                contract_id: target_id,
                target,
                ..
            } if outcome == Outcome::Accepted => {
                let Some(contract) = self.contracts.remove(target_id) else {
                    return;
                };
                if let ModelContract::Iou { issuer, amount, .. } = &contract {
                    *self.departed.entry(*issuer).or_insert(0) += amount;
                }
                let id = reassignment_id(&s.domain, target, target_id, record_time);
                let created_at = self.created.remove(target_id).unwrap_or(0);
                self.outbound.insert(
                    id,
                    Moved {
                        id: *target_id,
                        contract,
                        created_at,
                        target: *target,
                    },
                );
            }
            Command::Assign { contract, evidence } => {
                let id = reassignment_id(
                    &evidence.header.domain,
                    &s.domain,
                    &contract.id,
                    evidence.entry.record_time,
                );
                match outcome {
                    Outcome::Accepted => {
                        self.inbound.insert(id, Decision::Assigned);
                        if let Some(a) = decode::<IouArgs>(&contract.args) {
                            *self.arrived.entry(a.issuer).or_insert(0) += a.amount;
                            self.contracts.insert(
                                contract.id,
                                ModelContract::Iou {
                                    issuer: a.issuer,
                                    owner: a.owner,
                                    amount: a.amount,
                                },
                            );
                            self.created.insert(contract.id, contract.created_at);
                        }
                    }
                    // Only step 6 gives an `Assign` this code, and it records a refusal.
                    Outcome::Rejected(Reject::QuantumDay) => {
                        self.inbound.insert(id, Decision::Refused);
                    }
                    Outcome::Rejected(_) => {}
                }
            }
            Command::Reclaim { evidence } if outcome == Outcome::Accepted => {
                let Some(moved) = reclaimed_id(evidence).and_then(|id| self.outbound.remove(&id))
                else {
                    return;
                };
                if let ModelContract::Iou { issuer, amount, .. } = &moved.contract {
                    *self.arrived.entry(*issuer).or_insert(0) += amount;
                }
                self.contracts.insert(moved.id, moved.contract);
                self.created.insert(moved.id, moved.created_at);
            }
            _ => {}
        }
    }

    fn observe_submission(&mut self, record_time: u64, s: &Submission, outcome: Outcome) {
        let rejection = match outcome {
            Outcome::Accepted => None,
            Outcome::Rejected(r) => Some(r),
        };
        if s.authorizations.len() == 1 {
            let a = &s.authorizations[0];
            match rejection {
                // Rules 1 to 5 stop before the link is consumed.
                Some(
                    Reject::WrongDomain
                    | Reject::UnknownParty
                    | Reject::UnknownDelegation
                    | Reject::DuplicateParty
                    | Reject::Replay
                    | Reject::LaneClosed
                    | Reject::Revoked
                    | Reject::CommitmentMismatch,
                ) => {}
                // A revealed key that matches the open commitment is now public.
                Some(Reject::BadSignature) => {
                    if let Some(lane) = self.lanes.get_mut(&a.delegation_id)
                        && lane.kind == LaneKind::Chain
                    {
                        lane.status = LaneStatus::Closed;
                    }
                }
                // Consume on sequencing: whatever happens next, the link is spent.
                _ => self.consume(a),
            }
        } else if rejection.is_none() {
            for a in &s.authorizations {
                self.consume(a);
            }
        } else {
            for a in &s.authorizations {
                if let Some(lane) = self.lanes.get_mut(&a.delegation_id) {
                    lane.unknown = true;
                }
            }
        }
        if rejection.is_none() {
            self.apply_command(&s.submission_id, &s.command);
        }
        self.observe_reassignment(record_time, s, outcome);
        // Whatever the transaction created came into being at its record time.
        for id in self.contracts.keys() {
            self.created.entry(*id).or_insert(record_time);
        }
    }

    fn consume(&mut self, a: &Authorization) {
        if let Some(lane) = self.lanes.get_mut(&a.delegation_id) {
            lane.uses += 1;
            if lane.kind == LaneKind::Chain {
                lane.open_commit = Some(a.c_next);
            }
        }
    }

    fn create(&mut self, sid: &SubmissionId, contract: ModelContract) {
        if let ModelContract::Iou { issuer, amount, .. } = &contract {
            *self.issued.entry(*issuer).or_insert(0) += amount;
        }
        self.contracts.insert(contract_id(sid, 0), contract);
    }

    fn apply_command(&mut self, sid: &SubmissionId, command: &Command) {
        match command {
            Command::Create { template, args } => match template.as_str() {
                "Iou" => {
                    if let Some(a) = decode::<IouArgs>(args) {
                        self.create(
                            sid,
                            ModelContract::Iou {
                                issuer: a.issuer,
                                owner: a.owner,
                                amount: a.amount,
                            },
                        );
                    }
                }
                "Treasury" => {
                    if let Some(a) = decode::<TreasuryArgs>(args) {
                        self.create(
                            sid,
                            ModelContract::Treasury {
                                treasury_party: a.treasury_party,
                                members: a.members,
                                threshold: a.threshold,
                                label: a.label,
                            },
                        );
                    }
                }
                "Swap" => {
                    if let Some(a) = decode::<SwapArgs>(args) {
                        self.create(
                            sid,
                            ModelContract::Swap {
                                party_a: a.party_a,
                                party_b: a.party_b,
                                iou_a: a.iou_a,
                                iou_b: a.iou_b,
                                expires_at: a.expires_at,
                            },
                        );
                    }
                }
                _ => {}
            },
            Command::Exercise {
                contract_id: target,
                choice,
                args,
            } => {
                let Some(contract) = self.contracts.get(target).cloned() else {
                    return;
                };
                self.exercise(sid, target, &contract, choice, args);
            }
            // Not template interpretation: see `observe_reassignment`.
            Command::Unassign { .. } | Command::Assign { .. } | Command::Reclaim { .. } => {}
        }
    }

    fn exercise(
        &mut self,
        sid: &SubmissionId,
        target: &ContractId,
        contract: &ModelContract,
        choice: &str,
        args: &[u8],
    ) {
        match (contract, choice) {
            (
                ModelContract::Iou {
                    issuer,
                    owner: _,
                    amount,
                },
                "Transfer",
            ) => {
                if let Some(t) = decode::<TransferArgs>(args) {
                    self.contracts.remove(target);
                    // The new Iou has the same issuer and amount; the supply is unchanged.
                    self.contracts.insert(
                        contract_id(sid, 0),
                        ModelContract::Iou {
                            issuer: *issuer,
                            owner: t.new_owner,
                            amount: *amount,
                        },
                    );
                }
            }
            (ModelContract::Iou { issuer, amount, .. }, "Redeem") => {
                self.contracts.remove(target);
                *self.redeemed.entry(*issuer).or_insert(0) += amount;
            }
            (
                ModelContract::Treasury {
                    treasury_party,
                    members,
                    threshold,
                    ..
                },
                "Propose",
            ) => {
                if let Some(p) = decode::<ProposeArgs>(args) {
                    let Action::IssueIou { owner, amount } = p.action;
                    self.contracts.insert(
                        contract_id(sid, 0),
                        ModelContract::Proposal {
                            treasury: *target,
                            treasury_party: *treasury_party,
                            members: members.clone(),
                            threshold: *threshold,
                            proposer: p.member,
                            owner,
                            amount,
                            expires_at: p.expires_at,
                            approvals: Vec::new(),
                        },
                    );
                }
            }
            (
                ModelContract::Proposal {
                    treasury,
                    treasury_party,
                    members,
                    threshold,
                    proposer,
                    owner,
                    amount,
                    expires_at,
                    approvals,
                },
                "Approve",
            ) => {
                if let Some(m) = decode::<MemberArg>(args) {
                    self.contracts.remove(target);
                    let mut approvals = approvals.clone();
                    approvals.push(m.member);
                    self.contracts.insert(
                        contract_id(sid, 0),
                        ModelContract::Proposal {
                            treasury: *treasury,
                            treasury_party: *treasury_party,
                            members: members.clone(),
                            threshold: *threshold,
                            proposer: *proposer,
                            owner: *owner,
                            amount: *amount,
                            expires_at: *expires_at,
                            approvals,
                        },
                    );
                }
            }
            (
                ModelContract::Proposal {
                    treasury_party,
                    owner,
                    amount,
                    ..
                },
                "Execute",
            ) => {
                self.contracts.remove(target);
                // The proposal's signatories include the treasury party, so the body
                // may create an Iou it issues.
                self.create(
                    sid,
                    ModelContract::Iou {
                        issuer: *treasury_party,
                        owner: *owner,
                        amount: *amount,
                    },
                );
            }
            (ModelContract::Proposal { .. }, "Expire") => {
                self.contracts.remove(target);
            }
            (
                ModelContract::Proposal {
                    treasury,
                    treasury_party,
                    members,
                    threshold,
                    proposer,
                    owner,
                    amount,
                    ..
                },
                "Renew",
            ) => {
                if let Some(renew) = decode::<RenewArg>(args) {
                    self.contracts.remove(target);
                    self.contracts.insert(
                        contract_id(sid, 0),
                        ModelContract::Proposal {
                            treasury: *treasury,
                            treasury_party: *treasury_party,
                            members: members.clone(),
                            threshold: *threshold,
                            proposer: *proposer,
                            owner: *owner,
                            amount: *amount,
                            expires_at: renew.expires_at,
                            approvals: Vec::new(),
                        },
                    );
                }
            }
            (
                ModelContract::Swap {
                    party_a,
                    party_b,
                    iou_a,
                    iou_b,
                    ..
                },
                "Settle",
            ) => {
                self.contracts.remove(target);
                // The two transfers create in this order, in one transaction.
                for (index, (leg, new_owner)) in
                    [(iou_a, party_b), (iou_b, party_a)].into_iter().enumerate()
                {
                    if let Some(ModelContract::Iou { issuer, amount, .. }) =
                        self.contracts.remove(leg)
                    {
                        self.contracts.insert(
                            contract_id(sid, index as u32),
                            ModelContract::Iou {
                                issuer,
                                owner: *new_owner,
                                amount,
                            },
                        );
                    }
                }
            }
            _ => {}
        }
    }

    // ---- queries -------------------------------------------------------------

    pub fn is_registered(&self, party: &PartyId) -> bool {
        self.parties.contains(party)
    }

    pub fn parties(&self) -> &BTreeSet<PartyId> {
        &self.parties
    }

    pub fn lane(&self, id: &DelegationId) -> Option<&ModelLane> {
        self.lanes.get(id)
    }

    pub fn lanes(&self) -> &BTreeMap<DelegationId, ModelLane> {
        &self.lanes
    }

    pub fn lanes_of(&self, party: &PartyId) -> Vec<(DelegationId, &ModelLane)> {
        self.lanes
            .iter()
            .filter(|(_, l)| l.party == *party)
            .map(|(id, l)| (*id, l))
            .collect()
    }

    pub fn contract(&self, id: &ContractId) -> Option<&ModelContract> {
        self.contracts.get(id)
    }

    pub fn contracts(&self) -> &BTreeMap<ContractId, ModelContract> {
        &self.contracts
    }

    /// Every active `Iou`.
    pub fn ious(&self) -> Vec<IouView> {
        self.contracts
            .iter()
            .filter_map(|(id, c)| match c {
                ModelContract::Iou {
                    issuer,
                    owner,
                    amount,
                } => Some(IouView {
                    id: *id,
                    issuer: *issuer,
                    owner: *owner,
                    amount: *amount,
                }),
                _ => None,
            })
            .collect()
    }

    pub fn ious_of(&self, owner: &PartyId) -> Vec<IouView> {
        self.ious()
            .into_iter()
            .filter(|i| i.owner == *owner)
            .collect()
    }

    pub fn treasuries(&self) -> Vec<(ContractId, &ModelContract)> {
        self.contracts
            .iter()
            .filter(|(_, c)| matches!(c, ModelContract::Treasury { .. }))
            .map(|(id, c)| (*id, c))
            .collect()
    }

    pub fn proposals(&self) -> Vec<(ContractId, &ModelContract)> {
        self.contracts
            .iter()
            .filter(|(_, c)| matches!(c, ModelContract::Proposal { .. }))
            .map(|(id, c)| (*id, c))
            .collect()
    }

    /// The classical algorithms the domain accepts: what a quantum day retires.
    pub fn classical_algs(&self) -> Vec<AlgId> {
        match &self.params {
            Some(p) => p.classical_algs(),
            None => alg::V1_CHAIN_ALGS.to_vec(),
        }
    }

    /// The retirement time of `alg`, pending or past.
    pub fn retirement_time(&self, alg: u8) -> Option<u64> {
        self.retirement.get(&alg).copied()
    }

    /// Whether `alg` is retired at `t` (PROTO 9).
    pub fn retired_at(&self, alg: u8, t: u64) -> bool {
        self.retirement_time(alg).is_some_and(|r| r <= t)
    }

    /// Whether any algorithm has a retirement time, pending or past.
    pub fn retirement_scheduled(&self) -> bool {
        !self.retirement.is_empty()
    }

    /// Whether some retirement time is within `guard` of `now`, so that a record time
    /// decides which side of it a command falls.
    pub fn retirement_near(&self, now: u64, guard: u64) -> bool {
        self.retirement.values().any(|t| t.abs_diff(now) <= guard)
    }

    /// The time from which a quantum day is in force, whether or not it has come: the
    /// latest retirement time, once every accepted classical algorithm has one.
    pub fn quantum_day(&self) -> Option<u64> {
        let times: Option<Vec<u64>> = self
            .classical_algs()
            .into_iter()
            .map(|a| self.retirement_time(a.to_u8()))
            .collect();
        times?.into_iter().max()
    }

    /// A quantum day is effective at `t` when every classical algorithm the domain
    /// accepts is retired at `t`, and always on a domain that accepts none (PROTO 9).
    pub fn quantum_day_effective_at(&self, t: u64) -> bool {
        self.classical_algs()
            .into_iter()
            .all(|a| self.retired_at(a.to_u8(), t))
    }

    /// An accepted retirement whose time has not come at the last observed record time.
    pub fn quantum_day_pending(&self) -> bool {
        self.retirement.values().any(|t| *t > self.last_record_time)
    }

    pub fn last_record_time(&self) -> u64 {
        self.last_record_time
    }

    pub fn issued(&self, issuer: &PartyId) -> u64 {
        self.issued.get(issuer).copied().unwrap_or(0)
    }

    pub fn redeemed(&self, issuer: &PartyId) -> u64 {
        self.redeemed.get(issuer).copied().unwrap_or(0)
    }

    /// The `Iou` amounts of `issuer` that are active on this domain: issued here or
    /// arrived, less redeemed here or departed.
    pub fn supply(&self, issuer: &PartyId) -> u64 {
        self.issued(issuer)
            .saturating_add(self.arrived.get(issuer).copied().unwrap_or(0))
            .saturating_sub(self.redeemed(issuer))
            .saturating_sub(self.departed.get(issuer).copied().unwrap_or(0))
    }

    pub fn link(&self, peer: &DomainId) -> Option<&ModelLink> {
        self.links.get(peer)
    }

    pub fn links(&self) -> &BTreeMap<DomainId, ModelLink> {
        &self.links
    }

    pub fn outbound(&self) -> &BTreeMap<ReassignmentId, Moved> {
        &self.outbound
    }

    pub fn inbound(&self) -> &BTreeMap<ReassignmentId, Decision> {
        &self.inbound
    }

    /// The `Contract` record of an active `Iou`, as PROTO 10 defines it (the only
    /// template that can be reassigned).
    pub fn contract_record(&self, id: &ContractId) -> Option<Contract> {
        let ModelContract::Iou {
            issuer,
            owner,
            amount,
        } = self.contracts.get(id)?
        else {
            return None;
        };
        let args = IouArgs {
            issuer: *issuer,
            owner: *owner,
            amount: *amount,
        };
        Some(Contract {
            id: *id,
            template: "Iou".into(),
            args: args.to_bytes(),
            signatories: BTreeSet::from([*issuer]),
            observers: BTreeSet::from([*owner]),
            created_at: self.created.get(id).copied()?,
        })
    }
}
