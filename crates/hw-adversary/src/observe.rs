// SPDX-License-Identifier: Apache-2.0

//! What the adversary has seen: for each public key, where and when it first
//! appeared. A key is only ever released after it shows up here.

use hw_types::batch::Batch;
use hw_types::canon::from_bytes;
use hw_types::records::Envelope;
use std::collections::BTreeMap;

/// Where a public key was first seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// In a published batch, at this height.
    Batch { height: u64 },
    /// On the network between participant and sequencer.
    Tap,
    /// In the sequencer's pre-ordering queue (scenario S12 only).
    Queue,
}

/// The first sighting of a key. `at_micros` is the record time for a batch entry and
/// the observer's own clock for a tap or queue read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub source: Source,
    pub at_micros: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Observed {
    seen: BTreeMap<Vec<u8>, Sighting>,
}

fn revealed_keys(envelope: &Envelope) -> Vec<&[u8]> {
    match envelope {
        Envelope::Submission(s) => s
            .authorizations
            .iter()
            .map(|a| a.pk.as_slice())
            .filter(|pk| !pk.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

impl Observed {
    pub fn new() -> Observed {
        Observed::default()
    }

    fn note(&mut self, pk: &[u8], sighting: Sighting) -> bool {
        if self.seen.contains_key(pk) {
            return false;
        }
        self.seen.insert(pk.to_vec(), sighting);
        true
    }

    /// Record the revealed key of every authorization in a batch. Returns how many
    /// keys were new.
    pub fn observe_batch(&mut self, batch: &Batch) -> usize {
        let source = Source::Batch {
            height: batch.header.height,
        };
        let mut fresh = 0;
        for entry in &batch.entries {
            for pk in revealed_keys(&entry.envelope) {
                let sighting = Sighting {
                    source,
                    at_micros: entry.record_time,
                };
                fresh += usize::from(self.note(pk, sighting));
            }
        }
        fresh
    }

    /// Record the keys in a raw request body. A sealed body is opaque, so it yields
    /// nothing; an unsealed one is a canonical `Envelope`. Returns how many keys
    /// were new.
    pub fn observe_body(
        &mut self,
        body: &[u8],
        sealed: bool,
        source: Source,
        at_micros: u64,
    ) -> usize {
        if sealed {
            return 0;
        }
        let Ok(envelope) = from_bytes::<Envelope>(body, u32::MAX) else {
            return 0;
        };
        let mut fresh = 0;
        for pk in revealed_keys(&envelope) {
            fresh += usize::from(self.note(pk, Sighting { source, at_micros }));
        }
        fresh
    }

    pub fn first_seen(&self, pk: &[u8]) -> Option<Sighting> {
        self.seen.get(pk).copied()
    }

    pub fn contains(&self, pk: &[u8]) -> bool {
        self.seen.contains_key(pk)
    }

    pub fn len(&self) -> usize {
        self.seen.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }

    /// Keys by where they were first seen: `(batch, tap, queue)`.
    pub fn counts(&self) -> (usize, usize, usize) {
        let mut c = (0, 0, 0);
        for s in self.seen.values() {
            match s.source {
                Source::Batch { .. } => c.0 += 1,
                Source::Tap => c.1 += 1,
                Source::Queue => c.2 += 1,
            }
        }
        c
    }

    /// How many keys were first seen before any batch published them (on the wire
    /// or in the queue).
    pub fn count_unpublished(&self) -> usize {
        self.seen
            .values()
            .filter(|s| !matches!(s.source, Source::Batch { .. }))
            .count()
    }
}
