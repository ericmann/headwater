// SPDX-License-Identifier: Apache-2.0

//! Building batches (the ordering side) and verifying and replaying them (a replica).

use crate::apply::apply;
use crate::digest::state_digest;
use crate::hashes::{batch_hash, leaf_hash};
use crate::merkle::merkle_root;
use crate::state::State;
use hw_crypto::registry::verify_attestation;
use hw_crypto::traits::Attestor;
use hw_types::batch::{Batch, BatchHeader, Entry};
use hw_types::records::Envelope;
use hw_types::reject::Outcome;
use std::fmt;

/// Why a replica refuses a batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divergence {
    BadAttestation,
    WrongDomain,
    BadLink,
    BadCount,
    BadEntryRoot,
    BadRecordTime,
    OutcomeMismatch { index: u32 },
    StateDigestMismatch,
}

impl fmt::Display for Divergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Divergence::BadAttestation => {
                f.write_str("the batch attestation does not verify under the ordering key")
            }
            Divergence::WrongDomain => f.write_str("the batch belongs to another domain"),
            Divergence::BadLink => {
                f.write_str("the batch height or previous-batch hash does not follow the chain")
            }
            Divergence::BadCount => f.write_str("the batch count is zero or not the entry count"),
            Divergence::BadEntryRoot => f.write_str("the entry root does not match the entries"),
            Divergence::BadRecordTime => {
                f.write_str("record times are not strictly increasing or do not match the header")
            }
            Divergence::OutcomeMismatch { index } => {
                write!(f, "entry {index} has a different outcome on replay")
            }
            Divergence::StateDigestMismatch => {
                f.write_str("the state digest differs after replaying the batch")
            }
        }
    }
}

impl std::error::Error for Divergence {}

/// The ledger a batch builder or a replica runs. The canonical ledger is `Canonical`;
/// the simulation installs a sabotaged one to check that the invariants notice.
pub trait Applier: Send + Sync {
    /// Decide one envelope at `record_time` and update `state`.
    fn apply(&self, state: &mut State, record_time: u64, envelope: &Envelope) -> Outcome;
    /// The digest of `state` a batch header records.
    fn state_digest(&self, state: &State) -> [u8; 32];
}

/// `hw_ledger::apply` and `hw_ledger::state_digest`: the only validity decision.
pub struct Canonical;

impl Applier for Canonical {
    fn apply(&self, state: &mut State, record_time: u64, envelope: &Envelope) -> Outcome {
        apply(state, record_time, envelope)
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        state_digest(state)
    }
}

/// Apply each `(record_time, envelope)` in order and seal the result in a batch.
/// The caller assigns record times; rejected envelopes stay in the batch.
///
/// # Panics
/// Panics when `entries` is empty: an empty batch is never produced.
pub fn build_batch(
    state: &mut State,
    prev: Option<&BatchHeader>,
    entries: Vec<(u64, Envelope)>,
    attestor: &dyn Attestor,
) -> Batch {
    build_batch_with(&Canonical, state, prev, entries, attestor)
}

/// `build_batch` with the ledger supplied by the caller.
///
/// # Panics
/// Panics when `entries` is empty: an empty batch is never produced.
pub fn build_batch_with(
    applier: &dyn Applier,
    state: &mut State,
    prev: Option<&BatchHeader>,
    entries: Vec<(u64, Envelope)>,
    attestor: &dyn Attestor,
) -> Batch {
    assert!(
        !entries.is_empty(),
        "build_batch requires at least one entry"
    );
    let built: Vec<Entry> = entries
        .into_iter()
        .map(|(record_time, envelope)| {
            let outcome = applier.apply(state, record_time, &envelope).to_u8();
            Entry {
                record_time,
                envelope,
                outcome,
            }
        })
        .collect();
    let leaves: Vec<[u8; 32]> = built.iter().map(leaf_hash).collect();
    let entry_root = merkle_root(&leaves).unwrap_or([0u8; 32]);
    let first_time = built.first().map_or(0, |e| e.record_time);
    let last_time = built.last().map_or(0, |e| e.record_time);
    let header = BatchHeader {
        domain: state.domain,
        height: prev.map_or(1, |p| p.height.saturating_add(1)),
        prev_hash: prev.map_or([0u8; 32], batch_hash),
        first_time,
        last_time,
        entry_root,
        state_digest: applier.state_digest(state),
        count: u32::try_from(built.len()).unwrap_or(u32::MAX),
    };
    let attestation = attestor.attest(&batch_hash(&header));
    Batch {
        header,
        entries: built,
        attestation,
    }
}

/// Verify a batch and replay it onto `state`. Checks before replay leave `state`
/// untouched; after a replay error the state is unspecified and the caller must stop.
pub fn verify_and_replay(
    state: &mut State,
    prev: Option<&BatchHeader>,
    batch: &Batch,
    ordering_pk: &[u8],
) -> Result<(), Divergence> {
    verify_and_replay_with(&Canonical, state, prev, batch, ordering_pk)
}

/// `verify_and_replay` with the ledger supplied by the caller.
pub fn verify_and_replay_with(
    applier: &dyn Applier,
    state: &mut State,
    prev: Option<&BatchHeader>,
    batch: &Batch,
    ordering_pk: &[u8],
) -> Result<(), Divergence> {
    let h = &batch.header;
    if !verify_attestation(
        state.params.ordering_alg,
        ordering_pk,
        &batch_hash(h),
        &batch.attestation,
    ) {
        return Err(Divergence::BadAttestation);
    }
    if h.domain != state.domain {
        return Err(Divergence::WrongDomain);
    }
    let (want_height, want_prev) = prev.map_or((1, [0u8; 32]), |p| {
        (p.height.saturating_add(1), batch_hash(p))
    });
    if h.height != want_height || h.prev_hash != want_prev {
        return Err(Divergence::BadLink);
    }
    if h.count == 0 || u64::from(h.count) != batch.entries.len() as u64 {
        return Err(Divergence::BadCount);
    }
    let leaves: Vec<[u8; 32]> = batch.entries.iter().map(leaf_hash).collect();
    if merkle_root(&leaves) != Some(h.entry_root) {
        return Err(Divergence::BadEntryRoot);
    }
    let times: Vec<u64> = batch.entries.iter().map(|e| e.record_time).collect();
    let increasing = times.windows(2).all(|w| w[0] < w[1]);
    let above_prev = prev.is_none_or(|p| times[0] > p.last_time);
    if !increasing
        || !above_prev
        || h.first_time != times[0]
        || h.last_time != times[times.len() - 1]
    {
        return Err(Divergence::BadRecordTime);
    }
    for (i, e) in batch.entries.iter().enumerate() {
        let out = applier.apply(state, e.record_time, &e.envelope).to_u8();
        if out != e.outcome {
            return Err(Divergence::OutcomeMismatch {
                index: u32::try_from(i).unwrap_or(u32::MAX),
            });
        }
    }
    if applier.state_digest(state) != h.state_digest {
        return Err(Divergence::StateDigestMismatch);
    }
    Ok(())
}
