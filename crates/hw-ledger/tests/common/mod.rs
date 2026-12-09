// SPDX-License-Identifier: Apache-2.0

//! Several domains, each with its own genesis, ordering attestor, governance and
//! clock, for the reassignment tests. Parties keep one root on every domain; lanes
//! are per domain. Nothing here reads a clock or a file.

// Each test binary uses its own part of this harness.
#![allow(dead_code)]

use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_crypto::traits::{Attestor, KeyPair, RootScheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, StaticSigner, approve_domain_link, approve_quantum_day,
    first_commitment, id_of, new_delegation, new_domain_link, new_quantum_day, new_registration,
    new_submission, party_of,
};
use hw_ledger::evidence::evidence;
use hw_ledger::hashes::{batch_hash, leaf_hash};
use hw_ledger::merkle::merkle_root;
use hw_ledger::state::genesis_state;
use hw_ledger::{InboundDecision, LinkState, State, build_batch};
use hw_types::alg::AlgId;
use hw_types::batch::{BatchHeader, Entry, Evidence};
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::Genesis;
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{Authorization, Command, DelegationKind, Envelope, Inbound, Scope};
use hw_types::reject::Outcome;
use std::collections::{BTreeMap, BTreeSet};

/// Microseconds at which the first domain's clock starts.
pub const START: u64 = 1_764_612_000_000_000;
/// Each domain's clock starts this much after the one before it, so a rule that
/// compared two domains' record times would show.
pub const YEAR: u64 = 31_536_000_000_000;

const GOVERNANCE_MEMBERS: u8 = 3;
const THRESHOLD: u32 = 2;

pub struct Domain {
    pub state: State,
    pub genesis: Genesis,
    attestor: MlDsa65Attestor,
    pub governance: Vec<KeyPair>,
    pub now: u64,
    prev: Option<BatchHeader>,
}

impl Domain {
    pub fn id(&self) -> DomainId {
        self.state.domain
    }
}

pub fn root() -> &'static dyn RootScheme {
    root_scheme(AlgId::MlDsa65).unwrap()
}

#[derive(Clone)]
pub struct Party {
    pub keys: KeyPair,
    pub id: PartyId,
}

pub fn party(n: u8) -> Party {
    let keys = root().keygen(&vec![n; root().seed_len()]).unwrap();
    let id = party_of(root(), &keys);
    Party { keys, id }
}

/// A scope that restricts nothing.
pub fn any() -> Scope {
    Scope {
        templates: Vec::new(),
        max_amount: None,
    }
}

/// A lane of one party on one domain.
pub enum Lane {
    Chain(ChainSigner),
    Static(StaticSigner),
}

impl Lane {
    pub fn authorize(
        &mut self,
        domain: &DomainId,
        sid: &SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Authorization {
        match self {
            Lane::Chain(s) => s.authorize(domain, sid, max_sequencing_time, command),
            Lane::Static(s) => s.authorize(domain, sid, max_sequencing_time, command),
        }
    }
}

pub struct Net {
    pub domains: Vec<Domain>,
    counter: u64,
}

/// Everything of a state but its lanes: links consumed by rule 7 stay consumed by
/// design when interpretation rejects.
#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    parties: BTreeSet<PartyId>,
    contracts: BTreeMap<ContractId, Contract>,
    links: BTreeMap<DomainId, LinkState>,
    retirement: BTreeMap<AlgId, u64>,
    pub outbound: BTreeMap<ReassignmentId, Contract>,
    pub inbound: BTreeMap<ReassignmentId, InboundDecision>,
}

impl Net {
    pub fn new(domains: u8) -> Net {
        let domains = (0..domains)
            .map(|i| {
                let attestor = MlDsa65Attestor::from_seed(&[40 + i; 32]);
                let governance: Vec<KeyPair> = (0..GOVERNANCE_MEMBERS)
                    .map(|m| {
                        root()
                            .keygen(&vec![100 + i * 10 + m; root().seed_len()])
                            .unwrap()
                    })
                    .collect();
                let start = START + u64::from(i) * YEAR;
                let genesis = Genesis {
                    domain_label: format!("d{i}"),
                    ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
                    ordering_pk: attestor.public_key(),
                    seal_classical_pk: [4; 32],
                    seal_kem_pk: vec![5],
                    governance: governance.iter().map(|k| k.pk.clone()).collect(),
                    threshold: THRESHOLD,
                    created_at: start,
                };
                Domain {
                    state: genesis_state(&genesis, &Config::default()),
                    genesis,
                    attestor,
                    governance,
                    now: start,
                    prev: None,
                }
            })
            .collect();
        Net {
            domains,
            counter: 0,
        }
    }

    pub fn id(&self, d: usize) -> DomainId {
        self.domains[d].id()
    }

    fn next(&mut self) -> u64 {
        self.counter += 1;
        self.counter
    }

    /// Order one envelope on domain `d` into an attested batch of its own.
    pub fn apply(&mut self, d: usize, envelope: Envelope) -> (Outcome, Evidence) {
        let domain = &mut self.domains[d];
        domain.now += 1;
        let batch = build_batch(
            &mut domain.state,
            domain.prev.as_ref(),
            vec![(domain.now, envelope)],
            &domain.attestor,
        );
        domain.prev = Some(batch.header.clone());
        let outcome = batch.entries[0].outcome().unwrap();
        (outcome, evidence(&batch, 0))
    }

    /// Domain `from` records `to`.
    pub fn link(&mut self, from: usize, to: usize, inbound: Inbound, active: bool) {
        let n = self.next();
        let mut nonce = [0u8; 16];
        nonce[..8].copy_from_slice(&n.to_be_bytes());
        let mut link = new_domain_link(
            self.id(from),
            self.domains[to].genesis.clone(),
            inbound,
            active,
            nonce,
        );
        for m in 0..THRESHOLD {
            approve_domain_link(&mut link, m, &self.domains[from].governance[m as usize]);
        }
        let (outcome, _) = self.apply(from, Envelope::DomainLink(link));
        assert_eq!(outcome, Outcome::Accepted, "link {from} -> {to}");
    }

    /// Both directions, accepting anything.
    pub fn link_both(&mut self, a: usize, b: usize) {
        self.link(a, b, Inbound::Any, true);
        self.link(b, a, Inbound::Any, true);
    }

    pub fn register(&mut self, d: usize, party: &Party) {
        let reg = new_registration(root(), &party.keys, "p");
        let (outcome, _) = self.apply(d, Envelope::PartyRegistration(reg));
        assert_eq!(outcome, Outcome::Accepted);
    }

    fn delegate(
        &mut self,
        d: usize,
        party: &Party,
        kind: DelegationKind,
        scope: Scope,
    ) -> DelegationId {
        let n = self.next();
        let mut nonce = [0u8; 16];
        nonce[..8].copy_from_slice(&n.to_be_bytes());
        let delegation = new_delegation(
            root(),
            &party.keys,
            DelegationParams {
                party: party.id,
                domain: self.id(d),
                kind,
                scope,
                not_before: 0,
                not_after: u64::MAX,
                max_uses: u64::MAX,
                supersedes: None,
                nonce,
            },
        );
        let id = id_of(&delegation);
        let (outcome, _) = self.apply(d, Envelope::Delegation(delegation));
        assert_eq!(outcome, Outcome::Accepted);
        id
    }

    pub fn chain_lane(&mut self, d: usize, party: &Party, scope: Scope) -> Lane {
        self.chain_lane_with(d, party, scope, AlgId::P256)
    }

    pub fn chain_lane_with(&mut self, d: usize, party: &Party, scope: Scope, alg: AlgId) -> Lane {
        let n = self.next();
        let mut seed = [0u8; 32];
        seed[..8].copy_from_slice(&n.to_be_bytes());
        let kind = DelegationKind::Chain {
            alg: alg.to_u8(),
            c1: first_commitment(alg, &seed),
        };
        let id = self.delegate(d, party, kind, scope);
        Lane::Chain(ChainSigner::new(alg, seed, party.id, id))
    }

    /// Retire `alg` on domain `d` as of its clock, leaving every other algorithm in
    /// service: an algorithm sunset (PROTO 9) as it would stand after its record took effect.
    pub fn retire(&mut self, d: usize, alg: AlgId) {
        let domain = &mut self.domains[d];
        domain.state.retirement.insert(alg, domain.now);
    }

    pub fn static_lane(&mut self, d: usize, party: &Party, scope: Scope) -> Lane {
        self.static_lane_with(d, party, scope, AlgId::MlDsa44)
    }

    pub fn static_lane_with(&mut self, d: usize, party: &Party, scope: Scope, alg: AlgId) -> Lane {
        let n = self.next();
        let scheme = lane_scheme(alg).unwrap();
        let mut seed = [0u8; 32];
        seed[..8].copy_from_slice(&n.to_be_bytes());
        let keys = scheme.keypair_from_bytes(&seed).unwrap();
        let kind = DelegationKind::Static {
            alg: alg.to_u8(),
            pk: keys.pk.clone(),
        };
        let id = self.delegate(d, party, kind, scope);
        Lane::Static(StaticSigner {
            alg,
            keys,
            party: party.id,
            delegation_id: id,
        })
    }

    /// Sign `command` on each lane and order it on domain `d`.
    pub fn submit(
        &mut self,
        d: usize,
        lanes: &mut [&mut Lane],
        command: Command,
    ) -> (Outcome, Evidence) {
        let n = self.next();
        let mut sid = [0u8; 16];
        sid[..8].copy_from_slice(&n.to_be_bytes());
        let sid = SubmissionId(sid);
        let domain = self.id(d);
        let max = u64::MAX;
        let authorizations = lanes
            .iter_mut()
            .map(|l| l.authorize(&domain, &sid, max, &command))
            .collect();
        let submission = new_submission(domain, sid, max, command, authorizations);
        self.apply(d, Envelope::Submission(submission))
    }

    /// Create `Iou { issuer, owner, amount }` on domain `d` with the issuer's lane.
    pub fn iou(
        &mut self,
        d: usize,
        issuer_lane: &mut Lane,
        issuer: PartyId,
        owner: PartyId,
        amount: u64,
    ) -> Contract {
        let before: BTreeSet<ContractId> =
            self.domains[d].state.contracts.keys().copied().collect();
        let command = Command::Create {
            template: "Iou".into(),
            args: IouArgs {
                issuer,
                owner,
                amount,
            }
            .to_bytes(),
        };
        let (outcome, _) = self.submit(d, &mut [issuer_lane], command);
        assert_eq!(outcome, Outcome::Accepted);
        self.domains[d]
            .state
            .contracts
            .values()
            .find(|c| !before.contains(&c.id))
            .unwrap()
            .clone()
    }

    /// Schedule a quantum day on domain `d` and move its clock past it.
    pub fn quantum_day(&mut self, d: usize) {
        let domain = &self.domains[d];
        let effective = domain.now + domain.state.rules.min_notice_ms * 1000 + 10;
        let affected = vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()];
        let nonce = [d as u8; 16];
        let approvals = (0..THRESHOLD)
            .map(|m| {
                approve_quantum_day(
                    m,
                    &domain.governance[m as usize],
                    domain.id(),
                    effective,
                    affected.clone(),
                    nonce,
                )
            })
            .collect();
        let record = new_quantum_day(domain.id(), effective, affected, nonce, approvals);
        let (outcome, _) = self.apply(d, Envelope::QuantumDay(record));
        assert_eq!(outcome, Outcome::Accepted);
        self.domains[d].now = effective;
    }

    /// Unassign `contract` from `from` towards `to` and return the evidence.
    pub fn unassign(
        &mut self,
        from: usize,
        lane: &mut Lane,
        contract: &Contract,
        to: usize,
    ) -> Evidence {
        let command = hw_ledger::build::unassign_command(contract, self.id(to));
        let (outcome, evidence) = self.submit(from, &mut [lane], command);
        assert_eq!(outcome, Outcome::Accepted, "unassign {from} -> {to}");
        evidence
    }

    /// Attest `envelope` on domain `d` with `outcome` without applying it: what a
    /// dishonest ordering operator can sign (PROTO 14.3).
    pub fn forge(&self, d: usize, envelope: Envelope, outcome: Outcome) -> Evidence {
        let domain = &self.domains[d];
        let entry = Entry {
            record_time: domain.now,
            envelope,
            outcome: outcome.to_u8(),
        };
        let header = BatchHeader {
            domain: domain.id(),
            height: 1,
            prev_hash: [0; 32],
            first_time: domain.now,
            last_time: domain.now,
            entry_root: merkle_root(&[leaf_hash(&entry)]).unwrap(),
            state_digest: [0; 32],
            count: 1,
        };
        let attestation = domain.attestor.attest(&batch_hash(&header));
        Evidence {
            entry,
            index: 0,
            path: Vec::new(),
            header,
            attestation,
        }
    }

    pub fn snapshot(&self, d: usize) -> Snapshot {
        let s = &self.domains[d].state;
        Snapshot {
            parties: s.parties.keys().copied().collect(),
            contracts: s.contracts.clone(),
            links: s.links.clone(),
            retirement: s.retirement.clone(),
            outbound: s.outbound.clone(),
            inbound: s.inbound.clone(),
        }
    }
}

/// A single domain whose genesis is version 2: it states the algorithms it accepts, its
/// ordering key signs under `ordering_alg` and its governance keys are `governance_alg`.
pub struct V2Domain {
    pub state: State,
    pub genesis: hw_types::genesis::Genesis2,
    pub attestor: Box<dyn Attestor + Send>,
    pub governance: Vec<KeyPair>,
    pub now: u64,
    pub prev: Option<BatchHeader>,
}

/// The `cnsa` profile as parameters; tests edit the lists and rows they care about.
pub fn cnsa_params() -> hw_types::genesis::DomainParams {
    use hw_types::alg::{Profile, Role};
    let p = Profile::Cnsa;
    hw_types::genesis::DomainParams {
        version: 2,
        domain_label: "v2".into(),
        ordering_alg: p.row(Role::Ordering),
        ordering_pk: Vec::new(),
        governance_alg: p.row(Role::Governance),
        governance: Vec::new(),
        threshold: THRESHOLD,
        seal_alg: p.row(Role::Seal),
        seal_classical_pk: vec![4; 49],
        seal_kem_pk: vec![5],
        root_algs: vec![p.row(Role::Root)],
        chain_algs: vec![p.row(Role::ChainLane)],
        static_algs: vec![p.row(Role::StaticLane)],
        created_at: START,
    }
}

/// A version-2 domain for `params`: the ordering and governance keys are made here from
/// fixed seeds under the algorithms `params` names; the key fields of `params` are ignored.
pub fn v2_domain(params: &hw_types::genesis::DomainParams) -> V2Domain {
    use hw_crypto::registry::{attestor, governance_scheme};
    use hw_ledger::hashes::domain_id_v2;
    use hw_ledger::state::genesis_state_params;
    use hw_types::genesis::{DomainParams, Genesis2};
    let attestor = attestor(params.ordering_alg, &[60; 32]).unwrap();
    let scheme = governance_scheme(params.governance_alg).unwrap();
    let governance: Vec<KeyPair> = (0..GOVERNANCE_MEMBERS)
        .map(|m| scheme.keygen(&vec![120 + m; scheme.seed_len()]).unwrap())
        .collect();
    let ids = |v: &[AlgId]| v.iter().map(|a| a.to_u8()).collect::<Vec<u8>>();
    let genesis = Genesis2 {
        domain_label: params.domain_label.clone(),
        ordering_alg: params.ordering_alg.to_u8(),
        ordering_pk: attestor.public_key(),
        seal_alg: params.seal_alg.to_u8(),
        seal_classical_pk: params.seal_classical_pk.clone(),
        seal_kem_pk: params.seal_kem_pk.clone(),
        governance_alg: params.governance_alg.to_u8(),
        governance: governance.iter().map(|k| k.pk.clone()).collect(),
        threshold: params.threshold,
        root_algs: ids(&params.root_algs),
        chain_algs: ids(&params.chain_algs),
        static_algs: ids(&params.static_algs),
        created_at: params.created_at,
    };
    let built = DomainParams::try_from(&genesis).unwrap();
    V2Domain {
        state: genesis_state_params(domain_id_v2(&genesis), &built, &Config::default()),
        genesis,
        attestor,
        governance,
        now: params.created_at,
        prev: None,
    }
}

impl V2Domain {
    /// Order one envelope into an attested batch of its own; the batch and its outcome.
    pub fn order(&mut self, envelope: Envelope) -> (Outcome, hw_types::batch::Batch) {
        self.now += 1;
        let batch = build_batch(
            &mut self.state,
            self.prev.as_ref(),
            vec![(self.now, envelope)],
            self.attestor.as_ref(),
        );
        self.prev = Some(batch.header.clone());
        (batch.entries[0].outcome().unwrap(), batch)
    }
}
