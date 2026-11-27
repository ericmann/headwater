// SPDX-License-Identifier: Apache-2.0

//! The in-memory sequencer. It decodes, queues, stamps record time and batches.
//! It re-implements no validity rule: `hw_ledger::build_batch` applies every entry.

use crate::clock::Clock;
use hw_crypto::registry::seal;
use hw_crypto::traits::{Attestor, SealKeyPair};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, build_batch};
use hw_types::alg::AlgId;
use hw_types::batch::Batch;
use hw_types::canon::from_bytes;
use hw_types::config::Config;
use hw_types::genesis::{Genesis, MLKEM_CT_LEN, Sealed};
use hw_types::records::Envelope;
use hw_types::reject::Reject;
use std::collections::VecDeque;
use std::sync::Arc;

/// Bytes a sealed body adds to the envelope it carries: ephemeral key, ML-KEM
/// ciphertext, nonce, the length prefix and the authentication tag.
const SEAL_OVERHEAD: u32 = (32 + MLKEM_CT_LEN + 12 + 4 + 16) as u32;

/// The domain genesis for this configuration.
pub fn make_genesis(
    config: &Config,
    ordering_pk: &[u8],
    seal_keys: &SealKeyPair,
    governance: Vec<Vec<u8>>,
    created_at: u64,
) -> Genesis {
    Genesis {
        domain_label: "headwater".into(),
        ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
        ordering_pk: ordering_pk.to_vec(),
        seal_x25519_pk: seal_keys.x25519_pk,
        seal_mlkem_pk: seal_keys.mlkem_pk.clone(),
        governance,
        threshold: config.governance.threshold,
        created_at,
    }
}

pub struct Sequencer {
    genesis: Genesis,
    config: Config,
    state: State,
    attestor: Box<dyn Attestor + Send>,
    seal_keys: SealKeyPair,
    clock: Arc<dyn Clock>,
    queue: VecDeque<Envelope>,
    batches: Vec<Batch>,
    last_record_time: u64,
    receipts: u128,
}

impl Sequencer {
    pub fn new(
        genesis: Genesis,
        config: Config,
        attestor: Box<dyn Attestor + Send>,
        seal_keys: SealKeyPair,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let state = genesis_state(&genesis, &config);
        Sequencer {
            genesis,
            config,
            state,
            attestor,
            seal_keys,
            clock,
            queue: VecDeque::new(),
            batches: Vec::new(),
            last_record_time: 0,
            receipts: 0,
        }
    }

    pub fn genesis(&self) -> &Genesis {
        &self.genesis
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The ordering service's own copy of the ledger state.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Queue one envelope. Nothing is validated here beyond decoding. A `sealed`
    /// body is opened first. Returns a 16-byte big-endian receipt counter.
    pub fn submit_bytes(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], Reject> {
        let max = self.config.limits.max_record_bytes;
        let plain;
        let bytes: &[u8] = if sealed {
            let s: Sealed = from_bytes(body, max.saturating_add(SEAL_OVERHEAD))
                .map_err(|_| Reject::Malformed)?;
            plain = seal().open(&self.seal_keys, &s).ok_or(Reject::Malformed)?;
            &plain
        } else {
            body
        };
        let envelope: Envelope = from_bytes(bytes, max).map_err(|_| Reject::Malformed)?;
        self.receipts += 1;
        self.queue.push_back(envelope);
        Ok(self.receipts.to_be_bytes())
    }

    /// Order up to `batch.max_entries` queued envelopes into one batch.
    pub fn tick(&mut self) -> Option<Batch> {
        if self.queue.is_empty() {
            return None;
        }
        let take = self.queue.len().min(self.config.batch.max_entries as usize);
        let now = self.clock.now_micros();
        let mut entries = Vec::with_capacity(take);
        for envelope in self.queue.drain(..take) {
            let t = now.max(self.last_record_time.saturating_add(1));
            self.last_record_time = t;
            entries.push((t, envelope));
        }
        let prev = self.batches.last().map(|b| b.header.clone());
        let batch = build_batch(&mut self.state, prev.as_ref(), entries, &*self.attestor);
        self.batches.push(batch.clone());
        Some(batch)
    }

    /// Batches with `header.height >= height`, in order. Heights start at 1.
    pub fn batches_from(&self, height: u64) -> Vec<Batch> {
        self.batches
            .iter()
            .filter(|b| b.header.height >= height)
            .cloned()
            .collect()
    }

    /// The height of the last batch, 0 before the first.
    pub fn height(&self) -> u64 {
        self.batches.len() as u64
    }

    /// The queued envelopes in arrival order (debug endpoint).
    pub fn queue_snapshot(&self) -> Vec<Envelope> {
        self.queue.iter().cloned().collect()
    }

    /// Put an envelope ahead of everything queued (debug endpoint).
    pub fn insert_front(&mut self, envelope: Envelope) {
        self.queue.push_front(envelope);
    }
}
