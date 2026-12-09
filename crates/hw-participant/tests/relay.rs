// SPDX-License-Identifier: Apache-2.0

//! A registration relayed to a second domain (PROTO 14.1), over two in-memory
//! sequencers.

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{
    InMemoryLink, Keystore, LaneRequest, NodeError, NodeParts, Participant, SequencerLink,
};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::ids::PartyId;
use hw_types::records::{Envelope, Revocation};
use hw_types::reject::Outcome;
use std::sync::{Arc, Mutex};

const START: u64 = 4_000_000_000;

struct Domain {
    seq: Arc<Mutex<Sequencer>>,
    node: Participant,
}

/// A link that keeps what was submitted through it.
struct Recording {
    inner: InMemoryLink,
    sent: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl SequencerLink for Recording {
    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        self.inner.genesis()
    }

    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        self.sent.lock().unwrap().push(body.to_vec());
        self.inner.submit(body, sealed)
    }

    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<hw_types::batch::Batch>, String> {
        self.inner.batches(from, wait_ms)
    }
}

fn domain(seed: u8, keystore: &Keystore, sent: &Arc<Mutex<Vec<Vec<u8>>>>) -> Domain {
    let mut config = Config::default();
    config.algs.root = "ml-dsa-65".into();
    // Unsealed, so that what goes to the sequencer can be compared.
    config.submit.sealed = false;
    config.domain.label = format!("d{seed}");
    let attestor = MlDsa65Attestor::from_seed(&[seed; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], START);
    let clock = Arc::new(TestClock::new(START));
    let seq = Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[seed; 32])),
        seal_keys,
        clock.clone(),
    )));
    let mut byte = seed;
    let node = Participant::open(
        Box::new(Recording {
            inner: InMemoryLink::new(seq.clone()),
            sent: sent.clone(),
        }),
        config,
        NodeParts {
            keystore: keystore.clone(),
            domain_dir: None,
            data_dir: None,
        },
        clock,
        Box::new(move |buf: &mut [u8]| {
            for b in buf.iter_mut() {
                byte = byte.wrapping_mul(31).wrapping_add(17);
                *b = byte;
            }
        }),
    )
    .unwrap();
    Domain { seq, node }
}

impl Domain {
    fn settle(&mut self) {
        self.seq.lock().unwrap().tick();
        self.node.sync(0).unwrap();
    }
}

struct Rig {
    home: Domain,
    away: Domain,
    home_sent: Arc<Mutex<Vec<Vec<u8>>>>,
    away_sent: Arc<Mutex<Vec<Vec<u8>>>>,
    party: PartyId,
}

/// A party created and registered on the first domain.
fn rig(shared: bool) -> Rig {
    let keystore = Keystore::open(None).unwrap();
    let other = if shared {
        keystore.clone()
    } else {
        Keystore::open(None).unwrap()
    };
    let home_sent = Arc::new(Mutex::new(Vec::new()));
    let away_sent = Arc::new(Mutex::new(Vec::new()));
    let mut home = domain(1, &keystore, &home_sent);
    let away = domain(2, &other, &away_sent);
    let party = home.node.create_party("p").unwrap();
    home.settle();
    Rig {
        home,
        away,
        home_sent,
        away_sent,
        party,
    }
}

fn relay(r: &mut Rig) -> PartyId {
    let bytes = r.home.node.registration_bytes(&r.party).unwrap();
    let id = r.away.node.relay_registration(&bytes).unwrap();
    r.away.settle();
    id
}

#[test]
fn relayed_registration_is_byte_for_byte_the_stored_one() {
    let mut r = rig(false);
    relay(&mut r);
    let stored = r.home.node.registration_bytes(&r.party).unwrap();
    assert_eq!(r.home_sent.lock().unwrap()[0], stored);
    assert_eq!(r.away_sent.lock().unwrap()[0], stored);
    assert!(matches!(
        from_bytes::<Envelope>(&stored, u32::MAX),
        Ok(Envelope::PartyRegistration(_))
    ));
}

#[test]
fn relayed_registration_gives_the_same_party_id_on_both_domains() {
    let mut r = rig(false);
    assert_eq!(relay(&mut r), r.party);
    for d in [&r.home, &r.away] {
        assert!(d.node.state().parties.contains_key(&r.party));
        assert_eq!(
            d.node.party_status(&r.party).outcome,
            Some(Outcome::Accepted)
        );
    }
    assert_ne!(r.home.node.state().domain, r.away.node.state().domain);
}

#[test]
fn a_second_node_creates_lanes_for_a_relayed_party() {
    let mut r = rig(true);
    relay(&mut r);
    let lanes = r
        .away
        .node
        .create_lanes(
            r.party,
            LaneRequest {
                count: 2,
                ..LaneRequest::default()
            },
        )
        .unwrap();
    r.away.settle();
    for id in &lanes {
        assert_eq!(r.away.node.delegation_outcome(id), Some(Outcome::Accepted));
        // A lane is bound to its domain.
        assert!(!r.home.node.state().lanes.contains_key(id));
        assert_eq!(
            r.away.node.state().lanes[id].delegation.domain,
            r.away.node.state().domain
        );
    }
}

#[test]
fn root_signs_once_per_registration_and_once_per_delegation_across_domains() {
    let mut r = rig(true);
    assert_eq!(r.home.node.root_signature_count(&r.party), 1);
    relay(&mut r);
    assert_eq!(
        r.away.node.root_signature_count(&r.party),
        1,
        "relaying signs nothing"
    );
    let one = LaneRequest {
        count: 1,
        ..LaneRequest::default()
    };
    r.home.node.create_lanes(r.party, one.clone()).unwrap();
    r.away.node.create_lanes(r.party, one).unwrap();
    assert_eq!(r.home.node.root_signature_count(&r.party), 3);
    assert_eq!(r.away.node.root_signature_count(&r.party), 3);
}

#[test]
fn relay_refuses_bytes_that_are_not_a_registration() {
    let mut r = rig(false);
    let revocation = to_bytes(&Envelope::Revocation(Revocation {
        party: r.party,
        delegation_id: hw_types::ids::DelegationId([1; 32]),
        root_sig: Vec::new(),
    }));
    for bytes in [revocation, vec![0, 1, 2], Vec::new()] {
        assert!(matches!(
            r.away.node.relay_registration(&bytes),
            Err(NodeError::Local(_))
        ));
    }
    assert!(r.away_sent.lock().unwrap().is_empty(), "nothing was sent");
}
