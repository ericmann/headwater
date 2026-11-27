// SPDX-License-Identifier: Apache-2.0

//! PROTO 8: batches, entries, evidence, and the length-prefixed batch framing.

use crate::canon::{CanonError, Reader, Writer, from_bytes, to_bytes};
use crate::ids::DomainId;
use crate::records::Envelope;
use crate::reject::Outcome;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchHeader {
    pub domain: DomainId,
    /// Starts at 1.
    pub height: u64,
    /// `H("hw/batch/v1", previous header)`, or 32 zero bytes at height 1.
    pub prev_hash: [u8; 32],
    pub first_time: u64,
    pub last_time: u64,
    pub entry_root: [u8; 32],
    pub state_digest: [u8; 32],
    pub count: u32,
}

codec!(BatchHeader {
    domain: DomainId,
    height: u64,
    prev_hash: [u8; 32],
    first_time: u64,
    last_time: u64,
    entry_root: [u8; 32],
    state_digest: [u8; 32],
    count: u32,
});

impl BatchHeader {
    /// The canonical header: the input of `prev_hash` and of the attestation.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub record_time: u64,
    pub envelope: Envelope,
    /// 0 is `Accepted`, otherwise `Reject::index()`.
    pub outcome: u8,
}

codec!(Entry {
    record_time: u64,
    envelope: Envelope,
    outcome: u8,
});

impl Entry {
    pub fn outcome(&self) -> Option<Outcome> {
        Outcome::from_u8(self.outcome)
    }

    /// The canonical entry: the input of the Merkle leaf.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub header: BatchHeader,
    pub entries: Vec<Entry>,
    pub attestation: Vec<u8>,
}

codec!(Batch {
    header: BatchHeader,
    entries: Vec<Entry>,
    attestation: Vec<u8>,
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub entry: Entry,
    pub index: u32,
    pub path: Vec<[u8; 32]>,
    pub header: BatchHeader,
    pub attestation: Vec<u8>,
}

codec!(Evidence {
    entry: Entry,
    index: u32,
    path: Vec<[u8; 32]>,
    header: BatchHeader,
    attestation: Vec<u8>,
});

/// Frame batches for the feed and the log: each is `u32(len) || canonical Batch`.
pub fn encode_batches(batches: &[Batch]) -> Vec<u8> {
    let mut w = Writer::new();
    for b in batches {
        w.bytes(&to_bytes(b));
    }
    w.finish()
}

/// Inverse of [`encode_batches`]. `max_len` bounds each frame; a batch may exceed
/// `limits.max_record_bytes`, so the caller supplies its own bound.
pub fn decode_batches(bytes: &[u8], max_len: u32) -> Result<Vec<Batch>, CanonError> {
    let mut r = Reader::new(bytes, max_len);
    let mut out = Vec::new();
    while r.remaining() > 0 {
        let frame = r.bytes()?;
        out.push(from_bytes::<Batch>(frame, max_len)?);
    }
    Ok(out)
}
