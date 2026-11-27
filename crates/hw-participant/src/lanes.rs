// SPDX-License-Identifier: Apache-2.0

//! Lanes: creation, selection, pipelining and signing with single-use keys.

use crate::node::{NodeError, Participant};
use hw_contracts::{Registry, command_scope};
use hw_crypto::lane_key::derive_lane_key;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_revocation,
    new_submission,
};
use hw_types::alg::AlgId;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, DelegationKind, Envelope, LaneStatus, Scope};
use std::collections::BTreeSet;
use std::fmt;

/// Microseconds per second: record time and clocks count microseconds.
const MICROS_PER_SEC: u64 = 1_000_000;
/// Microseconds per millisecond.
const MICROS_PER_MS: u64 = 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneKind {
    Chain,
    Static,
}

#[derive(Clone, Debug, Default)]
pub struct LaneRequest {
    pub count: u32,
    pub scope: Option<Scope>,
    pub alg: Option<AlgId>,
    pub not_before: Option<u64>,
    pub not_after: Option<u64>,
    pub supersedes: Option<DelegationId>,
    pub kind: Option<LaneKind>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitError {
    /// No open lane can take the command right now.
    Busy,
    UnknownParty,
    UnknownLane,
    Unsupported(String),
    Node(NodeError),
}

impl fmt::Display for SubmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SubmitError::Busy => f.write_str("no lane is available"),
            SubmitError::UnknownParty => f.write_str("unknown party"),
            SubmitError::UnknownLane => f.write_str("unknown lane"),
            SubmitError::Unsupported(s) => write!(f, "unsupported: {s}"),
            SubmitError::Node(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SubmitError {}

impl From<NodeError> for SubmitError {
    fn from(e: NodeError) -> Self {
        SubmitError::Node(e)
    }
}

/// What the participant tracks about one of its lanes, beyond the ledger's state.
#[derive(Clone, Debug)]
pub struct LaneLocal {
    pub party: PartyId,
    pub alg: AlgId,
    pub kind: LaneKind,
    pub scope: Scope,
    /// Created with an explicit window: used only when a command names it.
    pub pinned: bool,
    pub not_before: u64,
    pub not_after: u64,
    /// The index the next signature will use; starts at 1.
    pub next_index: u64,
    pub in_flight: BTreeSet<SubmissionId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneInfo {
    pub id: DelegationId,
    pub kind: LaneKind,
    /// The ledger's status; `Open` until the delegation has been sequenced.
    pub status: LaneStatus,
    /// The delegation has been sequenced and accepted.
    pub accepted: bool,
    pub pinned: bool,
    pub uses: u64,
    pub in_flight: usize,
    pub next_index: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyLanes {
    pub lanes: Vec<LaneInfo>,
    pub root_signatures: u64,
    pub reanchors: u64,
}

fn admits(
    scope: &Scope,
    registry: &Registry,
    store: &std::collections::BTreeMap<hw_types::ids::ContractId, hw_types::contract::Contract>,
    command: &Command,
) -> bool {
    // A command the registry cannot place is left for the ledger to reject.
    let Ok((template, amount)) = command_scope(registry, store, command) else {
        return true;
    };
    if !scope.templates.is_empty() && !scope.templates.contains(&template) {
        return false;
    }
    match (amount, scope.max_amount) {
        (Some(a), Some(m)) => a <= m,
        _ => true,
    }
}

impl Participant {
    fn lane_scheme_for(
        alg: AlgId,
    ) -> Result<&'static dyn hw_crypto::traits::LaneScheme, NodeError> {
        lane_scheme(alg)
            .ok_or_else(|| NodeError::Local(format!("no lane scheme for {}", alg.name())))
    }

    /// Create `req.count` lanes for `party`, root-sign and submit each delegation.
    pub fn create_lanes(
        &mut self,
        party: PartyId,
        req: LaneRequest,
    ) -> Result<Vec<DelegationId>, SubmitError> {
        if req.kind == Some(LaneKind::Static) {
            return Err(SubmitError::Unsupported("static lanes".into()));
        }
        let root = self
            .keystore
            .root(&party)
            .cloned()
            .ok_or(SubmitError::UnknownParty)?;
        let root_alg = AlgId::from_u8(root.alg)
            .ok_or_else(|| NodeError::Local("bad root algorithm".into()))?;
        let scheme =
            root_scheme(root_alg).ok_or_else(|| NodeError::Local("no root scheme".into()))?;
        let keys = scheme
            .keygen(&root.seed)
            .ok_or_else(|| NodeError::Local("root key regeneration failed".into()))?;
        let alg = match req.alg {
            Some(a) => a,
            None => AlgId::from_name(&self.config.algs.lane).ok_or_else(|| {
                NodeError::Local(format!("unknown lane algorithm {}", self.config.algs.lane))
            })?,
        };
        if !alg.is_chain_lane() {
            return Err(SubmitError::Unsupported(format!(
                "{} is not a chain lane algorithm",
                alg.name()
            )));
        }
        let pinned = req.not_before.is_some() || req.not_after.is_some();
        let mut ids = Vec::new();
        for _ in 0..req.count {
            let now = self.clock.now_micros();
            let mut seed = [0u8; 32];
            let mut nonce = [0u8; 16];
            (self.entropy)(&mut seed);
            (self.entropy)(&mut nonce);
            let not_before = req.not_before.unwrap_or(now);
            let not_after = req.not_after.unwrap_or_else(|| {
                now.saturating_add(self.config.lane.ttl_secs.saturating_mul(MICROS_PER_SEC))
            });
            let scope = req.scope.clone().unwrap_or(Scope {
                templates: Vec::new(),
                max_amount: None,
            });
            let delegation = new_delegation(
                scheme,
                &keys,
                DelegationParams {
                    party,
                    domain: self.state.domain,
                    kind: DelegationKind::Chain {
                        alg: alg.to_u8(),
                        c1: first_commitment(alg, &seed),
                    },
                    scope: scope.clone(),
                    not_before,
                    not_after,
                    max_uses: self.config.lane.max_uses,
                    supersedes: req.supersedes,
                    nonce,
                },
            );
            self.count_root_signature(&party);
            let id = id_of(&delegation);
            self.keystore
                .put_lane(id, alg.to_u8(), seed.to_vec())
                .map_err(NodeError::Local)?;
            self.lane_book.insert(
                id,
                LaneLocal {
                    party,
                    alg,
                    kind: LaneKind::Chain,
                    scope,
                    pinned,
                    not_before,
                    not_after,
                    next_index: 1,
                    in_flight: BTreeSet::new(),
                },
            );
            self.submit_envelope(&Envelope::Delegation(delegation))?;
            ids.push(id);
        }
        Ok(ids)
    }

    /// The least-loaded open lane of `party` that can take `command` now.
    fn pick_lane(&self, party: &PartyId, command: &Command) -> Option<DelegationId> {
        let registry = Registry::builtin();
        let now = self.clock.now_micros();
        self.lane_book
            .iter()
            .filter(|(_, l)| l.party == *party && !l.pinned && l.kind == LaneKind::Chain)
            .filter(|(id, l)| {
                let Some(ledger) = self.state.lanes.get(id) else {
                    return false;
                };
                ledger.state.status == LaneStatus::Open
                    && l.in_flight.len() < self.config.lane.pipeline_depth as usize
                    && l.not_before <= now
                    && now <= l.not_after
                    && admits(&l.scope, &registry, &self.state.contracts, command)
            })
            .min_by_key(|(id, l)| {
                let uses = self.state.lanes.get(id).map_or(0, |x| x.state.uses);
                (l.in_flight.len(), uses, **id)
            })
            .map(|(id, _)| *id)
    }

    fn sign_on(
        &mut self,
        lane: &DelegationId,
        sid: &SubmissionId,
        max_seq: u64,
        command: &Command,
    ) -> Result<Authorization, SubmitError> {
        let local = self
            .lane_book
            .get(lane)
            .ok_or(SubmitError::UnknownLane)?
            .clone();
        let stored = self
            .keystore
            .lane(lane)
            .cloned()
            .ok_or(SubmitError::UnknownLane)?;
        let seed: [u8; 32] = stored
            .seed
            .as_slice()
            .try_into()
            .map_err(|_| NodeError::Local("lane seed has the wrong length".into()))?;
        let signer = ChainSigner {
            alg: local.alg,
            seed,
            party: local.party,
            delegation_id: *lane,
            next_index: local.next_index,
        };
        let auth = signer.authorize_at(
            local.next_index,
            hw_ledger::build::commitment_at(local.alg, &seed, local.next_index + 1),
            &self.state.domain,
            sid,
            max_seq,
            command,
        );
        let scheme = Self::lane_scheme_for(local.alg)?;
        let key = derive_lane_key(scheme, &seed, local.next_index);
        self.escrow
            .record(lane, local.next_index, &key.pk, &key.sk)
            .map_err(NodeError::Local)?;
        Ok(auth)
    }

    fn track(&mut self, lane: &DelegationId, sid: SubmissionId) {
        if let Some(l) = self.lane_book.get_mut(lane) {
            l.next_index += 1;
            l.in_flight.insert(sid);
        }
    }

    fn fresh_submission_id(&mut self) -> SubmissionId {
        let mut b = [0u8; 16];
        (self.entropy)(&mut b);
        SubmissionId(b)
    }

    fn default_max_sequencing_time(&self) -> u64 {
        self.clock.now_micros().saturating_add(
            self.config
                .submit
                .max_sequencing_ms
                .saturating_mul(MICROS_PER_MS),
        )
    }

    /// Sign `command` on a lane of `party`, add `co` authorizations and submit it.
    /// `lane`: sign on exactly that lane whatever its status. `fixed`: the
    /// submission id and `max_sequencing_time` a multi-party assembler chose.
    pub fn submit_command(
        &mut self,
        party: PartyId,
        command: Command,
        co: Vec<Authorization>,
        fixed: Option<(SubmissionId, u64)>,
        lane: Option<DelegationId>,
    ) -> Result<SubmissionId, SubmitError> {
        if self.keystore.root(&party).is_none() {
            return Err(SubmitError::UnknownParty);
        }
        let lane_id = match lane {
            Some(id) => {
                if self.lane_book.get(&id).is_none_or(|l| l.party != party) {
                    return Err(SubmitError::UnknownLane);
                }
                id
            }
            None => self.pick_lane(&party, &command).ok_or(SubmitError::Busy)?,
        };
        let (sid, max_seq) = match fixed {
            Some(f) => f,
            None => (
                self.fresh_submission_id(),
                self.default_max_sequencing_time(),
            ),
        };
        let auth = self.sign_on(&lane_id, &sid, max_seq, &command)?;
        let mut auths = vec![auth];
        auths.extend(co);
        let submission = new_submission(self.state.domain, sid, max_seq, command, auths);
        self.submit_envelope(&Envelope::Submission(submission))?;
        self.track(&lane_id, sid);
        Ok(sid)
    }

    /// Sign one link for a submission another process assembles and submits.
    pub fn authorize(
        &mut self,
        party: PartyId,
        submission_id: SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Result<Authorization, SubmitError> {
        if self.keystore.root(&party).is_none() {
            return Err(SubmitError::UnknownParty);
        }
        let lane = self.pick_lane(&party, command).ok_or(SubmitError::Busy)?;
        let auth = self.sign_on(&lane, &submission_id, max_sequencing_time, command)?;
        self.track(&lane, submission_id);
        Ok(auth)
    }

    /// The party's lanes with ledger status, uses and in-flight counts.
    pub fn lanes(&self, party: &PartyId) -> PartyLanes {
        let lanes = self
            .lane_book
            .iter()
            .filter(|(_, l)| l.party == *party)
            .map(|(id, l)| {
                let ledger = self.state.lanes.get(id);
                LaneInfo {
                    id: *id,
                    kind: l.kind,
                    status: ledger.map_or(LaneStatus::Open, |x| x.state.status),
                    accepted: ledger.is_some(),
                    pinned: l.pinned,
                    uses: ledger.map_or(0, |x| x.state.uses),
                    in_flight: l.in_flight.len(),
                    next_index: l.next_index,
                }
            })
            .collect();
        PartyLanes {
            lanes,
            root_signatures: self.root_signature_count(party),
            reanchors: self.reanchors.get(party).copied().unwrap_or(0),
        }
    }

    /// Submit a root-signed `Revocation` of one of `party`'s lanes.
    pub fn revoke(
        &mut self,
        party: PartyId,
        delegation_id: DelegationId,
    ) -> Result<(), SubmitError> {
        let root = self
            .keystore
            .root(&party)
            .cloned()
            .ok_or(SubmitError::UnknownParty)?;
        let scheme = AlgId::from_u8(root.alg)
            .and_then(root_scheme)
            .ok_or_else(|| NodeError::Local("no root scheme".into()))?;
        let keys = scheme
            .keygen(&root.seed)
            .ok_or_else(|| NodeError::Local("root key regeneration failed".into()))?;
        let revocation = new_revocation(scheme, &keys, party, delegation_id);
        self.count_root_signature(&party);
        self.submit_envelope(&Envelope::Revocation(revocation))?;
        Ok(())
    }

    /// Drop in-flight tracking for submissions the ledger has now sequenced.
    pub(crate) fn reap_in_flight(&mut self) {
        let sequenced = &self.submissions;
        for lane in self.lane_book.values_mut() {
            lane.in_flight.retain(|sid| !sequenced.contains_key(sid));
        }
    }
}
