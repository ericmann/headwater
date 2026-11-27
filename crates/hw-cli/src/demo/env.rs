// SPDX-License-Identifier: Apache-2.0

//! What a scenario needs from its environment, in process or over the network.

use crate::client::{ParticipantApi, SubmissionView};
use hw_types::batch::{Batch, Entry};
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{PartyId, SubmissionId};
use hw_types::records::Envelope;
use hw_types::reject::Outcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    A,
    B,
    C,
}

pub trait DemoEnv {
    fn participant(&mut self, who: Who) -> &mut dyn ParticipantApi;
    /// Order everything queued and bring all three participants up to date. In
    /// process: tick the sequencer and sync until nothing is pending. Over HTTP: poll
    /// until all three report the sequencer's height.
    fn settle(&mut self);
    /// Let `ms` of the environment's own time pass.
    fn wait_ms(&mut self, ms: u64);
    /// The environment's current time in microseconds, the clock record time follows.
    fn now_micros(&mut self) -> u64;
    /// Batches with height at or above `from`.
    fn batches(&mut self, from: u64) -> Vec<Batch>;
    fn genesis(&mut self) -> Genesis;
    /// Send canonical envelope bytes straight to the sequencer, unsealed.
    fn submit_raw(&mut self, bytes: &[u8]) -> Result<(), String>;
    /// The private key for a public key a participant escrowed, if any.
    fn escrow_secret(&mut self, pk: &[u8]) -> Option<Vec<u8>>;
    fn config(&self) -> &Config;
    /// Schedule a quantum day at record time `effective`, approved by the governance
    /// members in `signers`, and return the outcome the ledger gave it.
    fn schedule_quantum_day(&mut self, effective: u64, signers: &[u32]) -> Outcome;
}

/// A batch entry with where it sits.
#[derive(Clone, Debug)]
pub struct Located {
    pub entry: Entry,
    pub height: u64,
    pub index: usize,
}

impl Located {
    pub fn outcome(&self) -> Outcome {
        self.entry
            .outcome()
            .unwrap_or(Outcome::Rejected(hw_types::reject::Reject::Malformed))
    }
}

/// Every entry from the batch feed, in order.
pub fn entries(env: &mut dyn DemoEnv) -> Vec<Located> {
    env.batches(1)
        .into_iter()
        .flat_map(|b| {
            let height = b.header.height;
            b.entries
                .into_iter()
                .enumerate()
                .map(move |(index, entry)| Located {
                    entry,
                    height,
                    index,
                })
        })
        .collect()
}

/// The first entry whose envelope satisfies `pred`.
pub fn find_entry(env: &mut dyn DemoEnv, pred: impl Fn(&Envelope) -> bool) -> Option<Located> {
    entries(env).into_iter().find(|l| pred(&l.entry.envelope))
}

/// The last entry whose envelope satisfies `pred`.
pub fn find_last_entry(env: &mut dyn DemoEnv, pred: impl Fn(&Envelope) -> bool) -> Option<Located> {
    entries(env)
        .into_iter()
        .rev()
        .find(|l| pred(&l.entry.envelope))
}

/// The sequenced entry for a submission id, read from the batch feed.
pub fn submission_entry(env: &mut dyn DemoEnv, id: &SubmissionId) -> Option<Located> {
    find_last_entry(
        env,
        |e| matches!(e, Envelope::Submission(s) if s.submission_id == *id),
    )
}

/// Where a participant's own view says a submission ended up.
pub fn submission_view(
    env: &mut dyn DemoEnv,
    who: Who,
    id: SubmissionId,
) -> Option<SubmissionView> {
    env.participant(who).submission(id).ok()
}

/// The registration entry of `party`.
pub fn registration_entry(env: &mut dyn DemoEnv, party: &PartyId) -> Option<Located> {
    find_entry(env, |e| match e {
        Envelope::PartyRegistration(r) => {
            hw_ledger::hashes::party_id(r.root_alg, &r.root_pk) == *party
        }
        _ => false,
    })
}
