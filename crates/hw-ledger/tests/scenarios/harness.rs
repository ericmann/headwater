// SPDX-License-Identifier: Apache-2.0

//! An in-test ordering service and three replicas. Time is a number the harness
//! advances; nothing here reads a clock or a file.

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::traits::{Attestor, KeyPair, RootScheme};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, build_batch, state_digest, verify_and_replay};
use hw_types::alg::AlgId;
use hw_types::batch::Batch;
use hw_types::canon::Writer;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::PartyId;
use hw_types::records::Envelope;
use hw_types::reject::Outcome;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Wraps a root scheme and counts its signatures.
pub struct CountingRoot {
    inner: &'static dyn RootScheme,
    signs: AtomicUsize,
}

impl CountingRoot {
    pub fn new(inner: &'static dyn RootScheme) -> Self {
        CountingRoot {
            inner,
            signs: AtomicUsize::new(0),
        }
    }

    pub fn signatures(&self) -> usize {
        self.signs.load(Ordering::SeqCst)
    }
}

impl RootScheme for CountingRoot {
    fn alg(&self) -> AlgId {
        self.inner.alg()
    }
    fn seed_len(&self) -> usize {
        self.inner.seed_len()
    }
    fn keygen(&self, seed: &[u8]) -> Option<KeyPair> {
        self.inner.keygen(seed)
    }
    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        self.signs.fetch_add(1, Ordering::SeqCst);
        self.inner.sign(sk, msg)
    }
    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        self.inner.verify(pk, msg, sig)
    }
    fn pk_len(&self) -> usize {
        self.inner.pk_len()
    }
    fn sig_len(&self) -> usize {
        self.inner.sig_len()
    }
}

/// Microseconds at which every scenario starts.
pub const START: u64 = 1_764_612_000_000_000;

pub struct Harness {
    pub ordering: State,
    pub replicas: [State; 3],
    attestor: MlDsa65Attestor,
    pub now: u64,
    last_time: u64,
    pending: Vec<Envelope>,
    pub batches: Vec<Batch>,
}

/// What one sealed entry came to.
#[derive(Clone, Copy, Debug)]
pub struct Sealed {
    pub record_time: u64,
    pub outcome: Outcome,
    pub batch: u64,
}

impl Harness {
    pub fn new() -> Harness {
        let attestor = MlDsa65Attestor::from_seed(&[42; 32]);
        let genesis = Genesis {
            domain_label: "scenarios".into(),
            ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
            ordering_pk: attestor.public_key(),
            seal_classical_pk: [4; 32],
            seal_kem_pk: vec![5],
            governance: vec![vec![7]],
            threshold: 1,
            created_at: START,
        };
        let config = Config::default();
        let state = genesis_state(&genesis, &config);
        Harness {
            replicas: [state.clone(), state.clone(), state.clone()],
            ordering: state,
            attestor,
            now: START,
            last_time: 0,
            pending: Vec::new(),
            batches: Vec::new(),
        }
    }

    pub fn submit(&mut self, envelope: Envelope) {
        self.pending.push(envelope);
    }

    pub fn advance(&mut self, micros: u64) {
        self.now += micros;
    }

    /// Order every pending envelope into one batch and replay it on all replicas.
    pub fn seal(&mut self) -> Vec<Sealed> {
        if self.pending.is_empty() {
            return Vec::new();
        }
        let mut entries = Vec::new();
        for env in std::mem::take(&mut self.pending) {
            let t = self.now.max(self.last_time + 1);
            self.last_time = t;
            entries.push((t, env));
        }
        let prev = self.batches.last().map(|b| b.header.clone());
        let batch = build_batch(&mut self.ordering, prev.as_ref(), entries, &self.attestor);
        for replica in &mut self.replicas {
            verify_and_replay(replica, prev.as_ref(), &batch, &self.attestor.public_key())
                .expect("replica replays the batch");
        }
        let height = batch.header.height;
        let out = batch
            .entries
            .iter()
            .map(|e| Sealed {
                record_time: e.record_time,
                outcome: Outcome::from_u8(e.outcome).expect("outcome code"),
                batch: height,
            })
            .collect();
        self.batches.push(batch);
        out
    }

    /// Submit one envelope and seal it on its own.
    pub fn run_one(&mut self, envelope: Envelope) -> Sealed {
        self.submit(envelope);
        self.seal()[0]
    }

    pub fn digests(&self) -> [[u8; 32]; 3] {
        [
            state_digest(&self.replicas[0]),
            state_digest(&self.replicas[1]),
            state_digest(&self.replicas[2]),
        ]
    }
}

/// Canonical `Iou` create arguments: `issuer || owner || amount`.
pub fn iou_args(issuer: &PartyId, owner: &PartyId, amount: u64) -> Vec<u8> {
    let mut w = Writer::new();
    w.array(&issuer.0).array(&owner.0).u64(amount);
    w.finish()
}
