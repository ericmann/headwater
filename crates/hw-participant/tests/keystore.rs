// SPDX-License-Identifier: Apache-2.0

//! One keystore handle shared by several single-domain nodes of a process.

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{InMemoryLink, Keystore, LaneRequest, NodeParts, Participant};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId};
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

const START: u64 = 4_000_000_000;

fn config() -> Config {
    let mut c = Config::default();
    c.algs.root = "ml-dsa-65".into();
    c
}

fn node(seed: u8, keystore: &Keystore) -> (Arc<Mutex<Sequencer>>, Participant) {
    let mut config = config();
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
        Box::new(InMemoryLink::new(seq.clone())),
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
    (seq, node)
}

#[test]
fn keystore_handle_is_shared_between_nodes() {
    let keystore = Keystore::open(None).unwrap();
    let (_, mut a) = node(1, &keystore);
    let (_, b) = node(2, &keystore);
    let party = a.create_party("p").unwrap();
    assert!(b.keystore().root(&party).is_some());
    assert_eq!(b.registration_bytes(&party), a.registration_bytes(&party));
    assert_eq!(keystore.parties(), vec![party]);
}

#[test]
fn registration_envelopes_are_stored_with_mode_0600() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("keystore");
    let keystore = Keystore::open(Some(path.clone())).unwrap();
    let (_, mut a) = node(1, &keystore);
    let party = a.create_party("p").unwrap();
    let file = path.join(format!("registration-{}.bin", party.to_hex()));
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(
        std::fs::read(&file).ok(),
        a.registration_bytes(&party),
        "the file is the envelope"
    );
    // A reopened keystore has it again.
    let again = Keystore::open(Some(path)).unwrap();
    assert_eq!(again.registration(&party), a.registration_bytes(&party));
    assert_eq!(again.registration(&PartyId([1; 32])), None);
    assert_eq!(again.lane(&DelegationId([1; 32])), None);
}

#[test]
fn root_signature_count_is_shared_across_nodes() {
    let keystore = Keystore::open(None).unwrap();
    let (seq_a, mut a) = node(1, &keystore);
    let (_, mut b) = node(2, &keystore);
    let party = a.create_party("p").unwrap();
    seq_a.lock().unwrap().tick();
    a.sync(0).unwrap();
    assert_eq!(b.root_signature_count(&party), 1);
    for n in [&mut a, &mut b] {
        n.create_lanes(
            party,
            LaneRequest {
                count: 1,
                ..LaneRequest::default()
            },
        )
        .unwrap();
    }
    assert_eq!(a.root_signature_count(&party), 3);
    assert_eq!(b.party_status(&party).root_signatures, 3);
}
