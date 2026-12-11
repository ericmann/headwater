// SPDX-License-Identifier: Apache-2.0

//! The participant node: genesis, keystore, submit, and verify-and-replay of every
//! batch. Validity is decided by `hw_ledger::apply`, never here.

use crate::debug::DebugHooks;
use crate::escrow::{Escrow, EscrowSink};
use crate::keystore::Keystore;
use crate::lanes::{LaneLocal, Pending, ReanchorLog, Resign};
use crate::link::SequencerLink;
use hw_crypto::registry::root_scheme;
use hw_ledger::build::{new_registration, party_of, seal_for};
use hw_ledger::evidence::try_evidence;
use hw_ledger::hashes::{delegation_id, party_id};
use hw_ledger::state::genesis_state_of;
use hw_ledger::{Applier, Canonical, Divergence, State, verify_and_replay_with};
use hw_sequencer::clock::Clock;
use hw_sequencer::log::{BatchLog, read_batches};
use hw_types::alg::{AlgId, Role};
use hw_types::batch::{Batch, BatchHeader, Evidence};
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::{DomainGenesis, Genesis, Genesis2};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::Outcome;
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

/// Where one node keeps what it holds. A process following several domains gives each
/// node the same keystore and data directory and a domain directory of its own.
pub struct NodeParts {
    pub keystore: Keystore,
    /// Holds this domain's `batches.log`; `None` keeps no log.
    pub domain_dir: Option<PathBuf>,
    /// The process's data directory, where the escrow sink writes.
    pub data_dir: Option<PathBuf>,
}

impl NodeParts {
    /// The single-domain layout: `<data>/keystore` and `<data>/batches.log`.
    fn single(data_dir: Option<PathBuf>) -> Result<NodeParts, NodeError> {
        let keystore = Keystore::open(data_dir.as_ref().map(|d| d.join("keystore")))
            .map_err(NodeError::Local)?;
        Ok(NodeParts {
            keystore,
            domain_dir: data_dir.clone(),
            data_dir,
        })
    }
}

/// A source of random bytes, supplied by the caller.
pub type Entropy = Box<dyn FnMut(&mut [u8]) + Send>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeError {
    /// The link to the ordering service failed; the node may retry.
    Link(String),
    /// A batch did not verify or replay; the node has stopped.
    Divergence(Divergence),
    /// The node stopped earlier because of a divergence.
    Halted(String),
    /// A local problem: configuration, keystore, files, randomness.
    Local(String),
}

impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NodeError::Link(e) => write!(f, "link: {e}"),
            NodeError::Divergence(d) => write!(f, "divergence: {d}"),
            NodeError::Halted(e) => write!(f, "halted after {e}"),
            NodeError::Local(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for NodeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmissionStatus {
    Pending,
    Done {
        record_time: u64,
        outcome: Outcome,
        height: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyStatus {
    /// The party is in the replayed ledger state.
    pub registered: bool,
    /// The outcome of the registration envelope, once sequenced.
    pub outcome: Option<Outcome>,
    pub root_signatures: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Located {
    pub(crate) record_time: u64,
    pub(crate) outcome: Outcome,
    pub(crate) height: u64,
    pub(crate) entry: u32,
}

pub struct Participant {
    pub(crate) link: Box<dyn SequencerLink>,
    pub(crate) config: Config,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) entropy: Entropy,
    pub(crate) keystore: Keystore,
    pub(crate) genesis: DomainGenesis,
    pub(crate) state: State,
    batches: Vec<Batch>,
    log: Option<BatchLog>,
    pub(crate) submissions: BTreeMap<SubmissionId, Located>,
    delegations: BTreeMap<DelegationId, Outcome>,
    registrations: BTreeMap<PartyId, Outcome>,
    halted: Option<String>,
    pub(crate) lane_book: BTreeMap<DelegationId, LaneLocal>,
    pub(crate) escrow: Escrow,
    pub(crate) reanchors: BTreeMap<PartyId, u64>,
    pub(crate) pending: BTreeMap<SubmissionId, Pending>,
    pub(crate) resign_queue: Vec<Resign>,
    pub(crate) resubmitted: BTreeMap<SubmissionId, SubmissionId>,
    pub(crate) reanchor_log: Vec<ReanchorLog>,
    pub(crate) latest_record_time: u64,
    pub(crate) hooks: DebugHooks,
    pub(crate) held: Vec<Vec<u8>>,
    delegation_times: BTreeMap<DelegationId, u64>,
    applier: Arc<dyn Applier>,
}

/// The genesis a link served, of the version it says (D11).
pub(crate) fn decode_genesis(version: u8, bytes: &[u8]) -> Result<DomainGenesis, NodeError> {
    let undecodable = |e| NodeError::Local(format!("undecodable genesis: {e:?}"));
    match version {
        1 => from_bytes::<Genesis>(bytes, u32::MAX)
            .map(DomainGenesis::V1)
            .map_err(undecodable),
        2 => from_bytes::<Genesis2>(bytes, u32::MAX)
            .map(DomainGenesis::V2)
            .map_err(undecodable),
        v => Err(NodeError::Local(format!("unknown genesis version {v}"))),
    }
}

impl Participant {
    /// Fetch genesis, open the keystore and the verified batch copy under
    /// `data_dir` (if any) and replay what is already there.
    pub fn new(
        link: Box<dyn SequencerLink>,
        config: Config,
        data_dir: Option<PathBuf>,
        clock: Arc<dyn Clock>,
        entropy: Entropy,
    ) -> Result<Participant, NodeError> {
        Participant::with_applier(link, config, data_dir, clock, entropy, Arc::new(Canonical))
    }

    /// `new` with the ledger supplied by the caller (the simulation's sabotaged one);
    /// it is used for every batch, including those replayed from `batches.log` here.
    pub fn with_applier(
        link: Box<dyn SequencerLink>,
        config: Config,
        data_dir: Option<PathBuf>,
        clock: Arc<dyn Clock>,
        entropy: Entropy,
        applier: Arc<dyn Applier>,
    ) -> Result<Participant, NodeError> {
        let parts = NodeParts::single(data_dir)?;
        Participant::open_with_applier(link, config, parts, clock, entropy, applier)
    }

    /// A node over a keystore and directories supplied by the caller.
    pub fn open(
        link: Box<dyn SequencerLink>,
        config: Config,
        parts: NodeParts,
        clock: Arc<dyn Clock>,
        entropy: Entropy,
    ) -> Result<Participant, NodeError> {
        Participant::open_with_applier(link, config, parts, clock, entropy, Arc::new(Canonical))
    }

    /// `open` with the ledger supplied by the caller.
    pub fn open_with_applier(
        mut link: Box<dyn SequencerLink>,
        config: Config,
        parts: NodeParts,
        clock: Arc<dyn Clock>,
        entropy: Entropy,
        applier: Arc<dyn Applier>,
    ) -> Result<Participant, NodeError> {
        let NodeParts {
            keystore,
            domain_dir,
            data_dir,
        } = parts;
        let (version, bytes) = link.genesis_versioned().map_err(NodeError::Link)?;
        let genesis = decode_genesis(version, &bytes)?;
        let state = genesis_state_of(&genesis, &config)
            .map_err(|e| NodeError::Local(format!("the domain's genesis is not usable: {e}")))?;
        let mut node = Participant {
            link,
            config,
            clock,
            entropy,
            keystore,
            genesis,
            state,
            batches: Vec::new(),
            log: None,
            submissions: BTreeMap::new(),
            delegations: BTreeMap::new(),
            registrations: BTreeMap::new(),
            halted: None,
            lane_book: BTreeMap::new(),
            escrow: Escrow::new(EscrowSink::Off),
            reanchors: BTreeMap::new(),
            pending: BTreeMap::new(),
            resign_queue: Vec::new(),
            resubmitted: BTreeMap::new(),
            reanchor_log: Vec::new(),
            latest_record_time: 0,
            hooks: DebugHooks::none(),
            held: Vec::new(),
            delegation_times: BTreeMap::new(),
            applier,
        };
        node.escrow.set_sink(EscrowSink::for_config(
            node.config.adversary.escrow,
            data_dir.as_deref(),
        ));
        if let Some(dir) = domain_dir {
            std::fs::create_dir_all(&dir)
                .map_err(|e| NodeError::Local(format!("create {}: {e}", dir.display())))?;
            let path = dir.join("batches.log");
            if path.exists() {
                for batch in read_batches(&path).map_err(NodeError::Local)? {
                    node.accept(batch)?;
                }
            }
            node.log = Some(BatchLog::open(&path).map_err(NodeError::Local)?);
        }
        node.restore_lane_book();
        Ok(node)
    }

    fn check_running(&self) -> Result<(), NodeError> {
        match &self.halted {
            Some(why) => Err(NodeError::Halted(why.clone())),
            None => Ok(()),
        }
    }

    /// Verify, replay and index one batch. A divergence stops the node for good.
    fn accept(&mut self, batch: Batch) -> Result<(), NodeError> {
        let prev: Option<BatchHeader> = self.batches.last().map(|b| b.header.clone());
        let ordering_pk = self.state.params.ordering_pk.clone();
        if let Err(d) = verify_and_replay_with(
            &*self.applier,
            &mut self.state,
            prev.as_ref(),
            &batch,
            &ordering_pk,
        ) {
            self.halted = Some(format!("{d}"));
            return Err(NodeError::Divergence(d));
        }
        self.latest_record_time = batch.header.last_time;
        self.index(&batch);
        self.batches.push(batch);
        Ok(())
    }

    fn index(&mut self, batch: &Batch) {
        let height = batch.header.height;
        for (i, e) in batch.entries.iter().enumerate() {
            let Some(outcome) = e.outcome() else {
                continue;
            };
            match &e.envelope {
                Envelope::Submission(s) => {
                    // The first sequencing of an id is the one a holder waits for.
                    self.submissions.entry(s.submission_id).or_insert(Located {
                        record_time: e.record_time,
                        outcome,
                        height,
                        entry: u32::try_from(i).unwrap_or(u32::MAX),
                    });
                }
                Envelope::Delegation(d) => {
                    let id = delegation_id(d);
                    self.delegations.entry(id).or_insert(outcome);
                    self.delegation_times.entry(id).or_insert(e.record_time);
                }
                Envelope::PartyRegistration(r) => {
                    self.registrations
                        .entry(party_id(r.root_alg, &r.root_pk))
                        .or_insert(outcome);
                }
                Envelope::Revocation(_)
                | Envelope::QuantumDay(_)
                | Envelope::DomainLink(_)
                | Envelope::DomainLink2(_) => {}
            }
        }
    }

    /// Pull batches from the next height, verify and replay each. Returns how many
    /// were applied.
    pub fn sync(&mut self, wait_ms: u64) -> Result<usize, NodeError> {
        self.check_running()?;
        let next = self.height() + 1;
        let batches = self.link.batches(next, wait_ms).map_err(NodeError::Link)?;
        self.apply_batches(batches)
    }

    /// Verify and replay batches fetched elsewhere (a background poller that does
    /// not hold the node while it waits). Batches below the next height are skipped.
    pub fn apply_batches(&mut self, batches: Vec<Batch>) -> Result<usize, NodeError> {
        self.check_running()?;
        let next = self.height() + 1;
        let mut applied = 0;
        for batch in batches {
            if batch.header.height < next + applied as u64 {
                continue;
            }
            self.accept(batch)?;
            if let (Some(log), Some(last)) = (&mut self.log, self.batches.last()) {
                log.append(last).map_err(NodeError::Local)?;
            }
            applied += 1;
        }
        self.process_outcomes();
        Ok(applied)
    }

    /// Submit an already built envelope: sealed to the ordering service when
    /// `submit.sealed`, plain otherwise.
    pub fn submit_envelope(&mut self, envelope: &Envelope) -> Result<[u8; 16], NodeError> {
        self.submit_plain(&to_bytes(envelope))
    }

    /// `submit_envelope` for canonical bytes already in hand.
    fn submit_plain(&mut self, plain: &[u8]) -> Result<[u8; 16], NodeError> {
        self.check_running()?;
        if !self.config.submit.sealed {
            return self.link.submit(plain, false).map_err(NodeError::Link);
        }
        // Sealed by the domain's own algorithms: the form follows its genesis version.
        let (form, body) = seal_for(&self.state.params, plain, &mut *self.entropy)
            .ok_or_else(|| NodeError::Local("sealing failed".into()))?;
        self.link.submit_form(&body, form).map_err(NodeError::Link)
    }

    /// Generate a root key under `algs.root`, store it, and submit its `PartyRegistration`.
    pub fn create_party(&mut self, label: &str) -> Result<PartyId, NodeError> {
        self.create_party_with(label, None)
    }

    /// `create_party` with the root algorithm chosen for this party; `None` is `algs.root`.
    /// The name is resolved in the root role. An algorithm the domain does not accept is
    /// sent as given and the ledger answers `E_ALGORITHM` (D15).
    pub fn create_party_with(
        &mut self,
        label: &str,
        root_alg: Option<AlgId>,
    ) -> Result<PartyId, NodeError> {
        self.check_running()?;
        let alg = match root_alg {
            Some(a) => a,
            None => AlgId::by_role(Role::Root, &self.config.algs.root).ok_or_else(|| {
                NodeError::Local(format!("unknown root algorithm {}", self.config.algs.root))
            })?,
        };
        if !alg.is_root() {
            return Err(NodeError::Local(format!(
                "{} is not a root algorithm",
                alg.name()
            )));
        }
        let scheme = root_scheme(alg)
            .ok_or_else(|| NodeError::Local(format!("no scheme for {}", alg.name())))?;
        let mut seed = vec![0u8; scheme.seed_len()];
        (self.entropy)(&mut seed);
        let keys = scheme
            .keygen(&seed)
            .ok_or_else(|| NodeError::Local("root key generation failed".into()))?;
        let id = party_of(scheme, &keys);
        self.keystore
            .put_root(id, alg.to_u8(), seed)
            .map_err(NodeError::Local)?;
        let registration = new_registration(scheme, &keys, label);
        self.count_root_signature(&id);
        let envelope = to_bytes(&Envelope::PartyRegistration(registration));
        self.keystore
            .put_registration(id, envelope.clone())
            .map_err(NodeError::Local)?;
        self.submit_plain(&envelope)?;
        Ok(id)
    }

    /// The registration envelope of a party whose root this process holds, exactly as
    /// it was first submitted.
    pub fn registration_bytes(&self, party: &PartyId) -> Option<Vec<u8>> {
        self.keystore.registration(party)
    }

    /// Submit another process's registration envelope, byte for byte: a party is its
    /// root key on every domain, and anyone may relay its registration (PROTO 14.1).
    pub fn relay_registration(&mut self, bytes: &[u8]) -> Result<PartyId, NodeError> {
        self.relay_registration_receipt(bytes)
            .map(|(party, _)| party)
    }

    /// `relay_registration` with the sequencer's receipt for the submission.
    pub fn relay_registration_receipt(
        &mut self,
        bytes: &[u8],
    ) -> Result<(PartyId, [u8; 16]), NodeError> {
        let party = match from_bytes::<Envelope>(bytes, self.config.limits.max_record_bytes) {
            Ok(Envelope::PartyRegistration(r)) => party_id(r.root_alg, &r.root_pk),
            Ok(_) => return Err(NodeError::Local("not a party registration".into())),
            Err(e) => return Err(NodeError::Local(format!("undecodable registration: {e}"))),
        };
        let receipt = self.submit_plain(bytes)?;
        Ok((party, receipt))
    }

    pub(crate) fn count_root_signature(&mut self, party: &PartyId) {
        self.keystore.count_root_signature(party);
    }

    pub fn root_signature_count(&self, party: &PartyId) -> u64 {
        self.keystore.root_signature_count(party)
    }

    pub fn party_status(&self, id: &PartyId) -> PartyStatus {
        PartyStatus {
            registered: self.state.parties.contains_key(id),
            outcome: self.registrations.get(id).copied(),
            root_signatures: self.root_signature_count(id),
        }
    }

    /// The outcome of a sequenced delegation, if it has been sequenced.
    pub fn delegation_outcome(&self, id: &DelegationId) -> Option<Outcome> {
        self.delegations.get(id).copied()
    }

    /// The height of the last verified batch.
    pub fn height(&self) -> u64 {
        self.batches.len() as u64
    }

    pub fn health(&self) -> (u64, [u8; 32]) {
        (self.height(), self.applier.state_digest(&self.state))
    }

    pub fn submission(&self, id: &SubmissionId) -> SubmissionStatus {
        match self.submissions.get(id) {
            Some(l) => SubmissionStatus::Done {
                record_time: l.record_time,
                outcome: l.outcome,
                height: l.height,
            },
            None => SubmissionStatus::Pending,
        }
    }

    /// Active contracts, optionally filtered by template and by a signatory or
    /// observer.
    pub fn contracts(&self, template: Option<&str>, party: Option<PartyId>) -> Vec<Contract> {
        self.state
            .contracts
            .values()
            .filter(|c| template.is_none_or(|t| c.template == t))
            .filter(|c| {
                party.is_none_or(|p| c.signatories.contains(&p) || c.observers.contains(&p))
            })
            .cloned()
            .collect()
    }

    /// Evidence for a sequenced submission, from the verified batch copy.
    pub fn evidence(&self, id: &SubmissionId) -> Option<Evidence> {
        let l = self.submissions.get(id)?;
        let batch = self
            .batches
            .get(usize::try_from(l.height).ok()?.checked_sub(1)?)?;
        try_evidence(batch, l.entry)
    }

    /// The latest accepted `Unassign` of `contract` towards `target` above `height`, in
    /// the verified batch copy.
    pub(crate) fn accepted_unassign(
        &self,
        contract: &ContractId,
        target: &DomainId,
        height: u64,
    ) -> Option<SubmissionId> {
        let above = usize::try_from(height).ok()?;
        self.batches
            .iter()
            .skip(above)
            .rev()
            .flat_map(|b| b.entries.iter().rev())
            .find_map(|e| match &e.envelope {
                Envelope::Submission(s) if e.outcome() == Some(Outcome::Accepted) => {
                    match &s.command {
                        Command::Unassign {
                            contract_id,
                            target: to,
                            ..
                        } if contract_id == contract && to == target => Some(s.submission_id),
                        _ => None,
                    }
                }
                _ => None,
            })
    }

    pub fn domain_genesis(&self) -> &DomainGenesis {
        &self.genesis
    }

    /// The node's state, writable, so a test can put a retirement or a link in front of an
    /// API route without ordering the records that would make it. Never used by a binary.
    #[doc(hidden)]
    pub fn state_mut_for_test(&mut self) -> &mut State {
        &mut self.state
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Replace the escrow sink (tests and the in-process demo).
    pub fn set_escrow_sink(&mut self, sink: EscrowSink) {
        self.escrow.set_sink(sink);
    }

    /// Install debug hooks (parsed from `HW_DEBUG_DROP` by the binary).
    pub fn set_debug_hooks(&mut self, hooks: DebugHooks) {
        self.hooks = hooks;
    }

    /// Canonical envelope bytes the drop hook signed but did not send.
    pub fn held(&self) -> Vec<Vec<u8>> {
        self.held.clone()
    }

    /// The command this one was re-signed as after its lane failed.
    pub fn resubmitted_as(&self, id: &SubmissionId) -> Option<SubmissionId> {
        self.resubmitted.get(id).copied()
    }

    /// The record time of the highest batch verified so far.
    pub fn latest_record_time(&self) -> u64 {
        self.latest_record_time
    }

    /// The record time at which a delegation was sequenced.
    pub fn delegation_record_time(&self, id: &DelegationId) -> Option<u64> {
        self.delegation_times.get(id).copied()
    }

    pub fn keystore(&self) -> &Keystore {
        &self.keystore
    }

    pub fn now_micros(&self) -> u64 {
        self.clock.now_micros()
    }
}
