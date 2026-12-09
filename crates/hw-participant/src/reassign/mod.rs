// SPDX-License-Identifier: Apache-2.0

//! The reassignment orchestrator (SPEC 6.3): unassign on the source, assign on the
//! target with the source's evidence, and, only when asked, reclaim after a refusal.
//!
//! It makes no validity decision: every state it records is read back from a domain's own
//! ledger. It never compares the record times of two domains; a submission is given up on
//! only when its own domain's record time has passed its `max_sequencing_time`. Each
//! submission is journaled before it is sent, and sending one twice is harmless: the
//! source holds the contract once, and the target decides a reassignment once.

pub mod journal;

use crate::domains::Domains;
use crate::lanes::SubmitError;
use crate::node::{Participant, SubmissionStatus};
use hw_ledger::build::{assign_command, reclaim_command, unassign_command};
use hw_ledger::hashes::reassignment_id;
use hw_types::ids::{ContractId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::Command;
use hw_types::reject::{Outcome, Reject};
use journal::{JournalEntry, ReassignState, Sent};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReassignError {
    UnknownDomain,
    UnknownParty,
    /// The contract is not active on the source.
    NotActive,
    UnknownReassignment,
    /// The request does not fit the state the reassignment is in.
    WrongState(String),
    Submit(SubmitError),
    Journal(String),
}

impl fmt::Display for ReassignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReassignError::UnknownDomain => f.write_str("the domain is not followed"),
            ReassignError::UnknownParty => f.write_str("unknown party"),
            ReassignError::NotActive => f.write_str("the contract is not active on the source"),
            ReassignError::UnknownReassignment => f.write_str("no such reassignment"),
            ReassignError::WrongState(s) => f.write_str(s),
            ReassignError::Submit(e) => write!(f, "{e}"),
            ReassignError::Journal(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for ReassignError {}

/// What the ledger of one domain says about the submissions sent to it for one step.
enum Seen {
    /// One of them was accepted.
    Accepted,
    /// One of them was rejected with this code, which settles the step.
    Rejected(Reject),
    /// The latest is on its way, or about to be signed again.
    Waiting,
    /// Nothing is on its way: send it (again).
    Send,
}

/// Look at every submission sent for one step. `settles` are codes that decide the step
/// whichever submission got them.
fn seen(node: &Participant, sent: &[Sent], unsent: bool, settles: &[Reject]) -> Seen {
    let outcome = |id: &SubmissionId| match node.submission(id) {
        SubmissionStatus::Done { outcome, .. } => Some(outcome),
        SubmissionStatus::Pending => None,
    };
    if sent
        .iter()
        .any(|s| outcome(&s.id) == Some(Outcome::Accepted))
    {
        return Seen::Accepted;
    }
    for s in sent {
        if let Some(Outcome::Rejected(code)) = outcome(&s.id)
            && settles.contains(&code)
        {
            return Seen::Rejected(code);
        }
    }
    let Some(last) = sent.last() else {
        return Seen::Send;
    };
    if node.awaiting_resign(&last.id) {
        return Seen::Waiting;
    }
    match outcome(&last.id) {
        Some(Outcome::Rejected(code)) => Seen::Rejected(code),
        Some(Outcome::Accepted) => Seen::Accepted,
        None if unsent => Seen::Send,
        None if node.tracks(&last.id) => Seen::Waiting,
        None if node.latest_record_time() > last.max_sequencing_time => Seen::Send,
        None => Seen::Waiting,
    }
}

/// The node signed `sent`'s last command again: the new id joins the list.
fn follow(node: &Participant, sent: &mut Vec<Sent>) -> bool {
    let mut changed = false;
    while let Some(last) = sent.last().copied() {
        let Some(again) = node.resubmitted_as(&last.id) else {
            break;
        };
        sent.push(Sent {
            id: again,
            max_sequencing_time: node
                .pending_max_sequencing_time(&again)
                .unwrap_or(last.max_sequencing_time),
        });
        changed = true;
    }
    changed
}

impl Domains {
    fn on(&mut self, id: &DomainId) -> Result<&mut Participant, ReassignError> {
        self.node_mut(id).ok_or(ReassignError::UnknownDomain)
    }

    fn write(&mut self, entry: &JournalEntry) -> Result<(), ReassignError> {
        self.journal.append(entry).map_err(ReassignError::Journal)
    }

    /// Begin moving `contract_id` from one followed domain to another, as `party`.
    pub fn start_reassignment(
        &mut self,
        contract_id: ContractId,
        from: DomainId,
        to: DomainId,
        party: PartyId,
    ) -> Result<JournalEntry, ReassignError> {
        if self.keystore().root(&party).is_none() {
            return Err(ReassignError::UnknownParty);
        }
        if self.node(&to).is_none() {
            return Err(ReassignError::UnknownDomain);
        }
        let node = self.on(&from)?;
        let contract = node
            .state()
            .contracts
            .get(&contract_id)
            .cloned()
            .ok_or(ReassignError::NotActive)?;
        let from_height = node.height();
        let sent = node.next_submission();
        let entry = JournalEntry {
            local_id: self.journal.next_local_id(),
            contract_id,
            from,
            to,
            party,
            state: ReassignState::Started,
            contract,
            from_height,
            unassign_submission: sent,
            reassignment_id: None,
            evidence: None,
            assign_submissions: Vec::new(),
            reclaim_submissions: Vec::new(),
            last_code: None,
        };
        self.write(&entry)?;
        self.started_here.insert(entry.local_id);
        let command = unassign_command(&entry.contract, to);
        self.send(entry.local_id, from, party, command, sent)?;
        Ok(entry)
    }

    /// The debug switch of scenario S17: `stop` is called once a reassignment this
    /// process started is journaled `Unassigned`, and its assign is not sent. The binary
    /// exits there; resumed reassignments never pause.
    pub fn set_reassign_pause(&mut self, stop: Box<dyn FnMut() + Send>) {
        self.pause = Some(stop);
    }

    /// Send one journaled submission. A link that is down or a party with no lane free is
    /// not a failure: the step is tried again.
    fn send(
        &mut self,
        local_id: u64,
        domain: DomainId,
        party: PartyId,
        command: Command,
        sent: Sent,
    ) -> Result<(), ReassignError> {
        let node = self.on(&domain)?;
        let fixed = Some((sent.id, sent.max_sequencing_time));
        match node.submit_command(party, command, Vec::new(), fixed, None) {
            Ok(_) => {
                self.unsent.remove(&local_id);
                Ok(())
            }
            Err(SubmitError::Busy | SubmitError::Node(_)) => {
                self.unsent.insert(local_id);
                Ok(())
            }
            Err(e) => Err(ReassignError::Submit(e)),
        }
    }

    /// Advance every unfinished reassignment as far as the domains' ledgers allow. Run
    /// after each applied batch.
    pub fn step_reassignments(&mut self) -> Result<(), ReassignError> {
        let ids: Vec<u64> = self.journal.entries().map(|e| e.local_id).collect();
        for id in ids {
            if self.paused.contains(&id) {
                continue;
            }
            let Some(entry) = self.journal.entry(id).cloned() else {
                continue;
            };
            match entry.state {
                ReassignState::Started => self.step_started(entry)?,
                ReassignState::Unassigned => self.step_unassigned(entry)?,
                ReassignState::Refused if !entry.reclaim_submissions.is_empty() => {
                    self.step_reclaim(entry)?;
                }
                ReassignState::Refused
                | ReassignState::Assigned
                | ReassignState::Reclaimed
                | ReassignState::Failed(_) => {}
            }
        }
        Ok(())
    }

    /// After a restart: an unfinished unassign is looked for in the source's log before
    /// anything is decided, and an accepted one has its assign sent.
    pub fn resume_reassignments(&mut self) -> Result<(), ReassignError> {
        let waiting: Vec<u64> = self
            .journal
            .entries()
            .filter(|e| e.state == ReassignState::Unassigned)
            .map(|e| e.local_id)
            .collect();
        self.unsent.extend(waiting);
        self.step_reassignments()
    }

    fn step_started(&mut self, mut entry: JournalEntry) -> Result<(), ReassignError> {
        let (from, to) = (entry.from, entry.to);
        let node = self.on(&from)?;
        // The log is the authority, whichever submission got the unassign there.
        if let Some(id) = node.accepted_unassign(&entry.contract_id, &to, entry.from_height) {
            let Some(evidence) = node.evidence(&id) else {
                return Ok(());
            };
            entry.unassign_submission.id = id;
            entry.reassignment_id = Some(reassignment_id(
                &from,
                &to,
                &entry.contract_id,
                evidence.entry.record_time,
            ));
            entry.evidence = Some(evidence);
            entry.state = ReassignState::Unassigned;
            entry.last_code = None;
            self.unsent.remove(&entry.local_id);
            self.write(&entry)?;
            if self.started_here.contains(&entry.local_id)
                && let Some(stop) = &mut self.pause
            {
                self.paused.insert(entry.local_id);
                stop();
                return Ok(());
            }
            return self.step_unassigned(entry);
        }
        let mut sent = vec![entry.unassign_submission];
        if follow(node, &mut sent)
            && let Some(last) = sent.last()
        {
            entry.unassign_submission = *last;
            self.write(&entry)?;
        }
        let unsent = self.unsent.contains(&entry.local_id);
        let node = self.node(&from).ok_or(ReassignError::UnknownDomain)?;
        match seen(node, &[entry.unassign_submission], unsent, &[]) {
            Seen::Rejected(code) => {
                entry.state = ReassignState::Failed(code);
                entry.last_code = Some(code);
                self.unsent.remove(&entry.local_id);
                self.write(&entry)
            }
            Seen::Send => {
                let sent = self.on(&from)?.next_submission();
                entry.unassign_submission = sent;
                self.write(&entry)?;
                let command = unassign_command(&entry.contract, to);
                self.send(entry.local_id, from, entry.party, command, sent)
            }
            Seen::Accepted | Seen::Waiting => Ok(()),
        }
    }

    fn step_unassigned(&mut self, mut entry: JournalEntry) -> Result<(), ReassignError> {
        let to = entry.to;
        let unsent = self.unsent.contains(&entry.local_id);
        let node = self.node(&to).ok_or(ReassignError::UnknownDomain)?;
        if follow(node, &mut entry.assign_submissions) {
            self.write(&entry)?;
        }
        let node = self.node(&to).ok_or(ReassignError::UnknownDomain)?;
        let active = node.state().contracts.contains_key(&entry.contract_id);
        match seen(
            node,
            &entry.assign_submissions,
            unsent,
            &[Reject::QuantumDay],
        ) {
            Seen::Accepted => self.finish(entry, ReassignState::Assigned, None),
            Seen::Rejected(Reject::QuantumDay) => {
                self.finish(entry, ReassignState::Refused, Some(Reject::QuantumDay))
            }
            // Somebody already delivered it.
            Seen::Rejected(Reject::Replay) if active => {
                self.finish(entry, ReassignState::Assigned, None)
            }
            Seen::Rejected(code) => {
                if entry.last_code != Some(code) {
                    entry.last_code = Some(code);
                    self.write(&entry)?;
                }
                self.unsent.remove(&entry.local_id);
                Ok(())
            }
            Seen::Send => self.send_assign(entry),
            Seen::Waiting => Ok(()),
        }
    }

    fn send_assign(&mut self, mut entry: JournalEntry) -> Result<(), ReassignError> {
        let Some(evidence) = entry.evidence.clone() else {
            return Err(ReassignError::Journal(
                "an unassigned entry has no evidence".into(),
            ));
        };
        let sent = self.on(&entry.to)?.next_submission();
        entry.assign_submissions.push(sent);
        self.write(&entry)?;
        let command = assign_command(entry.contract.clone(), evidence);
        self.send(entry.local_id, entry.to, entry.party, command, sent)
    }

    fn finish(
        &mut self,
        mut entry: JournalEntry,
        state: ReassignState,
        code: Option<Reject>,
    ) -> Result<(), ReassignError> {
        entry.state = state;
        entry.last_code = code;
        self.unsent.remove(&entry.local_id);
        self.write(&entry)
    }

    /// Send the assign again after `E_UNKNOWN_PARTY`, once the missing party has been
    /// registered on the target. Nothing else retries it.
    pub fn retry_reassignment(&mut self, local_id: u64) -> Result<JournalEntry, ReassignError> {
        let entry = self
            .journal
            .entry(local_id)
            .cloned()
            .ok_or(ReassignError::UnknownReassignment)?;
        if entry.state != ReassignState::Unassigned || entry.last_code != Some(Reject::UnknownParty)
        {
            return Err(ReassignError::WrongState(
                "only an assign rejected E_UNKNOWN_PARTY is retried".into(),
            ));
        }
        let mut next = entry;
        next.last_code = None;
        self.send_assign(next)?;
        self.journal
            .entry(local_id)
            .cloned()
            .ok_or(ReassignError::UnknownReassignment)
    }

    /// Reclaim a refused reassignment on its source, with the refusal's evidence from the
    /// target. The orchestrator never does this unasked.
    pub fn reclaim_reassignment(
        &mut self,
        id: ReassignmentId,
        party: PartyId,
    ) -> Result<JournalEntry, ReassignError> {
        if self.keystore().root(&party).is_none() {
            return Err(ReassignError::UnknownParty);
        }
        let mut entry = self
            .journal
            .entries()
            .find(|e| e.reassignment_id == Some(id))
            .cloned()
            .ok_or(ReassignError::UnknownReassignment)?;
        if entry.state != ReassignState::Refused {
            return Err(ReassignError::WrongState(format!(
                "the reassignment is {}, not Refused",
                entry.state.name()
            )));
        }
        let refusal = self.refusal_evidence(&entry)?;
        let sent = self.on(&entry.from)?.next_submission();
        entry.reclaim_submissions.push(sent);
        self.write(&entry)?;
        let command = reclaim_command(refusal);
        self.send(entry.local_id, entry.from, party, command, sent)?;
        Ok(entry)
    }

    fn refusal_evidence(
        &self,
        entry: &JournalEntry,
    ) -> Result<hw_types::batch::Evidence, ReassignError> {
        let node = self.node(&entry.to).ok_or(ReassignError::UnknownDomain)?;
        entry
            .assign_submissions
            .iter()
            .find(|s| {
                matches!(
                    node.submission(&s.id),
                    SubmissionStatus::Done {
                        outcome: Outcome::Rejected(Reject::QuantumDay),
                        ..
                    }
                )
            })
            .and_then(|s| node.evidence(&s.id))
            .ok_or_else(|| ReassignError::WrongState("the refusal is not in the log".into()))
    }

    fn step_reclaim(&mut self, mut entry: JournalEntry) -> Result<(), ReassignError> {
        let from = entry.from;
        let unsent = self.unsent.contains(&entry.local_id);
        let node = self.node(&from).ok_or(ReassignError::UnknownDomain)?;
        if follow(node, &mut entry.reclaim_submissions) {
            self.write(&entry)?;
        }
        let node = self.node(&from).ok_or(ReassignError::UnknownDomain)?;
        match seen(node, &entry.reclaim_submissions, unsent, &[]) {
            Seen::Accepted => self.finish(entry, ReassignState::Reclaimed, None),
            Seen::Rejected(code) => {
                if entry.last_code != Some(code) {
                    entry.last_code = Some(code);
                    self.write(&entry)?;
                }
                Ok(())
            }
            Seen::Send => {
                let refusal = self.refusal_evidence(&entry)?;
                let sent = self.on(&from)?.next_submission();
                entry.reclaim_submissions.push(sent);
                self.write(&entry)?;
                let command = reclaim_command(refusal);
                self.send(entry.local_id, from, entry.party, command, sent)
            }
            Seen::Waiting => Ok(()),
        }
    }
}
