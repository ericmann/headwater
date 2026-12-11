// SPDX-License-Identifier: Apache-2.0

//! The participant reads the domain's algorithms from its genesis (SPEC 4, D11, D12, D15):
//! it opens on either genesis version, seals in the form of that version and registers
//! with the root algorithm it is asked for, whatever the domain accepts.

use hw_contracts::iou::IouArgs;
use hw_crypto::registry::{attestor, seal, seal2};
use hw_participant::{
    DebugHooks, Entropy, InMemoryLink, LaneKind, LaneRequest, LaneSelector, Participant,
    SequencerLink,
};
use hw_sequencer::{SealKeys, Sequencer, TestClock, make_domain_genesis};
use hw_types::alg::{AlgId, Profile};
use hw_types::batch::Batch;
use hw_types::config::Config;
use hw_types::ids::{PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

const START: u64 = 2_000_000;

fn entropy(start: u8) -> Entropy {
    let mut n = start;
    Box::new(move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            n = n.wrapping_mul(31).wrapping_add(7);
            *b = n;
        }
    })
}

/// A sequencer for a domain whose genesis `config` describes.
fn sequencer(config: &Config) -> Arc<Mutex<Sequencer>> {
    sequencer_on(config, Arc::new(TestClock::new(START)))
}

/// `sequencer`, on a clock the test holds.
fn sequencer_on(config: &Config, clock: Arc<TestClock>) -> Arc<Mutex<Sequencer>> {
    let (ordering, seal_row) = hw_sequencer::key_rows(config).unwrap();
    let att = attestor(ordering, &[5; 32]).unwrap();
    let keys: SealKeys = if hw_sequencer::genesis_version(config).unwrap() == 1 {
        SealKeys::V1(seal().keygen(&[7; 96]))
    } else {
        let s = seal2(seal_row).unwrap();
        SealKeys::V2(s.keygen(&vec![7; s.seed_len()]).unwrap())
    };
    let genesis = make_domain_genesis(config, &att.public_key(), &keys, vec![], START).unwrap();
    Arc::new(Mutex::new(
        Sequencer::with_domain(
            genesis,
            config.clone(),
            att,
            keys,
            clock,
            Arc::new(hw_ledger::Canonical),
        )
        .unwrap(),
    ))
}

fn node(seq: &Arc<Mutex<Sequencer>>, config: &Config) -> Participant {
    Participant::new(
        Box::new(InMemoryLink::new(seq.clone())),
        config.clone(),
        None,
        Arc::new(TestClock::new(START)),
        entropy(3),
    )
    .unwrap()
}

/// Draws that never repeat: `entropy` cycles within a few calls, which gives two
/// submissions one id.
fn counted_entropy() -> Entropy {
    let mut draws = 0u64;
    Box::new(move |buf: &mut [u8]| {
        draws += 1;
        for (b, n) in buf.iter_mut().zip(draws.to_le_bytes().into_iter().cycle()) {
            *b = n;
        }
    })
}

fn settle(seq: &Arc<Mutex<Sequencer>>, node: &mut Participant) {
    seq.lock().unwrap().tick();
    node.sync(0).unwrap();
}

fn cnsa() -> Config {
    Config::with_profile(Profile::Cnsa)
}

/// The outcome of every `PartyRegistration` the sequencer ordered.
fn registration_outcomes(seq: &Arc<Mutex<Sequencer>>) -> Vec<Outcome> {
    seq.lock()
        .unwrap()
        .batches_from(1)
        .iter()
        .flat_map(|b: &Batch| b.entries.iter())
        .filter(|e| matches!(e.envelope, Envelope::PartyRegistration(_)))
        .map(|e| e.outcome().unwrap())
        .collect()
}

#[test]
fn participant_opens_a_v2_domain_and_reads_its_params() {
    let config = cnsa();
    let seq = sequencer(&config);
    let n = node(&seq, &config);
    assert_eq!(n.domain_genesis().version(), 2);
    let p = &n.state().params;
    assert_eq!(p.version, 2);
    assert_eq!(p.ordering_alg, AlgId::OrderingMlDsa87);
    assert_eq!(p.chain_algs, vec![AlgId::P384]);
    assert_eq!(p.root_algs, vec![AlgId::MlDsa87]);
    assert_eq!(n.state().domain, seq.lock().unwrap().state().domain);
}

/// A link that knows only the 0.3 call: the participant falls back to a version-1 genesis.
struct OldLink(InMemoryLink);

impl SequencerLink for OldLink {
    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        self.0.genesis()
    }
    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        self.0.submit(body, sealed)
    }
    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<Batch>, String> {
        self.0.batches(from, wait_ms)
    }
}

#[test]
fn participant_falls_back_to_genesis_v1() {
    let config = Config::default();
    let seq = sequencer(&config);
    let mut link = OldLink(InMemoryLink::new(seq.clone()));
    assert_eq!(link.genesis_versioned().unwrap().0, 1);
    let n = Participant::new(
        Box::new(link),
        config,
        None,
        Arc::new(TestClock::new(START)),
        entropy(3),
    )
    .unwrap();
    assert_eq!(n.domain_genesis().version(), 1);
    assert_eq!(n.state().params.version, 1);
}

#[test]
fn sealed_submissions_use_the_domain_seal_alg() {
    // Sealing is on by default: the registration travels sealed, in the form of the
    // genesis version, and the sequencer opens it.
    for (config, form_alg) in [
        (cnsa(), AlgId::HybridSealP384),
        (
            {
                let mut c = Config::default();
                c.genesis.version = 2;
                c.algs.root = "ml-dsa-65".into();
                c
            },
            AlgId::HybridSeal,
        ),
        (
            {
                let mut c = Config::default();
                c.algs.root = "ml-dsa-65".into();
                c
            },
            AlgId::HybridSeal,
        ),
    ] {
        assert!(config.submit.sealed);
        let seq = sequencer(&config);
        assert_eq!(seq.lock().unwrap().state().params.seal_alg, form_alg);
        let mut n = node(&seq, &config);
        let party = n.create_party("p").unwrap();
        settle(&seq, &mut n);
        assert!(n.state().parties.contains_key(&party));
        assert_eq!(registration_outcomes(&seq), vec![Outcome::Accepted]);
    }
}

#[test]
fn a_root_algorithm_the_domain_does_not_accept_is_sent_and_rejected() {
    // D15: nothing is changed silently. The cnsa domain accepts `ml-dsa-87` roots only.
    let mut config = cnsa();
    config.algs.root = "ml-dsa-65".into();
    let seq = sequencer(&config);
    let mut n = node(&seq, &config);
    let party = n.create_party("p").unwrap();
    settle(&seq, &mut n);
    assert!(!n.state().parties.contains_key(&party));
    assert_eq!(
        registration_outcomes(&seq),
        vec![Outcome::Rejected(Reject::Algorithm)]
    );
}

#[test]
fn a_party_registers_with_the_requested_root_algorithm() {
    // `algs.root` says `ml-dsa-65`; the request says `ml-dsa-87`, which the domain accepts.
    let mut config = cnsa();
    config.algs.root = "ml-dsa-65".into();
    let seq = sequencer(&config);
    let mut n = node(&seq, &config);
    let party = n.create_party_with("p", Some(AlgId::MlDsa87)).unwrap();
    settle(&seq, &mut n);
    assert_eq!(n.state().parties[&party].root_alg, AlgId::MlDsa87.to_u8());
    assert!(n.create_party_with("q", Some(AlgId::P256)).is_err());
}

#[test]
fn static_lane_named_ml_dsa_65_is_row_11() {
    let mut config = cnsa();
    config.genesis.static_algs = "ml-dsa-65".into();
    config.algs.static_lane = "ml-dsa-65".into();
    let seq = sequencer(&config);
    assert_eq!(
        seq.lock().unwrap().state().params.static_algs,
        vec![AlgId::StaticMlDsa65]
    );
    let mut n = node(&seq, &config);
    let party = n.create_party("p").unwrap();
    settle(&seq, &mut n);
    let ids = n
        .create_lanes(
            party,
            LaneRequest {
                count: 1,
                kind: Some(LaneKind::Static),
                ..LaneRequest::default()
            },
        )
        .unwrap();
    settle(&seq, &mut n);
    let lane = &n.state().lanes[&ids[0]];
    let DelegationKind::Static { alg, .. } = &lane.delegation.kind else {
        panic!("a static lane");
    };
    assert_eq!(*alg, AlgId::StaticMlDsa65.to_u8());
    assert_eq!(n.delegation_outcome(&ids[0]), Some(Outcome::Accepted));
}

/// Found while writing the simulation's algorithm sunset: after a sunset that leaves one
/// classical algorithm in service the participant kept choosing a lane of the retired
/// one, and signed a command refused for it onto the same lane again.
#[test]
fn sim_a_lane_of_a_sunset_algorithm_is_not_picked() {
    let mut config = Config::with_profile(Profile::Default);
    config.genesis.version = 2;
    config.genesis.chain_algs = "p256,p384".into();
    config.algs.root = "ml-dsa-65".into();
    let seq = sequencer(&config);
    let mut n = node(&seq, &config);
    let party = n.create_party("A").unwrap();
    settle(&seq, &mut n);
    let lane = |n: &mut Participant, alg: AlgId| {
        let request = LaneRequest {
            count: 1,
            kind: Some(LaneKind::Chain),
            alg: Some(alg),
            ..LaneRequest::default()
        };
        n.create_lanes(party, request).unwrap()[0]
    };
    let retired = lane(&mut n, AlgId::P256);
    let kept = lane(&mut n, AlgId::P384);
    settle(&seq, &mut n);
    // The node holds a retirement in force; the sequencer needs none for the choice.
    n.state_mut_for_test().retirement.insert(AlgId::P256, 0);
    for i in 0..4u8 {
        let id = SubmissionId([i + 1; 16]);
        let auth = n.authorize(party, id, u64::MAX, &iou(party)).unwrap();
        assert_eq!(auth.delegation_id, kept, "command {i}");
        assert_ne!(auth.delegation_id, retired);
    }
}

/// Found by the same sunset, in the participant's two re-anchor filters: a lane of the
/// retired algorithm is not stopped for being used up, and one the holder rule stopped is
/// not re-anchored.
#[test]
fn sim_a_lane_of_a_sunset_algorithm_is_not_reanchored() {
    let mut config = Config::with_profile(Profile::Default);
    config.genesis.version = 2;
    config.genesis.chain_algs = "p256,p384".into();
    config.algs.root = "ml-dsa-65".into();
    config.lane.max_uses = 1;
    let clock = Arc::new(TestClock::new(START));
    let seq = sequencer_on(&config, clock.clone());
    let mut n = Participant::new(
        Box::new(InMemoryLink::new(seq.clone())),
        config.clone(),
        None,
        Arc::new(TestClock::new(START)),
        counted_entropy(),
    )
    .unwrap();
    let party = n.create_party("A").unwrap();
    settle(&seq, &mut n);
    let lane = |n: &mut Participant, alg: AlgId| {
        let request = LaneRequest {
            count: 1,
            kind: Some(LaneKind::Chain),
            alg: Some(alg),
            ..LaneRequest::default()
        };
        n.create_lanes(party, request).unwrap()[0]
    };
    let used_up = lane(&mut n, AlgId::P256);
    let held = lane(&mut n, AlgId::P256);
    let kept = lane(&mut n, AlgId::P384);
    settle(&seq, &mut n);

    // `used_up` and `kept` reach `max_uses`; the submission on `held` is never sent.
    n.set_debug_hooks(DebugHooks {
        drop: Some((LaneSelector::Lane(held), 1)),
    });
    for id in [used_up, held, kept] {
        n.submit_command(party, iou(party), vec![], None, Some(id))
            .unwrap();
    }
    seq.lock().unwrap().tick();
    // A later batch, past the held submission's deadline and the retirement below.
    clock.advance(config.submit.max_sequencing_ms * 1_000 + 1_000_000);
    n.create_party("B").unwrap();
    seq.lock().unwrap().tick();
    n.state_mut_for_test()
        .retirement
        .insert(AlgId::P256, START + 1_000_000);
    n.sync(0).unwrap();

    let reanchored = |n: &Participant| -> BTreeSet<_> {
        n.reanchor_events().iter().map(|e| e.old_lane).collect()
    };
    assert_eq!(n.state().lanes[&used_up].state.uses, 1);
    assert_eq!(n.state().lanes[&kept].state.uses, 1);
    assert_eq!(reanchored(&n), BTreeSet::from([kept]));

    // Put P256 back and give `used_up` room. Only the holder rule left a mark, on `held`:
    // being used up under a retired algorithm did not stop `used_up`. No batch is new, so
    // the edited state is never compared with a header.
    let state = n.state_mut_for_test();
    state.retirement.remove(&AlgId::P256);
    state.lanes.get_mut(&used_up).unwrap().delegation.max_uses = 2;
    n.sync(0).unwrap();
    assert_eq!(reanchored(&n), BTreeSet::from([kept, held]));
}

fn iou(party: PartyId) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: party,
            owner: party,
            amount: 1,
        }
        .to_bytes(),
    }
}
