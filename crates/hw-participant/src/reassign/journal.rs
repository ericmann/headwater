// SPDX-License-Identifier: Apache-2.0

//! The reassignment journal (SPEC 6.3): `u32_be(len) || canonical JournalEntry`, appended
//! and fsynced. The last frame of a `local_id` wins; the states a reassignment has been
//! through are what its frames say, in order.

use hw_types::batch::Evidence;
use hw_types::canon::{CanonError, Decode, Encode, Reader, Writer, from_bytes, to_bytes};
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::reject::Reject;
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Where one reassignment stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReassignState {
    /// The unassign has been journaled and submitted.
    Started,
    /// The source accepted it; the evidence is in the entry.
    Unassigned,
    /// The contract is on the target.
    Assigned,
    /// The target refused: the contract may be reclaimed.
    Refused,
    /// The contract is back on the source.
    Reclaimed,
    /// The source rejected the unassign.
    Failed(Reject),
}

impl ReassignState {
    pub fn name(&self) -> &'static str {
        match self {
            ReassignState::Started => "Started",
            ReassignState::Unassigned => "Unassigned",
            ReassignState::Assigned => "Assigned",
            ReassignState::Refused => "Refused",
            ReassignState::Reclaimed => "Reclaimed",
            ReassignState::Failed(_) => "Failed",
        }
    }
}

/// A submission of the orchestrator's: journaled before it is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent {
    pub id: SubmissionId,
    pub max_sequencing_time: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalEntry {
    /// The participant's own number for the reassignment.
    pub local_id: u64,
    pub contract_id: ContractId,
    pub from: DomainId,
    pub to: DomainId,
    pub party: PartyId,
    pub state: ReassignState,
    /// The contract as the source held it: what the assign carries.
    pub contract: Contract,
    /// The source's height when the reassignment began; its unassign is above it.
    pub from_height: u64,
    pub unassign_submission: Sent,
    pub reassignment_id: Option<ReassignmentId>,
    /// The accepted unassign, once it is.
    pub evidence: Option<Evidence>,
    pub assign_submissions: Vec<Sent>,
    pub reclaim_submissions: Vec<Sent>,
    /// The last rejection seen, while the reassignment is not finished.
    pub last_code: Option<Reject>,
}

fn put_code(w: &mut Writer, code: Option<Reject>) {
    w.u8(code.map_or(0, Reject::index));
}

fn get_code(r: &mut Reader) -> Result<Option<Reject>, CanonError> {
    match r.u8()? {
        0 => Ok(None),
        i => Reject::from_index(i)
            .map(Some)
            .ok_or(CanonError::UnknownVariant),
    }
}

impl Encode for Sent {
    fn encode(&self, w: &mut Writer) {
        w.put(&self.id).u64(self.max_sequencing_time);
    }
}

impl Decode for Sent {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(Sent {
            id: r.get()?,
            max_sequencing_time: r.u64()?,
        })
    }
}

fn put_sent(w: &mut Writer, list: &[Sent]) {
    w.count(list.len());
    for s in list {
        w.put(s);
    }
}

fn get_sent(r: &mut Reader) -> Result<Vec<Sent>, CanonError> {
    let n = r.count()?;
    (0..n).map(|_| r.get()).collect()
}

impl Encode for JournalEntry {
    fn encode(&self, w: &mut Writer) {
        w.u64(self.local_id)
            .put(&self.contract_id)
            .put(&self.from)
            .put(&self.to)
            .put(&self.party);
        let (variant, code) = match self.state {
            ReassignState::Started => (0, None),
            ReassignState::Unassigned => (1, None),
            ReassignState::Assigned => (2, None),
            ReassignState::Refused => (3, None),
            ReassignState::Reclaimed => (4, None),
            ReassignState::Failed(code) => (5, Some(code)),
        };
        w.variant(variant);
        put_code(w, code);
        w.put(&self.contract)
            .u64(self.from_height)
            .put(&self.unassign_submission)
            .option(&self.reassignment_id)
            .option(&self.evidence);
        put_sent(w, &self.assign_submissions);
        put_sent(w, &self.reclaim_submissions);
        put_code(w, self.last_code);
    }
}

impl Decode for JournalEntry {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        let local_id = r.u64()?;
        let contract_id = r.get()?;
        let from = r.get()?;
        let to = r.get()?;
        let party = r.get()?;
        let variant = r.variant(6)?;
        let code = get_code(r)?;
        let state = match (variant, code) {
            (0, None) => ReassignState::Started,
            (1, None) => ReassignState::Unassigned,
            (2, None) => ReassignState::Assigned,
            (3, None) => ReassignState::Refused,
            (4, None) => ReassignState::Reclaimed,
            (5, Some(code)) => ReassignState::Failed(code),
            _ => return Err(CanonError::UnknownVariant),
        };
        Ok(JournalEntry {
            local_id,
            contract_id,
            from,
            to,
            party,
            state,
            contract: r.get()?,
            from_height: r.u64()?,
            unassign_submission: r.get()?,
            reassignment_id: r.option()?,
            evidence: r.option()?,
            assign_submissions: get_sent(r)?,
            reclaim_submissions: get_sent(r)?,
            last_code: get_code(r)?,
        })
    }
}

/// Every reassignment this participant has started. In memory when it has no data
/// directory.
#[derive(Default)]
pub struct Journal {
    file: Option<(PathBuf, File)>,
    entries: BTreeMap<u64, JournalEntry>,
    history: BTreeMap<u64, Vec<ReassignState>>,
}

impl Journal {
    pub fn in_memory() -> Journal {
        Journal::default()
    }

    /// Read what is there and open for appending. A last frame cut short by a crash was
    /// never acted on (each append is fsynced before the submission), so it is dropped.
    pub fn open(path: &Path) -> Result<Journal, String> {
        let say = |what: &str, e: std::io::Error| format!("{what} {}: {e}", path.display());
        let mut journal = Journal::default();
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(say("read", e)),
        };
        let mut at = 0usize;
        while let Some(head) = bytes.get(at..at + 4) {
            let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
            let Some(frame) = bytes.get(at + 4..at.saturating_add(4).saturating_add(len)) else {
                break;
            };
            let entry = from_bytes::<JournalEntry>(frame, u32::MAX)
                .map_err(|e| format!("bad journal entry at offset {at}: {e:?}"))?;
            journal.remember(entry);
            at += 4 + len;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| say("open", e))?;
        if at < bytes.len() {
            file.set_len(at as u64).map_err(|e| say("truncate", e))?;
        }
        journal.file = Some((path.to_path_buf(), file));
        Ok(journal)
    }

    fn remember(&mut self, entry: JournalEntry) {
        let states = self.history.entry(entry.local_id).or_default();
        if states.last() != Some(&entry.state) {
            states.push(entry.state);
        }
        self.entries.insert(entry.local_id, entry);
    }

    /// Write one entry and fsync before returning.
    pub fn append(&mut self, entry: &JournalEntry) -> Result<(), String> {
        if let Some((path, file)) = &mut self.file {
            let body = to_bytes(entry);
            let len = u32::try_from(body.len()).map_err(|_| "journal entry too large")?;
            let mut frame = len.to_be_bytes().to_vec();
            frame.extend(body);
            file.write_all(&frame)
                .and_then(|()| file.sync_all())
                .map_err(|e| format!("append {}: {e}", path.display()))?;
        }
        self.remember(entry.clone());
        Ok(())
    }

    pub fn entry(&self, local_id: u64) -> Option<&JournalEntry> {
        self.entries.get(&local_id)
    }

    pub fn entries(&self) -> impl Iterator<Item = &JournalEntry> {
        self.entries.values()
    }

    /// The states of one reassignment, in the order it went through them.
    pub fn states(&self, local_id: u64) -> &[ReassignState] {
        self.history.get(&local_id).map_or(&[], Vec::as_slice)
    }

    pub fn next_local_id(&self) -> u64 {
        self.entries.keys().next_back().map_or(1, |id| id + 1)
    }
}
