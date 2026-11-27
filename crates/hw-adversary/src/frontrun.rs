// SPDX-License-Identifier: Apache-2.0

//! The dishonest ordering operator of scenario S12: read a submission from the
//! pre-ordering queue, be handed its key after `tau`, and insert a different
//! command with that key ahead of it.

use crate::escrow::EscrowReader;
use crate::forge::{self, Victim};
use crate::observe::{Observed, Source};
use crate::upstream::QueueAccess;
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::ids::SubmissionId;
use hw_types::records::{Command, Envelope, Submission};
use std::fmt;

/// What the front-runner does once it has the key.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The command to put in place of the honest one.
    pub command: Command,
    /// The lane algorithm of the victim.
    pub alg: AlgId,
    pub submission_id: SubmissionId,
    /// How many times to look at the queue before giving up.
    pub polls: u64,
    /// Milliseconds between looks.
    pub poll_ms: u64,
}

/// What a successful front-run did.
#[derive(Clone, Debug)]
pub struct FrontRun {
    /// The submission it inserted.
    pub envelope: Envelope,
    /// The honest submission it overtook, or tried to, and its id.
    pub honest: Submission,
    pub honest_id: SubmissionId,
    /// When the key was first seen in the queue and when the forgery went in, in
    /// the caller's clock (microseconds).
    pub observed_at: u64,
    pub inserted_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrontRunError {
    /// The debug queue could not be read or written (`HW_DEBUG_QUEUE` is off).
    QueueUnavailable(String),
    /// No submission carrying a public key appeared in the queue.
    NothingToOvertake,
    /// The key was observed but the escrow does not hold it.
    NotEscrowed,
}

impl fmt::Display for FrontRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrontRunError::QueueUnavailable(e) => write!(f, "the queue is unavailable: {e}"),
            FrontRunError::NothingToOvertake => f.write_str("no submission to overtake"),
            FrontRunError::NotEscrowed => f.write_str("the key is not in the escrow"),
        }
    }
}

impl std::error::Error for FrontRunError {}

/// The first queued submission that reveals a public key, with that key.
fn first_with_key(queue: &[Envelope]) -> Option<(Submission, Vec<u8>)> {
    queue.iter().find_map(|e| match e {
        Envelope::Submission(s) => s
            .authorizations
            .iter()
            .find(|a| !a.pk.is_empty())
            .map(|a| (s.clone(), a.pk.clone())),
        _ => None,
    })
}

/// Poll the queue for a submission with a revealed key, record it, wait `tau_ms`,
/// read the key from escrow, and insert a forgery at the front of the queue.
/// The next commitment of the forgery is all zeros: one nobody can open.
pub fn front_run(
    queue: &dyn QueueAccess,
    observed: &mut Observed,
    escrow: &EscrowReader,
    plan: &Plan,
    tau_ms: u64,
    clock: &mut dyn FnMut() -> u64,
    sleep: &mut dyn FnMut(u64),
) -> Result<FrontRun, FrontRunError> {
    let mut found = None;
    for attempt in 0..plan.polls.max(1) {
        let snapshot = queue.snapshot().map_err(FrontRunError::QueueUnavailable)?;
        if let Some(hit) = first_with_key(&snapshot) {
            found = Some(hit);
            break;
        }
        if attempt + 1 < plan.polls {
            sleep(plan.poll_ms);
        }
    }
    let (honest, pk) = found.ok_or(FrontRunError::NothingToOvertake)?;
    let observed_at = clock();
    observed.observe_body(
        &to_bytes(&Envelope::Submission(honest.clone())),
        false,
        Source::Queue,
        observed_at,
    );
    let recovered = escrow
        .recover(&pk, observed, tau_ms, sleep)
        .ok_or(FrontRunError::NotEscrowed)?;
    let auth = honest
        .authorizations
        .iter()
        .find(|a| a.pk == pk)
        .ok_or(FrontRunError::NothingToOvertake)?;
    let victim = Victim {
        domain: honest.domain,
        party: auth.party,
        lane: auth.delegation_id,
        alg: plan.alg,
    };
    let envelope = forge::reuse_key(
        &recovered,
        &victim,
        plan.submission_id,
        honest.max_sequencing_time,
        plan.command.clone(),
    );
    queue
        .insert_front(&envelope)
        .map_err(FrontRunError::QueueUnavailable)?;
    Ok(FrontRun {
        envelope,
        honest_id: honest.submission_id,
        honest,
        observed_at,
        inserted_at: clock(),
    })
}
