// SPDX-License-Identifier: Apache-2.0

//! The in-memory sequencer. It decodes, queues, stamps record time and batches.
//! It re-implements no validity rule: `hw_ledger::build_batch` applies every entry.

use crate::clock::Clock;
use hw_crypto::registry::{seal, seal2};
use hw_crypto::traits::{Attestor, Seal2KeyPair, SealKeyPair};
use hw_ledger::state::{genesis_state, genesis_state_of};
use hw_ledger::{Applier, Canonical, State, build_batch_with, verify_and_replay_with};
use hw_types::alg::{self, AlgId, Role};
use hw_types::batch::{Batch, BatchHeader};
use hw_types::canon::from_bytes;
use hw_types::config::Config;
use hw_types::genesis::{
    DomainGenesis, DomainParams, Genesis, Genesis2, Sealed, Sealed2, V1_KEM_CT_LEN,
};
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

/// How a body submitted to the ordering service is wrapped (PROTO 11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealedForm {
    /// A canonical envelope.
    Plain,
    /// A version-1 `Sealed`.
    Sealed,
    /// A version-2 `Sealed2`.
    Sealed2,
}

/// What a `Sealed2` of `row` adds to the envelope it carries: the algorithm byte, the
/// ephemeral value and the KEM ciphertext (sizes from the algorithm table), the nonce, the
/// authentication tag and the length prefixes.
fn seal2_overhead(row: AlgId) -> u32 {
    let eph = row.classical_ephemeral_len().unwrap_or(0);
    let ct = row.kem_ct_len().unwrap_or(0);
    (1 + eph + ct + 12 + 4 + 4 + 4 + 16) as u32
}

/// The domain genesis for this configuration, version 1.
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

/// The sealing keys of a domain: the version-1 pair, or the pair of a version-2 seal row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SealKeys {
    V1(SealKeyPair),
    V2(Seal2KeyPair),
}

impl From<SealKeyPair> for SealKeys {
    fn from(k: SealKeyPair) -> Self {
        SealKeys::V1(k)
    }
}

impl From<Seal2KeyPair> for SealKeys {
    fn from(k: Seal2KeyPair) -> Self {
        SealKeys::V2(k)
    }
}

impl SealKeys {
    fn classical_pk(&self) -> Vec<u8> {
        match self {
            SealKeys::V1(k) => k.classical_pk().to_vec(),
            SealKeys::V2(k) => k.classical_pk.clone(),
        }
    }

    fn kem_pk(&self) -> Vec<u8> {
        match self {
            SealKeys::V1(k) => k.kem_pk().to_vec(),
            SealKeys::V2(k) => k.kem_pk.clone(),
        }
    }
}

/// Names of one role, comma-separated, as the identifiers they stand for, ascending and
/// without duplicates (PROTO 12). An empty value is an empty list.
fn role_list(key: &str, value: &str, role: Role) -> Result<Vec<AlgId>, String> {
    let mut rows = Vec::new();
    if !value.trim().is_empty() {
        for name in value.split(',') {
            let row = AlgId::by_role(role, name.trim())
                .ok_or_else(|| format!("{key}: {name:?} is not an algorithm of that role"))?;
            rows.push(row);
        }
    }
    rows.sort();
    rows.dedup();
    Ok(rows)
}

fn role_row(key: &str, value: &str, role: Role) -> Result<AlgId, String> {
    AlgId::by_role(role, value.trim())
        .ok_or_else(|| format!("{key}: {value:?} is not an algorithm of that role"))
}

/// The algorithm rows a configuration chooses.
struct Chosen {
    ordering: AlgId,
    governance: AlgId,
    seal: AlgId,
    roots: Vec<AlgId>,
    chains: Vec<AlgId>,
    statics: Vec<AlgId>,
}

fn chosen(config: &Config) -> Result<Chosen, String> {
    Ok(Chosen {
        ordering: role_row("algs.ordering", &config.algs.ordering, Role::Ordering)?,
        governance: role_row("algs.governance", &config.algs.governance, Role::Governance)?,
        seal: role_row("algs.seal", &config.algs.seal, Role::Seal)?,
        roots: role_list("genesis.root_algs", &config.genesis.root_algs, Role::Root)?,
        chains: role_list(
            "genesis.chain_algs",
            &config.genesis.chain_algs,
            Role::ChainLane,
        )?,
        statics: role_list(
            "genesis.static_algs",
            &config.genesis.static_algs,
            Role::StaticLane,
        )?,
    })
}

/// Whether the choices are the ones PROTO 12 gives a version-1 genesis.
fn fits_version_1(c: &Chosen) -> bool {
    c.ordering == alg::V1_ORDERING
        && c.governance == alg::V1_GOVERNANCE
        && c.seal == alg::V1_SEAL
        && c.roots == alg::V1_ROOT_ALGS
        && c.chains == alg::V1_CHAIN_ALGS
        && c.statics == alg::V1_STATIC_ALGS
}

/// The genesis version `config` asks for, checked against what it chooses: a message that
/// names the key when the choices cannot be written at that version or are not valid
/// `DomainParams`.
pub fn genesis_version(config: &Config) -> Result<u8, String> {
    let c = chosen(config)?;
    match config.genesis.version {
        1 if !fits_version_1(&c) => Err(
            "genesis.version is 1, but the algorithms chosen (algs.ordering, algs.governance, algs.seal and the genesis.*_algs lists) need version 2"
                .to_string(),
        ),
        1 => Ok(1),
        _ => {
            if c.roots.is_empty() {
                return Err("genesis.root_algs is empty".to_string());
            }
            if c.statics.is_empty() {
                return Err("genesis.static_algs is empty".to_string());
            }
            Ok(2)
        }
    }
}

/// The rows of the seal and ordering algorithms of `config`, for generating keys.
pub fn key_rows(config: &Config) -> Result<(AlgId, AlgId), String> {
    let c = chosen(config)?;
    Ok((c.ordering, c.seal))
}

/// The domain genesis for `config`: version 1 when `genesis.version` is 1 and every choice
/// is in the version-1 sets, version 2 as configured otherwise (PROTO 12). The ordering key
/// and the sealing keys are those of the rows `config` names.
pub fn make_domain_genesis(
    config: &Config,
    ordering_pk: &[u8],
    seal_keys: &SealKeys,
    governance: Vec<Vec<u8>>,
    created_at: u64,
) -> Result<DomainGenesis, String> {
    let c = chosen(config)?;
    if genesis_version(config)? == 1 {
        let SealKeys::V1(keys) = seal_keys else {
            return Err("genesis.version is 1 but the sealing keys are for version 2".to_string());
        };
        return Ok(DomainGenesis::V1(make_genesis(
            config,
            ordering_pk,
            keys,
            governance,
            created_at,
        )));
    }
    let ids = |rows: &[AlgId]| rows.iter().map(|a| a.to_u8()).collect::<Vec<u8>>();
    let genesis = Genesis2 {
        domain_label: config.domain.label.clone(),
        ordering_alg: c.ordering.to_u8(),
        ordering_pk: ordering_pk.to_vec(),
        seal_alg: c.seal.to_u8(),
        seal_classical_pk: seal_keys.classical_pk(),
        seal_kem_pk: seal_keys.kem_pk(),
        governance_alg: c.governance.to_u8(),
        governance,
        threshold: config.governance.threshold,
        root_algs: ids(&c.roots),
        chain_algs: ids(&c.chains),
        static_algs: ids(&c.statics),
        created_at,
    };
    DomainParams::try_from(&genesis).map_err(|e| e.to_string())?;
    Ok(DomainGenesis::V2(genesis))
}

pub struct Sequencer {
    genesis: DomainGenesis,
    config: Config,
    state: State,
    attestor: Box<dyn Attestor + Send>,
    seal_keys: SealKeys,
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
        Sequencer::assemble(
            DomainGenesis::V1(genesis),
            state,
            config,
            attestor,
            SealKeys::V1(seal_keys),
            clock,
            applier,
        )
    }

    /// A sequencer for a genesis of either version. Refuses a version-2 genesis whose
    /// algorithms are not valid `DomainParams`.
    pub fn with_domain(
        genesis: DomainGenesis,
        config: Config,
        attestor: Box<dyn Attestor + Send>,
        seal_keys: SealKeys,
        clock: Arc<dyn Clock>,
        applier: Arc<dyn Applier>,
    ) -> Result<Self, String> {
        let state = genesis_state_of(&genesis, &config).map_err(|e| e.to_string())?;
        Ok(Sequencer::assemble(
            genesis, state, config, attestor, seal_keys, clock, applier,
        ))
    }

    fn assemble(
        genesis: DomainGenesis,
        state: State,
        config: Config,
        attestor: Box<dyn Attestor + Send>,
        seal_keys: SealKeys,
        clock: Arc<dyn Clock>,
        applier: Arc<dyn Applier>,
    ) -> Self {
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
        let seq = Sequencer::with_applier(genesis, config, attestor, seal_keys, clock, applier);
        seq.replay(batches)
    }

    /// `restore_with_applier` for a genesis of either version.
    pub fn restore_domain(
        genesis: DomainGenesis,
        config: Config,
        attestor: Box<dyn Attestor + Send>,
        seal_keys: SealKeys,
        clock: Arc<dyn Clock>,
        batches: Vec<Batch>,
        applier: Arc<dyn Applier>,
    ) -> Result<Self, String> {
        Sequencer::with_domain(genesis, config, attestor, seal_keys, clock, applier)?
            .replay(batches)
    }

    fn replay(self, batches: Vec<Batch>) -> Result<Self, String> {
        let mut seq = self;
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

    /// The genesis, of whichever version.
    pub fn domain_genesis(&self) -> &DomainGenesis {
        &self.genesis
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The ordering service's own copy of the ledger state.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// `submit_form` for a body that is plain or a version-1 `Sealed`.
    pub fn submit_bytes(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], Reject> {
        let form = if sealed {
            SealedForm::Sealed
        } else {
            SealedForm::Plain
        };
        self.submit_form(body, form)
    }

    /// Queue one envelope. Nothing is validated here beyond decoding. A sealed body is
    /// opened first, and only in the form of the domain's genesis version (PROTO 11): a
    /// `Sealed` on version 1, a `Sealed2` of the genesis `seal_alg` on version 2. The wrong
    /// form is `E_ALGORITHM` and a body that does not open is `E_MALFORMED`; either way
    /// nothing is queued. Returns a 16-byte big-endian receipt counter.
    pub fn submit_form(&mut self, body: &[u8], form: SealedForm) -> Result<[u8; 16], Reject> {
        let max = self.config.limits.max_record_bytes;
        let version = self.genesis.version();
        let plain;
        let bytes: &[u8] = match form {
            SealedForm::Plain => body,
            SealedForm::Sealed => {
                let SealKeys::V1(keys) = &self.seal_keys else {
                    return Err(Reject::Algorithm);
                };
                let s: Sealed = from_bytes(body, max.saturating_add(seal_overhead()))
                    .map_err(|_| Reject::Malformed)?;
                plain = seal().open(keys, &s).ok_or(Reject::Malformed)?;
                &plain
            }
            SealedForm::Sealed2 => {
                let SealKeys::V2(keys) = &self.seal_keys else {
                    return Err(Reject::Algorithm);
                };
                debug_assert_eq!(version, 2);
                let row = self.state.params.seal_alg;
                let s: Sealed2 = from_bytes(body, max.saturating_add(seal2_overhead(row)))
                    .map_err(|_| Reject::Malformed)?;
                if s.alg != row.to_u8() {
                    return Err(Reject::Algorithm);
                }
                let scheme = seal2(row).ok_or(Reject::Algorithm)?;
                plain = scheme.open(keys, &s).ok_or(Reject::Malformed)?;
                &plain
            }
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
