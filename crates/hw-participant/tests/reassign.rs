// SPDX-License-Identifier: Apache-2.0

//! The reassignment orchestrator (SPEC 6.3) over two in-memory sequencers, `coop` and
//! `main`, linked by their test governance keys.

use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::{Attestor, KeyPair, RootScheme};
use hw_ledger::build::{
    approve_domain_link, approve_quantum_day, assign_command, new_domain_link, new_quantum_day,
};
use hw_ledger::quantum_day::quantum_day_time;
use hw_participant::{
    Domains, InMemoryLink, Journal, JournalEntry, LaneRequest, Participant, ReassignError,
    ReassignState, SequencerLink, SubmissionStatus, parse_domains,
};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope, Inbound};
use hw_types::reject::{Outcome, Reject};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const START: u64 = 6_000_000_000;
const COOP: usize = 0;
const MAIN: usize = 1;
const NAMES: [&str; 2] = ["coop", "main"];

fn config() -> Config {
    let mut c = Config::default();
    c.algs.root = "ml-dsa-65".into();
    c
}

fn scheme() -> &'static dyn RootScheme {
    root_scheme(AlgId::MlDsa65).unwrap()
}

fn governance(domain: usize) -> Vec<KeyPair> {
    (0..3u8)
        .map(|i| {
            let seed = vec![70 + 10 * domain as u8 + i; scheme().seed_len()];
            scheme().keygen(&seed).unwrap()
        })
        .collect()
}

/// What the test makes of the participant's link to one sequencer.
#[derive(Default)]
struct Wire {
    /// Submissions fail, as with a sequencer that cannot be reached.
    down: bool,
    /// This many submissions are accepted and thrown away.
    swallow: usize,
    /// The journal as it stood at each submission.
    seen: Vec<(usize, Vec<JournalEntry>)>,
}

struct Link {
    domain: usize,
    inner: InMemoryLink,
    wires: Arc<Mutex<[Wire; 2]>>,
    journal: Option<PathBuf>,
}

/// The entries on disk, read from a copy so the participant's file is left alone.
fn on_disk(path: &Path) -> Vec<JournalEntry> {
    let copy = path.with_extension("copy");
    std::fs::copy(path, &copy).unwrap();
    Journal::open(&copy).unwrap().entries().cloned().collect()
}

impl SequencerLink for Link {
    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        self.inner.genesis()
    }

    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        let mut wires = self.wires.lock().unwrap();
        let wire = &mut wires[self.domain];
        if let Some(path) = self.journal.as_ref().filter(|p| p.exists()) {
            wire.seen.push((self.domain, on_disk(path)));
        }
        if wire.down {
            return Err("unreachable".into());
        }
        if wire.swallow > 0 {
            wire.swallow -= 1;
            return Ok([0; 16]);
        }
        self.inner.submit(body, sealed)
    }

    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<hw_types::batch::Batch>, String> {
        self.inner.batches(from, wait_ms)
    }
}

struct Rig {
    clock: Arc<TestClock>,
    seqs: Vec<Arc<Mutex<Sequencer>>>,
    wires: Arc<Mutex<[Wire; 2]>>,
    dir: tempfile::TempDir,
    domains: Option<Domains>,
    /// Holder of the contract and one of its reassigners.
    owner: PartyId,
    opens: u8,
}

impl Rig {
    fn new() -> Rig {
        let clock = Arc::new(TestClock::new(START));
        let seqs = (0..2)
            .map(|d| {
                let mut config = config();
                config.domain.label = NAMES[d].into();
                let seed = [d as u8 + 1; 32];
                let attestor = MlDsa65Attestor::from_seed(&seed);
                let seal_keys = seal().keygen(&[7; 96]);
                let genesis = make_genesis(
                    &config,
                    &attestor.public_key(),
                    &seal_keys,
                    governance(d).iter().map(|k| k.pk.clone()).collect(),
                    START,
                );
                Arc::new(Mutex::new(Sequencer::new(
                    genesis,
                    config,
                    Box::new(MlDsa65Attestor::from_seed(&seed)),
                    seal_keys,
                    clock.clone(),
                )))
            })
            .collect();
        let mut rig = Rig {
            clock,
            seqs,
            wires: Arc::default(),
            dir: tempfile::tempdir().unwrap(),
            domains: None,
            owner: PartyId([0; 32]),
            opens: 0,
        };
        rig.open();
        rig.owner = rig.party("M", &[COOP, MAIN]);
        rig
    }

    /// Build the participant over its data directory, as a start or restart does.
    fn open(&mut self) {
        self.domains = None;
        self.opens += 1;
        let specs = parse_domains("coop=0,main=1", "0").unwrap();
        let journal = self.dir.path().join("reassign.journal");
        let (seqs, wires) = (self.seqs.clone(), self.wires.clone());
        let mut byte = self.opens.wrapping_mul(53);
        let domains = Domains::open(
            &specs,
            &config(),
            Some(self.dir.path().to_path_buf()),
            self.clock.clone(),
            move |spec| {
                let domain: usize = spec.url.parse().unwrap();
                Box::new(Link {
                    domain,
                    inner: InMemoryLink::new(seqs[domain].clone()),
                    wires: wires.clone(),
                    journal: Some(journal.clone()),
                })
            },
            move || {
                byte = byte.wrapping_add(101);
                let mut byte = byte;
                Box::new(move |buf: &mut [u8]| {
                    for b in buf.iter_mut() {
                        byte = byte.wrapping_mul(31).wrapping_add(17);
                        *b = byte;
                    }
                })
            },
        )
        .unwrap();
        self.domains = Some(domains);
    }

    fn domains(&mut self) -> &mut Domains {
        self.domains.as_mut().unwrap()
    }

    fn id(&mut self, d: usize) -> DomainId {
        self.domains().resolve(Some(NAMES[d])).unwrap()
    }

    fn node(&mut self, d: usize) -> &mut Participant {
        let id = self.id(d);
        self.domains().node_mut(&id).unwrap()
    }

    /// Order what is queued and let both nodes verify it, without the orchestrator.
    fn order(&mut self) {
        self.clock.advance(1000);
        for d in [COOP, MAIN] {
            self.seqs[d].lock().unwrap().tick();
            let node = self.node(d);
            node.sync(0).unwrap();
            node.pump_resubmissions();
        }
    }

    fn settle(&mut self) {
        for _ in 0..8 {
            self.order();
            self.domains().step_reassignments().unwrap();
        }
    }

    /// A party registered, with a `Chain` lane, on each of `on`.
    fn party(&mut self, label: &str, on: &[usize]) -> PartyId {
        let party = self.node(on[0]).create_party(label).unwrap();
        let bytes = self.node(on[0]).registration_bytes(&party).unwrap();
        for d in &on[1..] {
            self.node(*d).relay_registration(&bytes).unwrap();
        }
        self.order();
        for d in on {
            self.node(*d)
                .create_lanes(
                    party,
                    LaneRequest {
                        count: 1,
                        ..LaneRequest::default()
                    },
                )
                .unwrap();
        }
        self.order();
        party
    }

    fn link(&mut self, from: usize, to: usize, inbound: Inbound) {
        let own = self.id(from);
        let peer = self.node(to).domain_genesis().v1().cloned().unwrap();
        let nonce = [self.opens + from as u8 * 3 + to as u8 + inbound as u8 * 9; 16];
        let mut link = new_domain_link(own, peer, inbound, true, nonce);
        for (i, keys) in (0..2).zip(governance(from)) {
            approve_domain_link(&mut link, i, &keys);
        }
        self.seqs[from]
            .lock()
            .unwrap()
            .submit_bytes(&to_bytes(&Envelope::DomainLink(link)), false)
            .unwrap();
        self.order();
    }

    /// A quantum day on `d`, with the clock moved past it and a record sequenced so the
    /// participant sees it as effective.
    fn quantum_day(&mut self, d: usize) {
        let notice = config().quantum_day.min_notice_ms * 1000;
        let effective = START + 10_000_000 + notice;
        let affected = vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()];
        let domain = self.id(d);
        let keys = governance(d);
        let approvals = [0u32, 1]
            .iter()
            .map(|m| {
                let key = &keys[*m as usize];
                approve_quantum_day(*m, key, domain, effective, affected.clone(), [1; 16])
            })
            .collect();
        let q = new_quantum_day(domain, effective, affected, [1; 16], approvals);
        self.seqs[d]
            .lock()
            .unwrap()
            .submit_bytes(&to_bytes(&Envelope::QuantumDay(q)), false)
            .unwrap();
        self.order();
        assert_eq!(quantum_day_time(self.node(d).state()), Some(effective));
        self.clock.set(effective + 1_000_000);
        self.node(d).create_party("trigger").unwrap();
        for _ in 0..4 {
            self.order();
        }
        assert!(self.node(d).latest_record_time() >= effective);
    }

    fn outcome(&mut self, d: usize, id: &SubmissionId) -> Option<Outcome> {
        match self.node(d).submission(id) {
            SubmissionStatus::Done { outcome, .. } => Some(outcome),
            SubmissionStatus::Pending => None,
        }
    }

    /// Both domains record each other.
    fn linked() -> Rig {
        let mut rig = Rig::new();
        rig.link(COOP, MAIN, Inbound::Any);
        rig.link(MAIN, COOP, Inbound::Any);
        rig
    }

    /// An `Iou` on `coop` issued by `issuer` to the owner.
    fn iou(&mut self, issuer: PartyId) -> ContractId {
        let owner = self.owner;
        let command = Command::Create {
            template: "Iou".into(),
            args: IouArgs {
                issuer,
                owner,
                amount: 100,
            }
            .to_bytes(),
        };
        let before: Vec<ContractId> = self.contracts(COOP).iter().map(|c| c.id).collect();
        self.node(COOP)
            .submit_command(issuer, command, Vec::new(), None, None)
            .unwrap();
        self.order();
        self.contracts(COOP)
            .into_iter()
            .map(|c| c.id)
            .find(|id| !before.contains(id))
            .unwrap()
    }

    fn contracts(&mut self, d: usize) -> Vec<Contract> {
        self.node(d).contracts(None, None)
    }

    fn holds(&mut self, d: usize, id: ContractId) -> bool {
        self.contracts(d).iter().any(|c| c.id == id)
    }

    fn start(&mut self, contract: ContractId) -> u64 {
        let (from, to, party) = (self.id(COOP), self.id(MAIN), self.owner);
        self.domains()
            .start_reassignment(contract, from, to, party)
            .unwrap()
            .local_id
    }

    fn entry(&mut self, local_id: u64) -> JournalEntry {
        self.domains().journal().entry(local_id).unwrap().clone()
    }

    fn states(&mut self, local_id: u64) -> Vec<ReassignState> {
        self.domains().journal().states(local_id).to_vec()
    }
}

use ReassignState::{Assigned, Reclaimed, Refused, Started, Unassigned};

#[test]
fn orchestrator_moves_a_contract_and_journals_every_state() {
    let mut r = Rig::linked();
    let iou = r.iou(r.owner);
    let (from, to, party) = (r.id(COOP), r.id(MAIN), r.owner);
    // Refused before anything is written: not on the source, or not a party held here.
    for (contract, who, want) in [
        (ContractId([9; 32]), party, ReassignError::NotActive),
        (iou, PartyId([9; 32]), ReassignError::UnknownParty),
    ] {
        let got = r.domains().start_reassignment(contract, from, to, who);
        assert_eq!(got.unwrap_err(), want);
    }
    assert_eq!(r.domains().journal().entries().count(), 0);

    let id = r.start(iou);
    assert_eq!(r.entry(id).state, Started);
    r.settle();
    let entry = r.entry(id);
    assert_eq!(entry.state, Assigned);
    assert_eq!(entry.last_code, None);
    assert!(entry.reassignment_id.is_some() && entry.evidence.is_some());
    assert_eq!(entry.assign_submissions.len(), 1);
    assert_eq!(r.states(id), [Started, Unassigned, Assigned]);
    assert!(r.holds(MAIN, iou) && !r.holds(COOP, iou));
    // A second look at the file gives the same history.
    let reread = Journal::open(&r.dir.path().join("reassign.journal")).unwrap();
    assert_eq!(reread.states(id), r.states(id));
    assert_eq!(reread.entry(id), Some(&entry));
}

#[test]
fn journal_is_fsynced_before_each_submission_it_depends_on() {
    let mut r = Rig::linked();
    let iou = r.iou(r.owner);
    for wire in r.wires.lock().unwrap().iter_mut() {
        wire.seen.clear();
    }
    let id = r.start(iou);
    r.settle();
    assert_eq!(r.entry(id).state, Assigned);
    let wires = r.wires.lock().unwrap();
    // The first submission to the source is the unassign: the file already says so.
    let (_, at_unassign) = &wires[COOP].seen[0];
    assert_eq!(at_unassign[0].state, Started);
    assert!(at_unassign[0].assign_submissions.is_empty());
    // The first to the target is the assign: unassigned, with its evidence and id.
    let (_, at_assign) = &wires[MAIN].seen[0];
    assert_eq!(at_assign[0].state, Unassigned);
    assert!(at_assign[0].evidence.is_some());
    assert_eq!(at_assign[0].assign_submissions.len(), 1);
}

#[test]
fn rejected_unassign_records_failed_with_the_code() {
    // The source records no link for the target.
    let mut r = Rig::new();
    let iou = r.iou(r.owner);
    let id = r.start(iou);
    r.settle();
    let entry = r.entry(id);
    assert_eq!(entry.state, ReassignState::Failed(Reject::UnknownDomain));
    assert_eq!(entry.last_code, Some(Reject::UnknownDomain));
    assert!(entry.assign_submissions.is_empty());
    assert!(r.holds(COOP, iou));
}

/// `main` takes post-quantum moves only, and the owner holds `Chain` lanes: refused.
fn refused() -> (Rig, ContractId, u64) {
    let mut r = Rig::new();
    r.link(COOP, MAIN, Inbound::Any);
    r.link(MAIN, COOP, Inbound::PqOnly);
    let iou = r.iou(r.owner);
    let id = r.start(iou);
    r.settle();
    (r, iou, id)
}

#[test]
fn refused_assign_records_refused_and_never_reclaims_on_its_own() {
    let (mut r, iou, id) = refused();
    r.settle();
    let entry = r.entry(id);
    assert_eq!(entry.state, Refused);
    assert_eq!(entry.last_code, Some(Reject::QuantumDay));
    // The refusal was not signed again, and nothing was reclaimed.
    assert_eq!(entry.assign_submissions.len(), 1);
    assert!(entry.reclaim_submissions.is_empty());
    assert!(!r.holds(COOP, iou) && !r.holds(MAIN, iou));
}

#[test]
fn reclaim_on_request_records_reclaimed() {
    let (mut r, iou, id) = refused();
    let rid = r.entry(id).reassignment_id.unwrap();
    let owner = r.owner;
    r.domains().reclaim_reassignment(rid, owner).unwrap();
    assert_eq!(r.entry(id).state, Refused, "until the source accepts it");
    r.settle();
    assert_eq!(r.entry(id).state, Reclaimed);
    assert_eq!(r.states(id), [Started, Unassigned, Refused, Reclaimed]);
    assert!(r.holds(COOP, iou) && !r.holds(MAIN, iou));
    let again = r.domains().reclaim_reassignment(rid, owner);
    assert!(matches!(again, Err(ReassignError::WrongState(_))));
}

#[test]
fn resume_of_started_finds_the_unassign_in_the_log() {
    let mut r = Rig::linked();
    let iou = r.iou(r.owner);
    let id = r.start(iou);
    // The source orders the unassign, and the participant stops before seeing it.
    r.clock.advance(1000);
    r.seqs[COOP].lock().unwrap().tick();
    r.open();
    let height = r.node(COOP).height();
    r.domains().resume_reassignments().unwrap();
    assert_eq!(r.entry(id).state, Started, "nothing decided unseen");
    r.settle();
    assert_eq!(r.entry(id).state, Assigned);
    assert!(r.node(COOP).height() > height);
    assert!(r.holds(MAIN, iou));
    // One unassign only: the log was read before anything was sent.
    let unassigns: usize = r.seqs[COOP]
        .lock()
        .unwrap()
        .batches_from(1)
        .iter()
        .flat_map(|b| &b.entries)
        .filter(|e| {
            matches!(&e.envelope, Envelope::Submission(s)
                if matches!(s.command, Command::Unassign { .. }))
        })
        .count();
    assert_eq!(unassigns, 1);
}

/// The unassign is accepted and the assign cannot be sent.
fn stuck_unassigned() -> (Rig, ContractId, u64) {
    let mut r = Rig::linked();
    let iou = r.iou(r.owner);
    r.wires.lock().unwrap()[MAIN].down = true;
    let id = r.start(iou);
    r.settle();
    assert_eq!(r.entry(id).state, Unassigned);
    (r, iou, id)
}

#[test]
fn resume_of_unassigned_submits_the_assign() {
    let (mut r, iou, id) = stuck_unassigned();
    r.wires.lock().unwrap()[MAIN].down = false;
    r.open();
    r.domains().resume_reassignments().unwrap();
    r.settle();
    assert_eq!(r.entry(id).state, Assigned);
    assert!(r.holds(MAIN, iou));
}

#[test]
fn replay_on_resume_counts_as_assigned_when_active_on_target() {
    let mut r = Rig::linked();
    let iou = r.iou(r.owner);
    // The orchestrator's assign is lost on the way to the target.
    r.wires.lock().unwrap()[MAIN].swallow = 1;
    let id = r.start(iou);
    r.settle();
    let entry = r.entry(id);
    assert_eq!(entry.state, Unassigned);
    assert_eq!(entry.assign_submissions.len(), 1);
    // A restart: nothing is tracked, and the lane the lost assign used is superseded.
    r.open();
    r.order();
    r.order();
    // Somebody else delivers the assign before the orchestrator looks.
    let command = assign_command(entry.contract, entry.evidence.unwrap());
    let owner = r.owner;
    r.node(MAIN)
        .submit_command(owner, command, Vec::new(), None, None)
        .unwrap();
    r.order();
    r.order();
    assert!(r.holds(MAIN, iou));
    r.domains().resume_reassignments().unwrap();
    r.settle();
    let entry = r.entry(id);
    assert_eq!(entry.assign_submissions.len(), 2);
    let last = entry.assign_submissions[1].id;
    assert_eq!(
        r.outcome(MAIN, &last),
        Some(Outcome::Rejected(Reject::Replay))
    );
    assert_eq!(entry.state, Assigned);
    assert_eq!(entry.last_code, None);
}

#[test]
fn an_earlier_refusal_settles_refused_when_a_later_assign_gets_replay() {
    let mut r = Rig::linked();
    r.quantum_day(MAIN);
    let iou = r.iou(r.owner);
    let id = r.start(iou);
    // The source orders the unassign; the assign is queued at the target, unordered.
    r.clock.advance(1000);
    r.seqs[COOP].lock().unwrap().tick();
    r.node(COOP).sync(0).unwrap();
    r.domains().step_reassignments().unwrap();
    assert_eq!(r.entry(id).assign_submissions.len(), 1);
    // A restart before the target orders it: the assign is sent a second time, on the
    // owner's Static lane, which a restart keeps.
    r.open();
    r.domains().resume_reassignments().unwrap();
    assert_eq!(r.entry(id).assign_submissions.len(), 2);
    r.settle();
    let entry = r.entry(id);
    let [first, second] = [0, 1].map(|i| entry.assign_submissions[i].id);
    assert_eq!(
        r.outcome(MAIN, &first),
        Some(Outcome::Rejected(Reject::QuantumDay))
    );
    assert_eq!(
        r.outcome(MAIN, &second),
        Some(Outcome::Rejected(Reject::Replay))
    );
    assert_eq!(entry.state, Refused);
    assert_eq!(entry.last_code, Some(Reject::QuantumDay));

    let owner = r.owner;
    let rid = entry.reassignment_id.unwrap();
    r.domains().reclaim_reassignment(rid, owner).unwrap();
    r.settle();
    assert_eq!(r.entry(id).state, Reclaimed);
    assert!(r.holds(COOP, iou) && !r.holds(MAIN, iou));
}

#[test]
fn a_re_signed_submission_is_followed_by_the_journal() {
    let mut r = Rig::linked();
    let iou = r.iou(r.owner);
    r.wires.lock().unwrap()[MAIN].swallow = 1;
    let id = r.start(iou);
    r.settle();
    assert_eq!(r.entry(id).state, Unassigned);
    let first = r.entry(id).assign_submissions[0].id;
    // The deadline passes on the target: the holder rule signs the assign again.
    r.clock
        .advance(config().submit.max_sequencing_ms * 1000 + 1_000_000);
    r.node(MAIN).create_party("later").unwrap();
    r.settle();
    let again = r.node(MAIN).resubmitted_as(&first).unwrap();
    let entry = r.entry(id);
    let ids: Vec<SubmissionId> = entry.assign_submissions.iter().map(|s| s.id).collect();
    assert_eq!(ids, [first, again]);
    assert_eq!(r.outcome(MAIN, &again), Some(Outcome::Accepted));
    assert_eq!(entry.state, Assigned);
    assert!(r.holds(MAIN, iou));
}

#[test]
fn unknown_party_is_retried_only_when_asked() {
    let mut r = Rig::linked();
    // The issuer is known to the source only.
    let issuer = r.party("CU", &[COOP]);
    let iou = r.iou(issuer);
    let id = r.start(iou);
    r.settle();
    let entry = r.entry(id);
    assert_eq!(entry.state, Unassigned);
    assert_eq!(entry.last_code, Some(Reject::UnknownParty));
    assert_eq!(entry.assign_submissions.len(), 1);
    let bytes = r.node(COOP).registration_bytes(&issuer).unwrap();
    r.node(MAIN).relay_registration(&bytes).unwrap();
    r.settle();
    r.domains().resume_reassignments().unwrap();
    r.settle();
    assert_eq!(r.entry(id).assign_submissions.len(), 1, "not on its own");
    r.domains().retry_reassignment(id).unwrap();
    r.settle();
    assert_eq!(r.entry(id).state, Assigned);
    assert!(r.holds(MAIN, iou));
    let again = r.domains().retry_reassignment(id);
    assert!(matches!(again, Err(ReassignError::WrongState(_))));
}

#[test]
fn a_lost_assign_is_resubmitted_after_its_max_sequencing_time() {
    let mut r = Rig::linked();
    let iou = r.iou(r.owner);
    r.wires.lock().unwrap()[MAIN].swallow = 1;
    let id = r.start(iou);
    r.settle();
    assert_eq!(r.entry(id).state, Unassigned);
    assert_eq!(r.entry(id).assign_submissions.len(), 1);
    // Time passes on the target; something else makes a batch.
    r.clock
        .advance(config().submit.max_sequencing_ms * 1000 + 1_000_000);
    r.node(MAIN).create_party("later").unwrap();
    r.settle();
    let entry = r.entry(id);
    assert_eq!(entry.state, Assigned, "{:?}", entry.last_code);
    assert!(entry.assign_submissions.len() >= 2);
    assert!(r.holds(MAIN, iou));
}
