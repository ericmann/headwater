// SPDX-License-Identifier: Apache-2.0

//! The pause switch and the resume of scenario S17, over two in-memory sequencers. The
//! process exit of the binary is a callback here.

use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::build::{approve_domain_link, new_domain_link};
use hw_participant::{
    Domains, InMemoryLink, LaneRequest, Participant, ReassignState, parse_domains,
    parse_reassign_pause,
};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::ids::{ContractId, PartyId};
use hw_types::records::{Command, Envelope, Inbound};
use hw_types::reject::Outcome;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const START: u64 = 6_000_000_000;
const NAMES: [&str; 2] = ["coop", "main"];

fn config() -> Config {
    let mut c = Config::default();
    c.algs.root = "ml-dsa-65".into();
    c
}

fn governance(domain: usize) -> Vec<KeyPair> {
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    (0..3u8)
        .map(|i| {
            let seed = vec![70 + 10 * domain as u8 + i; scheme.seed_len()];
            scheme.keygen(&seed).unwrap()
        })
        .collect()
}

struct Rig {
    clock: Arc<TestClock>,
    seqs: Vec<Arc<Mutex<Sequencer>>>,
    dir: tempfile::TempDir,
    domains: Option<Domains>,
    opens: u8,
    owner: PartyId,
}

impl Rig {
    /// Two linked domains and one party on both.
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
            dir: tempfile::tempdir().unwrap(),
            domains: None,
            opens: 0,
            owner: PartyId([0; 32]),
        };
        rig.open();
        let owner = rig.node(0).create_party("M").unwrap();
        let bytes = rig.node(0).registration_bytes(&owner).unwrap();
        rig.node(1).relay_registration(&bytes).unwrap();
        rig.order();
        for d in 0..2 {
            let request = LaneRequest {
                count: 1,
                ..LaneRequest::default()
            };
            rig.node(d).create_lanes(owner, request).unwrap();
            let peer = rig.node(1 - d).domain_genesis().v1().cloned().unwrap();
            let own = rig.node(d).state().domain;
            let mut link = new_domain_link(own, peer, Inbound::Any, true, [d as u8; 16]);
            for (i, keys) in (0..2).zip(governance(d)) {
                approve_domain_link(&mut link, i, &keys);
            }
            rig.node(d)
                .submit_envelope(&Envelope::DomainLink(link))
                .unwrap();
        }
        rig.order();
        rig.owner = owner;
        rig
    }

    fn open(&mut self) {
        self.domains = None;
        self.opens += 1;
        let specs = parse_domains("coop=0,main=1", "0").unwrap();
        let seqs = self.seqs.clone();
        let mut byte = self.opens.wrapping_mul(53);
        self.domains = Some(
            Domains::open(
                &specs,
                &config(),
                Some(self.dir.path().to_path_buf()),
                self.clock.clone(),
                move |spec| {
                    let domain: usize = spec.url.parse().unwrap();
                    Box::new(InMemoryLink::new(seqs[domain].clone()))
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
            .unwrap(),
        );
    }

    fn domains(&mut self) -> &mut Domains {
        self.domains.as_mut().unwrap()
    }

    fn node(&mut self, d: usize) -> &mut Participant {
        let id = self.domains().resolve(Some(NAMES[d])).unwrap();
        self.domains().node_mut(&id).unwrap()
    }

    fn order(&mut self) {
        self.clock.advance(1000);
        for d in 0..2 {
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

    fn iou(&mut self) -> ContractId {
        let owner = self.owner;
        let command = Command::Create {
            template: "Iou".into(),
            args: IouArgs {
                issuer: owner,
                owner,
                amount: 100,
            }
            .to_bytes(),
        };
        let before: Vec<ContractId> = self
            .node(0)
            .contracts(None, None)
            .iter()
            .map(|c| c.id)
            .collect();
        self.node(0)
            .submit_command(owner, command, Vec::new(), None, None)
            .unwrap();
        self.order();
        self.node(0)
            .contracts(None, None)
            .iter()
            .map(|c| c.id)
            .find(|id| !before.contains(id))
            .unwrap()
    }

    fn start(&mut self, contract: ContractId) -> u64 {
        let from = self.node(0).state().domain;
        let to = self.node(1).state().domain;
        let owner = self.owner;
        self.domains()
            .start_reassignment(contract, from, to, owner)
            .unwrap()
            .local_id
    }

    /// Install the pause and count how often it stops.
    fn pause(&mut self) -> Arc<AtomicUsize> {
        let stops = Arc::new(AtomicUsize::new(0));
        let count = stops.clone();
        self.domains().set_reassign_pause(Box::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }));
        stops
    }

    fn state(&mut self, local_id: u64) -> ReassignState {
        self.domains().journal().entry(local_id).unwrap().state
    }

    /// The outcomes of every assign `main` has ordered.
    fn assigns(&self) -> Vec<Outcome> {
        self.seqs[1]
            .lock()
            .unwrap()
            .batches_from(1)
            .iter()
            .flat_map(|b| b.entries.clone())
            .filter(|e| {
                matches!(&e.envelope, Envelope::Submission(s)
                    if matches!(s.command, Command::Assign { .. }))
            })
            .map(|e| e.outcome().unwrap())
            .collect()
    }
}

#[test]
fn pause_stops_before_the_assign_only_for_entries_started_in_this_process() {
    assert_eq!(parse_reassign_pause(None), Ok(false));
    assert_eq!(parse_reassign_pause(Some("0")), Ok(false));
    assert_eq!(parse_reassign_pause(Some("1")), Ok(true));
    assert!(parse_reassign_pause(Some("yes")).is_err());

    let mut r = Rig::new();
    let iou = r.iou();
    let stops = r.pause();
    let id = r.start(iou);
    r.settle();
    assert_eq!(stops.load(Ordering::SeqCst), 1);
    assert_eq!(r.state(id), ReassignState::Unassigned);
    assert!(r.assigns().is_empty(), "the assign was not sent");
    // A process that did not start it never pauses, switch or no switch.
    r.open();
    let stops = r.pause();
    r.domains().resume_reassignments().unwrap();
    r.settle();
    assert_eq!(stops.load(Ordering::SeqCst), 0);
    assert_eq!(r.state(id), ReassignState::Assigned);
}

#[test]
fn restart_resumes_and_the_assign_is_accepted_exactly_once() {
    let mut r = Rig::new();
    let iou = r.iou();
    r.pause();
    let id = r.start(iou);
    r.settle();
    r.open();
    r.domains().resume_reassignments().unwrap();
    r.settle();
    // A second restart finds nothing left to do.
    r.open();
    r.domains().resume_reassignments().unwrap();
    r.settle();
    assert_eq!(r.state(id), ReassignState::Assigned);
    assert_eq!(r.assigns(), [Outcome::Accepted]);
    assert_eq!(
        r.domains().journal().states(id),
        [
            ReassignState::Started,
            ReassignState::Unassigned,
            ReassignState::Assigned
        ]
    );
    assert!(r.node(1).contracts(None, None).iter().any(|c| c.id == iou));
    assert!(!r.node(0).contracts(None, None).iter().any(|c| c.id == iou));
}
