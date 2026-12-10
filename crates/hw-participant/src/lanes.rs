// SPDX-License-Identifier: Apache-2.0

//! Lanes: creation, selection, pipelining and signing with single-use keys.

use crate::node::{NodeError, Participant};
use crate::reassign::journal::Sent;
use hw_contracts::{Registry, command_scope};
use hw_crypto::lane_key::derive_lane_key;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, StaticSigner, first_commitment, id_of, new_delegation,
    new_revocation, new_submission,
};
use hw_types::alg::{AlgId, Role};
use hw_types::canon::to_bytes;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, DelegationKind, Envelope, LaneStatus, Scope};
use hw_types::reject::{Outcome, Reject};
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
    /// The holder rule fired: no new command is signed on this lane.
    pub stopped: bool,
    /// A superseding delegation has been submitted for this lane.
    pub reanchored: bool,
    /// Record time of the first mismatch (or of the latest record time when a
    /// submission was abandoned) that stopped the lane.
    pub first_failure: Option<u64>,
}

/// A submission this participant signed and has not yet seen sequenced.
#[derive(Clone, Debug)]
pub struct Pending {
    pub party: PartyId,
    pub command: Command,
    pub lane: DelegationId,
    pub max_seq: u64,
    /// Signed but never sent (the drop hook).
    pub held: bool,
    /// May be re-signed on another lane if its lane fails.
    pub resignable: bool,
}

/// A failed command waiting for another lane.
#[derive(Clone, Debug)]
pub struct Resign {
    pub original: SubmissionId,
    pub party: PartyId,
    pub command: Command,
}

#[derive(Clone, Debug)]
pub struct ReanchorLog {
    pub party: PartyId,
    pub old: DelegationId,
    pub new: DelegationId,
    pub first_failure: Option<u64>,
}

/// One re-anchoring, with the record time of its superseding delegation once known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReanchorEvent {
    pub party: PartyId,
    pub old_lane: DelegationId,
    pub new_lane: DelegationId,
    /// Record time of the first mismatch, or of the latest batch when a
    /// submission was abandoned; `None` for a re-anchor without a failure.
    pub first_failure_record_time: Option<u64>,
    pub delegation_record_time: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneInfo {
    pub id: DelegationId,
    pub kind: LaneKind,
    pub alg: AlgId,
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
        let kind = req.kind.unwrap_or(LaneKind::Chain);
        let root = self
            .keystore
            .root(&party)
            .ok_or(SubmitError::UnknownParty)?;
        let root_alg = AlgId::from_u8(root.alg)
            .ok_or_else(|| NodeError::Local("bad root algorithm".into()))?;
        let scheme =
            root_scheme(root_alg).ok_or_else(|| NodeError::Local("no root scheme".into()))?;
        let keys = scheme
            .keygen(&root.seed)
            .ok_or_else(|| NodeError::Local("root key regeneration failed".into()))?;
        let default_alg = match kind {
            LaneKind::Chain => &self.config.algs.lane,
            LaneKind::Static => &self.config.algs.static_lane,
        };
        let alg = match req.alg {
            Some(a) => a,
            None => {
                // The configured name is resolved in the lane's role.
                let role = match kind {
                    LaneKind::Chain => Role::ChainLane,
                    LaneKind::Static => Role::StaticLane,
                };
                AlgId::by_role(role, default_alg).ok_or_else(|| {
                    NodeError::Local(format!("unknown lane algorithm {default_alg}"))
                })?
            }
        };
        if kind == LaneKind::Chain && !alg.is_chain_lane() {
            return Err(SubmitError::Unsupported(format!(
                "{} is not a chain lane algorithm",
                alg.name()
            )));
        }
        let static_scheme = if kind == LaneKind::Static {
            Some(lane_scheme(alg).ok_or_else(|| {
                SubmitError::Unsupported(format!("{} is not a lane algorithm", alg.name()))
            })?)
        } else {
            None
        };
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
                    kind: match static_scheme {
                        Some(sc) => DelegationKind::Static {
                            alg: alg.to_u8(),
                            pk: derive_lane_key(sc, &seed, 0).pk,
                        },
                        None => DelegationKind::Chain {
                            alg: alg.to_u8(),
                            c1: first_commitment(alg, &seed),
                        },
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
                    kind,
                    scope,
                    pinned,
                    not_before,
                    not_after,
                    next_index: 1,
                    in_flight: BTreeSet::new(),
                    stopped: false,
                    reanchored: false,
                    first_failure: None,
                },
            );
            self.submit_envelope(&Envelope::Delegation(delegation))?;
            ids.push(id);
        }
        Ok(ids)
    }

    /// Rebuild the lane book after a restart, from the lane seeds in the keystore and
    /// the delegations in the replayed state.
    ///
    /// Only lanes whose delegation the ledger accepted come back; a seed whose
    /// delegation never was is ignored. An open `Static` lane is usable as it is:
    /// replay protection is the submission id. An open `Chain` lane comes back
    /// stopped, with its first failure at the latest replayed record time: after a
    /// restart the participant cannot know that nothing it signed on the lane is still
    /// unsequenced, and PROTO section 6.2 then requires it to stop using the lane, so the
    /// holder-rule path supersedes it the next time outcomes are processed. A lane the
    /// ledger no longer has open comes back stopped and already re-anchored, so nothing
    /// replaces it. A lane created with an explicit window comes back unpinned: the
    /// delegation does not record that it was pinned.
    ///
    /// Only the ledger's view survives a restart. Counters kept in memory (the
    /// keystore's root signature counts, re-anchor counts and their log, pending and
    /// held submissions, the resign queue) start empty.
    pub(crate) fn restore_lane_book(&mut self) {
        for id in self.keystore.lanes() {
            if self.lane_book.contains_key(&id) {
                continue;
            }
            let Some(ledger) = self.state.lanes.get(&id) else {
                continue;
            };
            let delegation = &ledger.delegation;
            let (kind, alg) = match &delegation.kind {
                DelegationKind::Chain { alg, .. } => (LaneKind::Chain, *alg),
                DelegationKind::Static { alg, .. } => (LaneKind::Static, *alg),
            };
            let Some(alg) = AlgId::from_u8(alg) else {
                continue;
            };
            let open = ledger.state.status == LaneStatus::Open;
            let stopped = !open || kind == LaneKind::Chain;
            let local = LaneLocal {
                party: delegation.party,
                alg,
                kind,
                scope: delegation.scope.clone(),
                pinned: false,
                not_before: delegation.not_before,
                not_after: delegation.not_after,
                next_index: ledger.state.uses.saturating_add(1),
                in_flight: BTreeSet::new(),
                stopped,
                reanchored: !open,
                first_failure: (open && kind == LaneKind::Chain).then_some(self.latest_record_time),
            };
            self.lane_book.insert(id, local);
        }
    }

    /// The least-loaded open lane of `party` that can take `command` now.
    fn pick_lane(&self, party: &PartyId, command: &Command) -> Option<DelegationId> {
        let registry = Registry::builtin();
        let now = self.clock.now_micros();
        let cutover = self.cutover_effective();
        self.lane_book
            .iter()
            .filter(|(_, l)| {
                l.party == *party
                    && !l.pinned
                    && !l.stopped
                    // Once the quantum day is effective only Static lanes can authorize,
                    // and no lane of a retired algorithm can (PROTO 6.1 rule 11).
                    && (l.kind == LaneKind::Static || !cutover)
                    && !self.retired(l.alg)
            })
            .filter(|(id, l)| {
                let Some(ledger) = self.state.lanes.get(id) else {
                    return false;
                };
                ledger.state.status == LaneStatus::Open
                    && l.in_flight.len() < self.config.lane.pipeline_depth as usize
                    // Commands already in flight will use up links too; past max_uses the
                    // ledger would reject them (rule 10).
                    && ledger.state.uses.saturating_add(l.in_flight.len() as u64)
                        < ledger.delegation.max_uses
                    && l.not_before <= now
                    && now <= l.not_after
                    && admits(&l.scope, &registry, &self.state.contracts, command)
            })
            .min_by_key(|(id, l)| {
                let uses = self.state.lanes.get(id).map_or(0, |x| x.state.uses);
                // Chain lanes first until the cutover; a Static lane only if nothing else fits.
                (l.kind == LaneKind::Static, l.in_flight.len(), uses, **id)
            })
            .map(|(id, _)| *id)
    }

    fn sign_on(
        &mut self,
        lane: &DelegationId,
        sid: &SubmissionId,
        max_seq: u64,
        command: &Command,
    ) -> Result<(Authorization, u64), SubmitError> {
        let local = self
            .lane_book
            .get(lane)
            .ok_or(SubmitError::UnknownLane)?
            .clone();
        let stored = self.keystore.lane(lane).ok_or(SubmitError::UnknownLane)?;
        let seed: [u8; 32] = stored
            .seed
            .as_slice()
            .try_into()
            .map_err(|_| NodeError::Local("lane seed has the wrong length".into()))?;
        if local.kind == LaneKind::Static {
            // The escrow never sees a Static key: it is not single-use.
            let scheme = Self::lane_scheme_for(local.alg)?;
            let signer = StaticSigner {
                alg: local.alg,
                keys: derive_lane_key(scheme, &seed, 0),
                party: local.party,
                delegation_id: *lane,
            };
            return Ok((
                signer.authorize(&self.state.domain, sid, max_seq, command),
                0,
            ));
        }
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
        Ok((auth, local.next_index))
    }

    fn track(&mut self, lane: &DelegationId, sid: SubmissionId) {
        if let Some(l) = self.lane_book.get_mut(lane) {
            l.next_index += 1;
            l.in_flight.insert(sid);
        }
    }

    /// Whether `alg` is retired at the latest record time this node has verified.
    fn retired(&self, alg: AlgId) -> bool {
        hw_ledger::quantum_day::retired_at(&self.state, alg, self.latest_record_time)
    }

    /// A quantum day is effective at the latest record time this node has verified.
    pub(crate) fn cutover_effective(&self) -> bool {
        hw_ledger::quantum_day::quantum_day_effective(&self.state, self.latest_record_time)
    }

    /// An id and deadline for a submission its caller wants to know before sending.
    pub(crate) fn next_submission(&mut self) -> Sent {
        Sent {
            id: self.fresh_submission_id(),
            max_sequencing_time: self.default_max_sequencing_time(),
        }
    }

    /// Signed here and not yet seen sequenced or given up on.
    pub(crate) fn tracks(&self, id: &SubmissionId) -> bool {
        self.pending.contains_key(id)
    }

    pub(crate) fn pending_max_sequencing_time(&self, id: &SubmissionId) -> Option<u64> {
        self.pending.get(id).map(|p| p.max_seq)
    }

    /// Failed and waiting for a lane to be signed again on.
    pub(crate) fn awaiting_resign(&self, id: &SubmissionId) -> bool {
        self.resign_queue.iter().any(|r| r.original == *id)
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
        let (auth, index) = self.sign_on(&lane_id, &sid, max_seq, &command)?;
        let resignable = co.is_empty() && lane.is_none();
        let mut auths = vec![auth];
        auths.extend(co);
        let submission = new_submission(self.state.domain, sid, max_seq, command.clone(), auths);
        let envelope = Envelope::Submission(submission);
        let held = self.hooks.matches(&lane_id, index);
        if held {
            // Debug hook: signed, counted as sent for pipelining, never delivered.
            self.held.push(to_bytes(&envelope));
            self.hooks.fire();
        } else {
            self.submit_envelope(&envelope)?;
        }
        self.track(&lane_id, sid);
        self.pending.insert(
            sid,
            Pending {
                party,
                command,
                lane: lane_id,
                max_seq,
                held,
                resignable,
            },
        );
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
        let (auth, _) = self.sign_on(&lane, &submission_id, max_sequencing_time, command)?;
        self.track(&lane, submission_id);
        self.pending.insert(
            submission_id,
            Pending {
                party,
                command: command.clone(),
                lane,
                max_seq: max_sequencing_time,
                held: false,
                // Another process assembles this submission; it cannot be re-signed here.
                resignable: false,
            },
        );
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
                    alg: l.alg,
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

    /// After a sync: settle what was sequenced, apply the holder rule, re-anchor
    /// lanes that are used up or about to expire, and re-sign failed commands.
    pub(crate) fn process_outcomes(&mut self) {
        // 0. A lane signed before a restart whose delegation the replayed log did not yet
        // hold: the ledger has accepted it since, so it joins the lane book now.
        self.restore_lane_book();
        // 1. Submissions the ledger has now sequenced.
        let sequenced: Vec<SubmissionId> = self
            .pending
            .keys()
            .filter(|sid| self.submissions.contains_key(sid))
            .copied()
            .collect();
        for sid in sequenced {
            let Some(p) = self.pending.remove(&sid) else {
                continue;
            };
            if let Some(l) = self.lane_book.get_mut(&p.lane) {
                l.in_flight.remove(&sid);
            }
            let Some(loc) = self.submissions.get(&sid).copied() else {
                continue;
            };
            if loc.outcome == Outcome::Rejected(Reject::CommitmentMismatch) {
                self.lane_failed(p.lane, loc.record_time, vec![(sid, p)]);
            } else if loc.outcome == Outcome::Rejected(Reject::QuantumDay)
                && p.resignable
                // For an `Assign` this is the target's decision, not a lane's fault.
                && !matches!(p.command, Command::Assign { .. })
            {
                // The lane is fine; classical keys no longer count. Sign it again on a
                // Static lane.
                self.resign_queue.push(Resign {
                    original: sid,
                    party: p.party,
                    command: p.command,
                });
            }
        }
        // 2. Submissions whose max_sequencing_time passed without being sequenced.
        let latest = self.latest_record_time;
        let stale: Vec<SubmissionId> = self
            .pending
            .iter()
            .filter(|(_, p)| p.max_seq < latest)
            .map(|(sid, _)| *sid)
            .collect();
        for sid in stale {
            let Some(p) = self.pending.remove(&sid) else {
                continue;
            };
            if let Some(l) = self.lane_book.get_mut(&p.lane) {
                l.in_flight.remove(&sid);
            }
            self.lane_failed(p.lane, latest, vec![(sid, p)]);
        }
        // 3. Lanes that are used up or about to expire need no failure to be replaced.
        let margin = self
            .config
            .submit
            .max_sequencing_ms
            .saturating_mul(MICROS_PER_MS);
        let cutover = self.cutover_effective();
        let worn: Vec<DelegationId> = self
            .lane_book
            .iter()
            .filter(|(_, l)| !l.pinned && !l.stopped)
            // A classical lane is never re-anchored once its algorithm is retired.
            .filter(|(_, l)| l.kind == LaneKind::Static || !cutover)
            .filter(|(_, l)| !self.retired(l.alg))
            .filter(|(id, l)| {
                let Some(ledger) = self.state.lanes.get(id) else {
                    return false;
                };
                ledger.state.status == LaneStatus::Open
                    && (ledger.state.uses >= ledger.delegation.max_uses
                        || latest.saturating_add(margin) >= l.not_after)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in worn {
            if let Some(l) = self.lane_book.get_mut(&id) {
                l.stopped = true;
            }
        }
        // 4. Every stopped, unpinned lane gets a superseding delegation, once.
        let to_reanchor: Vec<DelegationId> = self
            .lane_book
            .iter()
            .filter(|(_, l)| l.stopped && !l.reanchored && !l.pinned)
            .filter(|(_, l)| l.kind == LaneKind::Static || !cutover)
            .filter(|(_, l)| !self.retired(l.alg))
            .map(|(id, _)| *id)
            .collect();
        for id in to_reanchor {
            self.reanchor(id);
        }
        // 4b. After the cutover every registered local party needs a Static lane.
        if cutover {
            self.ensure_static_lanes();
        }
        // 5. Failed commands move to other lanes as capacity allows.
        self.pump_resubmissions();
    }

    /// Create one Static lane for each local, registered party that has no usable one.
    fn ensure_static_lanes(&mut self) {
        for party in self.keystore.parties() {
            if !self.state.parties.contains_key(&party) {
                continue;
            }
            let has = self
                .lane_book
                .values()
                .any(|l| l.party == party && l.kind == LaneKind::Static && !l.stopped);
            if has {
                continue;
            }
            let request = LaneRequest {
                count: 1,
                kind: Some(LaneKind::Static),
                ..LaneRequest::default()
            };
            // The link may be down; the lane book keeps the attempt, so it is not repeated.
            let _ = self.create_lanes(party, request);
        }
    }

    /// The holder rule: stop the lane and queue what failed on it.
    fn lane_failed(
        &mut self,
        lane: DelegationId,
        record_time: u64,
        failed: Vec<(SubmissionId, Pending)>,
    ) {
        let Some(local) = self.lane_book.get_mut(&lane) else {
            return;
        };
        if local.pinned {
            return;
        }
        local.stopped = true;
        local.first_failure.get_or_insert(record_time);
        let mut failed = failed;
        // Anything this participant signed on the lane but never sent is lost too.
        let held: Vec<SubmissionId> = self
            .pending
            .iter()
            .filter(|(_, p)| p.lane == lane && p.held)
            .map(|(sid, _)| *sid)
            .collect();
        for sid in held {
            if let Some(p) = self.pending.remove(&sid) {
                if let Some(l) = self.lane_book.get_mut(&lane) {
                    l.in_flight.remove(&sid);
                }
                failed.push((sid, p));
            }
        }
        for (sid, p) in failed {
            if p.resignable {
                self.resign_queue.push(Resign {
                    original: sid,
                    party: p.party,
                    command: p.command,
                });
            }
        }
    }

    /// Submit a delegation superseding `old`, with the same algorithm and scope.
    fn reanchor(&mut self, old: DelegationId) {
        let Some(local) = self.lane_book.get(&old).cloned() else {
            return;
        };
        let request = LaneRequest {
            count: 1,
            scope: Some(local.scope.clone()),
            alg: Some(local.alg),
            supersedes: Some(old),
            kind: Some(local.kind),
            ..LaneRequest::default()
        };
        let Ok(ids) = self.create_lanes(local.party, request) else {
            // The link may be down; the lane stays stopped and is retried next sync.
            return;
        };
        if let Some(l) = self.lane_book.get_mut(&old) {
            l.reanchored = true;
        }
        *self.reanchors.entry(local.party).or_insert(0) += 1;
        for new in ids {
            self.reanchor_log.push(ReanchorLog {
                party: local.party,
                old,
                new,
                first_failure: local.first_failure,
            });
        }
    }

    /// Re-sign queued commands on any lane with capacity; the rest wait.
    pub fn pump_resubmissions(&mut self) {
        let queue = std::mem::take(&mut self.resign_queue);
        let mut waiting = Vec::new();
        for item in queue {
            match self.submit_command(item.party, item.command.clone(), vec![], None, None) {
                Ok(new) => {
                    self.resubmitted.insert(item.original, new);
                }
                Err(_) => waiting.push(item),
            }
        }
        self.resign_queue = waiting;
    }

    /// Every re-anchoring so far, with the superseding delegation's record time
    /// once it has been sequenced.
    pub fn reanchor_events(&self) -> Vec<ReanchorEvent> {
        self.reanchor_log
            .iter()
            .map(|r| ReanchorEvent {
                party: r.party,
                old_lane: r.old,
                new_lane: r.new,
                first_failure_record_time: r.first_failure,
                delegation_record_time: self.delegation_record_time(&r.new),
            })
            .collect()
    }
}
