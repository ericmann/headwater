// SPDX-License-Identifier: Apache-2.0

//! How a participant reaches the ordering service.

use hw_sequencer::core::Sequencer;
use hw_types::batch::Batch;
use hw_types::canon::to_bytes;
use std::sync::{Arc, Mutex};

pub trait SequencerLink: Send {
    /// The canonical `Genesis`.
    fn genesis(&mut self) -> Result<Vec<u8>, String>;
    /// Submit a canonical `Envelope`, or a `Sealed` one when `sealed`.
    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String>;
    /// Batches with height at or above `from`; an HTTP link may wait up to `wait_ms`.
    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<Batch>, String>;
}

/// A link straight to an in-process sequencer, for tests and the in-process demo.
/// The caller ticks the sequencer; `wait_ms` is not honoured.
#[derive(Clone)]
pub struct InMemoryLink {
    seq: Arc<Mutex<Sequencer>>,
}

impl InMemoryLink {
    pub fn new(seq: Arc<Mutex<Sequencer>>) -> Self {
        InMemoryLink { seq }
    }

    fn locked(&self) -> Result<std::sync::MutexGuard<'_, Sequencer>, String> {
        self.seq
            .lock()
            .map_err(|_| "sequencer lock poisoned".to_string())
    }
}

impl SequencerLink for InMemoryLink {
    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        Ok(to_bytes(self.locked()?.genesis()))
    }

    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        self.locked()?
            .submit_bytes(body, sealed)
            .map_err(|r| r.as_str().to_string())
    }

    fn batches(&mut self, from: u64, _wait_ms: u64) -> Result<Vec<Batch>, String> {
        Ok(self.locked()?.batches_from(from))
    }
}
