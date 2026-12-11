// SPDX-License-Identifier: Apache-2.0

//! How a participant reaches the ordering service.

use hw_sequencer::core::Sequencer;
use hw_types::batch::Batch;
use hw_types::canon::to_bytes;
use hw_types::genesis::SealedForm;
use std::sync::{Arc, Mutex};

pub trait SequencerLink: Send {
    /// The canonical `Genesis`.
    fn genesis(&mut self) -> Result<Vec<u8>, String>;
    /// The genesis with its version: `(1, Genesis bytes)` or `(2, Genesis2 bytes)`. A link
    /// that only knows version-1 genesis bytes answers version 1.
    fn genesis_versioned(&mut self) -> Result<(u8, Vec<u8>), String> {
        self.genesis().map(|bytes| (1, bytes))
    }
    /// Submit a canonical `Envelope`, or a `Sealed` one when `sealed`.
    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String>;
    /// Submit a body in one of the sealed forms. A link that only knows `submit` carries a
    /// plain envelope or a version-1 `Sealed`, and refuses a `Sealed2`.
    fn submit_form(&mut self, body: &[u8], form: SealedForm) -> Result<[u8; 16], String> {
        match form {
            SealedForm::Plain => self.submit(body, false),
            SealedForm::Sealed => self.submit(body, true),
            SealedForm::Sealed2 => Err("this link cannot carry a Sealed2".to_string()),
        }
    }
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
        match self.locked()?.domain_genesis().v1() {
            Some(g) => Ok(to_bytes(g)),
            None => Err("the domain has a version-2 genesis".to_string()),
        }
    }

    fn genesis_versioned(&mut self) -> Result<(u8, Vec<u8>), String> {
        let locked = self.locked()?;
        let genesis = locked.domain_genesis();
        Ok((genesis.version(), genesis.canonical_bytes()))
    }

    fn submit_form(&mut self, body: &[u8], form: SealedForm) -> Result<[u8; 16], String> {
        self.locked()?
            .submit_form(body, form)
            .map_err(|r| r.as_str().to_string())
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
