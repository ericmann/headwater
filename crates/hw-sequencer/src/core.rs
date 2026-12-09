// SPDX-License-Identifier: Apache-2.0

//! The in-memory sequencer. It decodes, queues, stamps record time and batches.
//! It re-implements no validity rule: `hw_ledger::build_batch` applies every entry.

use crate::clock::Clock;
use hw_crypto::registry::seal;
use hw_crypto::traits::{Attestor, SealKeyPair};
use hw_ledger::state::genesis_state;
use hw_ledger::{Applier, Canonical, State, build_batch_with, verify_and_replay_with};
use hw_types::alg;
use hw_types::batch::{Batch, BatchHeader};
use hw_types::canon::from_bytes;
use hw_types::config::Config;
use hw_types::genesis::{Genesis, Sealed, V1_KEM_CT_LEN};
use hw_types::records::Envelope;
use hw_types::reject::Reject;
use std::collections::VecDeque;
use std::sync::Arc;

/// Bytes a sealed body adds to the envelope it carries: ephemeral key, KEM
/// ciphertext (sizes from the algorithm table), nonce, the length prefix and the
/// authentication tag.
fn seal_overhead() -> u32 {
    let eph = alg::V1_SEAL.classical_ephemeral_len().unwrap_or(0);
    (eph + V1_KEM_CT_LEN + 12 + 4 + 16) as u32
}

/// The domain genesis for this configuration.
pub fn make_genesis(
    config: &Config,
    ordering_pk: &[u8],
    seal_keys: &SealKeyPair,
    governance: Vec<Vec<u8>>,
    created_at: u64,
) -> Genesis {
    Genesis {
        domain_label: config.domain.label.clone(),
        ordering_alg: alg::V1_ORDERING.to_u8(),
        ordering_pk: ordering_pk.to_vec(),
        seal_classical_pk: *seal_keys.classical_pk(),
        seal_kem_pk: seal_keys.kem_pk().to_vec(),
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
    applier: Arc<dyn Applier>,
}

impl Sequencer {
    pub fn new(
        genesis: Genesis,
        config: Config,
        attestor: Box<dyn Attestor + Send>,
        seal_keys: SealKeyPair,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Sequencer::with_applier(
            genesis,
            config,
            attestor,
            seal_keys,
            clock,
            Arc::new(Canonical),
        )
    }

    /// `new` with the ledger supplied by the caller (the simulation's sabotaged one).
    pub fn with_applier(
        genesis: Genesis,
        config: Config,
        attestor: Box<dyn Attestor + Send>,
        seal_keys: SealKeyPair,
        clock: Arc<dyn Clock>,
        applier: Arc<dyn Applier>,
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
            applier,
        }
    }

    /// Rebuild a sequencer from a verified batch log: every batch is replayed through
    /// `verify_and_replay`, and record time continues above the last logged one.
    pub fn restore(
        genesis: Genesis,
        config: Config,
        attestor: Box<dyn Attestor + Send>,
        seal_keys: SealKeyPair,
        clock: Arc<dyn Clock>,
        batches: Vec<Batch>,
    ) -> Result<Self, String> {
        Sequencer::restore_with_applier(
            genesis,
            config,
            attestor,
            seal_keys,
            clock,
            batches,
            Arc::new(Canonical),
        )
    }

    /// `restore` with the ledger supplied by the caller.
    pub fn restore_with_applier(
        genesis: Genesis,
        config: Config,
        attestor: Box<dyn Attestor + Send>,
        seal_keys: SealKeyPair,
        clock: Arc<dyn Clock>,
        batches: Vec<Batch>,
        applier: Arc<dyn Applier>,
    ) -> Result<Self, String> {
        let mut seq = Sequencer::with_applier(genesis, config, attestor, seal_keys, clock, applier);
        let pk = seq.attestor.public_key();
        let mut prev: Option<BatchHeader> = None;
        for batch in &batches {
            verify_and_replay_with(&*seq.applier, &mut seq.state, prev.as_ref(), batch, &pk)
                .map_err(|e| format!("batch {} does not replay: {e}", batch.header.height))?;
            prev = Some(batch.header.clone());
        }
        seq.last_record_time = prev.map_or(0, |h| h.last_time);
        seq.batches = batches;
        Ok(seq)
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
            let s: Sealed = from_bytes(body, max.saturating_add(seal_overhead()))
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
        let batch = build_batch_with(
            &*self.applier,
            &mut self.state,
            prev.as_ref(),
            entries,
            &*self.attestor,
        );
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
