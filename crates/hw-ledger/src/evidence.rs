// SPDX-License-Identifier: Apache-2.0

//! Evidence bundles (PROTO section 8): one entry, its Merkle path, the batch
//! header and the attestation. Verifiable offline with only the ordering key.

use crate::hashes::{batch_hash, leaf_hash};
use crate::merkle::{merkle_path, root_from_path};
use hw_crypto::registry::verify_attestation;
use hw_types::alg::AlgId;
use hw_types::batch::{Batch, Evidence};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceError {
    BadAttestation,
    IndexOutOfRange,
    RecordTimeOutsideBatch,
    EntryNotInBatch,
}

impl fmt::Display for EvidenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            EvidenceError::BadAttestation => {
                "the batch attestation does not verify under the ordering key"
            }
            EvidenceError::IndexOutOfRange => "the entry index is not inside the batch",
            EvidenceError::RecordTimeOutsideBatch => {
                "the entry record time lies outside the batch time range"
            }
            EvidenceError::EntryNotInBatch => {
                "the entry is not a member of the attested batch entry root"
            }
        };
        f.write_str(s)
    }
}

impl std::error::Error for EvidenceError {}

/// Evidence for the entry at `index`, or `None` when `index` is out of range.
pub fn try_evidence(batch: &Batch, index: u32) -> Option<Evidence> {
    let i = usize::try_from(index).ok()?;
    let entry = batch.entries.get(i)?.clone();
    let leaves: Vec<[u8; 32]> = batch.entries.iter().map(leaf_hash).collect();
    let path = merkle_path(&leaves, i)?;
    Some(Evidence {
        entry,
        index,
        path,
        header: batch.header.clone(),
        attestation: batch.attestation.clone(),
    })
}

/// Evidence for the entry at `index`.
///
/// # Panics
/// Panics when `index >= batch.entries.len()`; binaries call [`try_evidence`].
pub fn evidence(batch: &Batch, index: u32) -> Evidence {
    match try_evidence(batch, index) {
        Some(e) => e,
        None => panic!("evidence index {index} out of range"),
    }
}

/// Check an evidence bundle against the ordering algorithm and public key.
pub fn verify_evidence(
    evidence: &Evidence,
    ordering_alg: AlgId,
    ordering_pk: &[u8],
) -> Result<(), EvidenceError> {
    let h = &evidence.header;
    if !verify_attestation(
        ordering_alg,
        ordering_pk,
        &batch_hash(h),
        &evidence.attestation,
    ) {
        return Err(EvidenceError::BadAttestation);
    }
    if evidence.index >= h.count {
        return Err(EvidenceError::IndexOutOfRange);
    }
    let t = evidence.entry.record_time;
    if t < h.first_time || t > h.last_time {
        return Err(EvidenceError::RecordTimeOutsideBatch);
    }
    let root = root_from_path(
        leaf_hash(&evidence.entry),
        evidence.index,
        h.count,
        &evidence.path,
    );
    if root == Some(h.entry_root) {
        Ok(())
    } else {
        Err(EvidenceError::EntryNotInBatch)
    }
}
