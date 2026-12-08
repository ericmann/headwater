// SPDX-License-Identifier: Apache-2.0

//! A participant that follows several domains (SPEC 3.22), over in-memory sequencers.

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{DomainSpec, Domains, InMemoryLink, LaneRequest, Participant, parse_domains};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::config::Config;
use hw_types::ids::DomainId;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const START: u64 = 4_000_000_000;

fn config() -> Config {
    let mut c = Config::default();
    c.algs.root = "ml-dsa-65".into();
    c
}

fn sequencer(seed: u8, clock: &Arc<TestClock>) -> Arc<Mutex<Sequencer>> {
    let mut config = config();
    config.domain.label = format!("genesis-{seed}");
    let attestor = MlDsa65Attestor::from_seed(&[seed; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], START);
    Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config,
        Box::new(MlDsa65Attestor::from_seed(&[seed; 32])),
        seal_keys,
        clock.clone(),
    )))
}

/// Sequencers `a` and `b`, reachable as the URLs of the same names.
struct Net {
    clock: Arc<TestClock>,
    seqs: Vec<(&'static str, Arc<Mutex<Sequencer>>)>,
}

impl Net {
    fn new() -> Net {
        let clock = Arc::new(TestClock::new(START));
        let seqs = vec![("a", sequencer(1, &clock)), ("b", sequencer(2, &clock))];
        Net { clock, seqs }
    }

    fn open(&self, spec: &str, data: Option<PathBuf>) -> Domains {
        let specs = parse_domains(spec, "a").unwrap();
        let mut byte = 3u8;
        Domains::open(
            &specs,
            &config(),
            data,
            self.clock.clone(),
            |spec: &DomainSpec| {
                let seq = &self.seqs.iter().find(|(n, _)| *n == spec.url).unwrap().1;
                Box::new(InMemoryLink::new(seq.clone()))
            },
            move || {
                byte = byte.wrapping_add(41);
                let mut byte = byte;
                Box::new(move |buf: &mut [u8]| {
                    for b in buf.iter_mut() {
                        byte = byte.wrapping_mul(31).wrapping_add(17);
                        *b = byte;
                    }
                })
            },
        )
        .unwrap()
    }

    fn settle(&self, domains: &mut Domains) {
        for (_, seq) in &self.seqs {
            seq.lock().unwrap().tick();
        }
        for id in domains.ids() {
            domains.node_mut(&id).unwrap().sync(0).unwrap();
        }
    }
}

fn node<'a>(domains: &'a mut Domains, name: Option<&str>) -> &'a mut Participant {
    let id = domains.resolve(name).unwrap();
    domains.node_mut(&id).unwrap()
}

#[test]
fn empty_participant_domains_follows_one_domain_as_before() {
    let specs = parse_domains("", "http://sequencer:7000").unwrap();
    assert_eq!(
        specs,
        [DomainSpec {
            label: String::new(),
            url: "http://sequencer:7000".into()
        }]
    );
    assert_eq!(config().participant.domains, "");
    let net = Net::new();
    let mut domains = net.open("", None);
    assert_eq!(domains.ids().len(), 1);
    let summaries = domains.summaries();
    assert_eq!(summaries[0].label, "genesis-1", "labelled by its genesis");
    // No domain need be named.
    let party = node(&mut domains, None).create_party("A").unwrap();
    net.settle(&mut domains);
    assert!(node(&mut domains, None).party_status(&party).registered);
}

#[test]
fn two_domains_get_two_nodes_sharing_one_keystore() {
    let net = Net::new();
    let mut domains = net.open("east=a, west=b", None);
    assert_eq!(domains.ids().len(), 2);
    let summaries = domains.summaries();
    assert_eq!(summaries[0].label, "east");
    assert_eq!(summaries[1].label, "west");
    assert_ne!(summaries[0].domain_id, summaries[1].domain_id);
    let party = node(&mut domains, Some("east")).create_party("A").unwrap();
    net.settle(&mut domains);
    assert!(
        node(&mut domains, Some("east"))
            .party_status(&party)
            .registered
    );
    assert!(
        !node(&mut domains, Some("west"))
            .party_status(&party)
            .registered
    );
    // The other node holds the same root key and registration.
    assert!(domains.keystore().root(&party).is_some());
    let bytes = node(&mut domains, Some("west"))
        .registration_bytes(&party)
        .unwrap();
    node(&mut domains, Some("west"))
        .relay_registration(&bytes)
        .unwrap();
    net.settle(&mut domains);
    assert!(
        node(&mut domains, Some("west"))
            .party_status(&party)
            .registered
    );
}

#[test]
fn data_directory_has_one_subdirectory_per_domain() {
    let dir = tempfile::tempdir().unwrap();
    let net = Net::new();
    let mut domains = net.open("east=a,west=b", Some(dir.path().to_path_buf()));
    node(&mut domains, Some("east")).create_party("A").unwrap();
    node(&mut domains, Some("west")).create_party("B").unwrap();
    net.settle(&mut domains);
    assert!(dir.path().join("keystore").is_dir());
    for id in domains.ids() {
        assert!(dir.path().join(id.to_hex()).join("batches.log").is_file());
    }
    assert!(!dir.path().join("batches.log").exists());
    // Reopened, each domain replays its own log.
    let before = domains.summaries();
    drop(domains);
    let again = net.open("east=a,west=b", Some(dir.path().to_path_buf()));
    assert_eq!(again.summaries(), before);
}

#[test]
fn a_0_2_data_directory_is_read_without_migration() {
    let dir = tempfile::tempdir().unwrap();
    let net = Net::new();
    // What a 0.2 participant wrote: `keystore/` and `batches.log` at the top.
    let mut old = Participant::new(
        Box::new(InMemoryLink::new(net.seqs[0].1.clone())),
        config(),
        Some(dir.path().to_path_buf()),
        net.clock.clone(),
        Box::new(|buf: &mut [u8]| buf.fill(9)),
    )
    .unwrap();
    let party = old.create_party("A").unwrap();
    net.seqs[0].1.lock().unwrap().tick();
    old.sync(0).unwrap();
    let height = old.height();
    drop(old);

    let mut domains = net.open("", Some(dir.path().to_path_buf()));
    let only = node(&mut domains, None);
    assert_eq!(only.height(), height);
    assert!(only.party_status(&party).registered);
    assert!(domains.keystore().root(&party).is_some());
    let id = domains.ids()[0];
    assert!(!dir.path().join(id.to_hex()).exists(), "nothing was moved");
}

#[test]
fn resolve_accepts_a_label_or_a_hex_id_and_refuses_ambiguity() {
    let net = Net::new();
    let domains = net.open("east=a,west=b", None);
    let east = domains.resolve(Some("east")).unwrap();
    assert_eq!(domains.resolve(Some(&east.to_hex())), Ok(east));
    assert_eq!(domains.label_of(&east), Some("east"));
    for name in [None, Some("north"), Some(&DomainId([7; 32]).to_hex()[..])] {
        let error = domains.resolve(name).unwrap_err();
        assert!(error.contains("east, west"), "{error}");
    }
    let one = net.open("east=a", None);
    assert_eq!(one.resolve(None), one.resolve(Some("east")));
}

#[test]
fn duplicate_labels_are_refused() {
    for (spec, word) in [
        ("east=a,east=b", "twice"),
        ("=a", "empty"),
        ("east=", "empty"),
        ("east", "label=url"),
    ] {
        let error = parse_domains(spec, "a").unwrap_err();
        assert!(error.contains(word), "{spec}: {error}");
    }
    // Two labels for one domain are refused when the nodes are built.
    let net = Net::new();
    let specs = parse_domains("east=a,also=a", "a").unwrap();
    let built = Domains::open(
        &specs,
        &config(),
        None,
        net.clock.clone(),
        |_| Box::new(InMemoryLink::new(net.seqs[0].1.clone())),
        || Box::new(|buf: &mut [u8]| buf.fill(1)),
    );
    assert!(built.is_err());
}

#[test]
fn lanes_are_separate_per_domain() {
    let net = Net::new();
    let mut domains = net.open("east=a,west=b", None);
    let party = node(&mut domains, Some("east")).create_party("A").unwrap();
    let bytes = node(&mut domains, Some("east"))
        .registration_bytes(&party)
        .unwrap();
    node(&mut domains, Some("west"))
        .relay_registration(&bytes)
        .unwrap();
    net.settle(&mut domains);
    let lanes = node(&mut domains, Some("east"))
        .create_lanes(party, LaneRequest::default())
        .unwrap();
    net.settle(&mut domains);
    let here = node(&mut domains, Some("east")).lanes(&party).lanes;
    assert_eq!(here.iter().map(|l| l.id).collect::<Vec<_>>(), lanes);
    assert!(
        node(&mut domains, Some("west"))
            .lanes(&party)
            .lanes
            .is_empty()
    );
}
