// SPDX-License-Identifier: Apache-2.0

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::{Attestor, SealKeyPair};
use hw_ledger::build::new_registration;
use hw_ledger::state::genesis_state;
use hw_ledger::{Applier, Canonical, State, state_digest, verify_and_replay};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId};
use hw_types::records::{Envelope, Revocation};
use hw_types::reject::{Outcome, Reject};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const START: u64 = 1_000_000;

struct Rig {
    seq: Sequencer,
    clock: Arc<TestClock>,
    seal_keys: SealKeyPair,
    attestor: MlDsa65Attestor,
    config: Config,
}

fn rig_with(config: Config) -> Rig {
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(
        &config,
        &attestor.public_key(),
        &seal_keys,
        vec![vec![1]],
        START,
    );
    let clock = Arc::new(TestClock::new(START));
    let seq = Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys.clone(),
        clock.clone(),
    );
    Rig {
        seq,
        clock,
        seal_keys,
        attestor,
        config,
    }
}

fn rig() -> Rig {
    rig_with(Config::default())
}

/// A valid registration of a distinct party.
fn reg(n: u8) -> Envelope {
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let keys = scheme.keygen(&vec![n; scheme.seed_len()]).unwrap();
    Envelope::PartyRegistration(new_registration(scheme, &keys, "p"))
}

/// An envelope that decodes but the ledger rejects.
fn bad_revocation() -> Envelope {
    Envelope::Revocation(Revocation {
        party: PartyId([0; 32]),
        delegation_id: DelegationId([0; 32]),
        root_sig: vec![],
    })
}

fn push(r: &mut Rig, e: &Envelope) -> [u8; 16] {
    r.seq.submit_bytes(&to_bytes(e), false).unwrap()
}

#[test]
fn record_times_strictly_increase_within_and_across_batches() {
    let mut r = rig();
    for n in 1..=3 {
        push(&mut r, &reg(n));
    }
    let b1 = r.seq.tick().unwrap();
    push(&mut r, &reg(4));
    let b2 = r.seq.tick().unwrap();
    let times: Vec<u64> = b1
        .entries
        .iter()
        .chain(b2.entries.iter())
        .map(|e| e.record_time)
        .collect();
    assert!(times.windows(2).all(|w| w[0] < w[1]), "{times:?}");
    assert_eq!(r.seq.height(), 2);
}

#[test]
fn record_time_follows_clock_when_clock_is_ahead() {
    let mut r = rig();
    push(&mut r, &reg(1));
    let b1 = r.seq.tick().unwrap();
    assert_eq!(b1.entries[0].record_time, START);
    r.clock.advance(5_000);
    push(&mut r, &reg(2));
    push(&mut r, &reg(3));
    let b2 = r.seq.tick().unwrap();
    assert_eq!(b2.entries[0].record_time, START + 5_000);
    assert_eq!(b2.entries[1].record_time, START + 5_001);
}

#[test]
fn stalled_clock_still_increments_by_one() {
    let mut r = rig();
    for n in 1..=3 {
        push(&mut r, &reg(n));
    }
    let b = r.seq.tick().unwrap();
    let t: Vec<u64> = b.entries.iter().map(|e| e.record_time).collect();
    assert_eq!(t, vec![START, START + 1, START + 2]);
    // The clock goes backwards: record time does not.
    r.clock.set(1);
    push(&mut r, &reg(4));
    let b = r.seq.tick().unwrap();
    assert_eq!(b.entries[0].record_time, START + 3);
}

#[test]
fn arrival_order_is_batch_order() {
    let mut r = rig();
    let sent = [reg(1), bad_revocation(), reg(2)];
    for e in &sent {
        push(&mut r, e);
    }
    let b = r.seq.tick().unwrap();
    let got: Vec<&Envelope> = b.entries.iter().map(|e| &e.envelope).collect();
    assert_eq!(got, sent.iter().collect::<Vec<_>>());
}

#[test]
fn empty_queue_produces_no_batch() {
    let mut r = rig();
    assert!(r.seq.tick().is_none());
    assert_eq!(r.seq.height(), 0);
    push(&mut r, &reg(1));
    assert!(r.seq.tick().is_some());
    assert!(r.seq.tick().is_none());
    assert_eq!(r.seq.height(), 1);
}

#[test]
fn batch_is_capped_at_max_entries_and_rest_carries_over() {
    let mut config = Config::default();
    config.batch.max_entries = 2;
    let mut r = rig_with(config);
    for n in 1..=5 {
        push(&mut r, &reg(n));
    }
    assert_eq!(r.seq.tick().unwrap().entries.len(), 2);
    assert_eq!(r.seq.queue_snapshot().len(), 3);
    assert_eq!(r.seq.tick().unwrap().entries.len(), 2);
    assert_eq!(r.seq.tick().unwrap().entries.len(), 1);
    assert!(r.seq.tick().is_none());
    assert_eq!(r.seq.batches_from(2).len(), 2);
    assert_eq!(r.seq.batches_from(1).len(), 3);
}

#[test]
fn undecodable_body_is_malformed() {
    let mut r = rig();
    assert_eq!(
        r.seq.submit_bytes(&[1, 2, 3], false),
        Err(Reject::Malformed)
    );
    assert_eq!(r.seq.submit_bytes(&[], false), Err(Reject::Malformed));
    let mut long = to_bytes(&reg(1));
    long.push(0);
    assert_eq!(r.seq.submit_bytes(&long, false), Err(Reject::Malformed));
    let too_big = vec![0u8; r.config.limits.max_record_bytes as usize + 1];
    assert_eq!(r.seq.submit_bytes(&too_big, false), Err(Reject::Malformed));
    assert!(r.seq.tick().is_none());
}

fn seal_to(keys: &SealKeyPair, plain: &[u8]) -> Vec<u8> {
    let s = seal()
        .seal(
            &keys.x25519_pk,
            &keys.mlkem_pk,
            plain,
            &[3; 32],
            &[4; 32],
            &[5; 12],
        )
        .unwrap();
    to_bytes(&s)
}

#[test]
fn sealed_body_is_opened_before_ordering() {
    let mut r = rig();
    let e = reg(1);
    let body = seal_to(&r.seal_keys, &to_bytes(&e));
    r.seq.submit_bytes(&body, true).unwrap();
    let b = r.seq.tick().unwrap();
    assert_eq!(b.entries[0].envelope, e);
    assert_eq!(b.entries[0].outcome, 0);
    // An unsealed body is not accepted as sealed.
    assert_eq!(
        r.seq.submit_bytes(&to_bytes(&reg(2)), true),
        Err(Reject::Malformed)
    );
}

#[test]
fn sealed_body_with_wrong_key_is_malformed() {
    let mut r = rig();
    let other = seal().keygen(&[9; 96]);
    let body = seal_to(&other, &to_bytes(&reg(1)));
    assert_eq!(r.seq.submit_bytes(&body, true), Err(Reject::Malformed));
    assert!(r.seq.tick().is_none());
}

#[test]
fn invalid_envelope_is_ordered_and_rejected_in_batch() {
    let mut r = rig();
    push(&mut r, &bad_revocation());
    let b = r.seq.tick().unwrap();
    assert_eq!(b.entries.len(), 1);
    assert_eq!(
        Outcome::from_u8(b.entries[0].outcome),
        Some(Outcome::Rejected(Reject::UnknownParty))
    );
}

#[test]
fn insert_front_goes_ahead_of_the_queue() {
    let mut r = rig();
    let first = reg(1);
    let second = reg(2);
    push(&mut r, &first);
    r.seq.insert_front(second.clone());
    assert_eq!(r.seq.queue_snapshot(), vec![second.clone(), first.clone()]);
    let b = r.seq.tick().unwrap();
    assert_eq!(b.entries[0].envelope, second);
    assert_eq!(b.entries[1].envelope, first);
}

#[test]
fn receipt_ids_count_up_big_endian() {
    let mut r = rig();
    let a = push(&mut r, &reg(1));
    let b = push(&mut r, &reg(2));
    assert_eq!(u128::from_be_bytes(a), 1);
    assert_eq!(u128::from_be_bytes(b), 2);
}

#[test]
fn replica_replays_sequencer_batches() {
    let mut r = rig();
    for n in 1..=3 {
        push(&mut r, &reg(n));
    }
    push(&mut r, &bad_revocation());
    r.seq.tick().unwrap();
    r.clock.advance(10);
    push(&mut r, &reg(4));
    r.seq.tick().unwrap();

    let mut replica = genesis_state(r.seq.domain_genesis().v1().unwrap(), &r.config);
    let pk = r.attestor.public_key();
    let mut prev = None;
    for b in r.seq.batches_from(1) {
        verify_and_replay(&mut replica, prev.as_ref(), &b, &pk).unwrap();
        prev = Some(b.header);
    }
    assert_eq!(&replica, r.seq.state());
}

/// A ledger that accepts everything and keeps no state; it counts its calls.
struct CountingAcceptAll(AtomicUsize);

impl Applier for CountingAcceptAll {
    fn apply(&self, _state: &mut State, _record_time: u64, _envelope: &Envelope) -> Outcome {
        self.0.fetch_add(1, Ordering::SeqCst);
        Outcome::Accepted
    }

    fn state_digest(&self, _state: &State) -> [u8; 32] {
        [9; 32]
    }
}

fn rig_with_applier(applier: Arc<dyn Applier>) -> (Sequencer, SealKeyPair) {
    let config = Config::default();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(
        &config,
        &attestor.public_key(),
        &seal_keys,
        vec![vec![1]],
        START,
    );
    let seq = Sequencer::with_applier(
        genesis,
        config,
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys.clone(),
        Arc::new(TestClock::new(START)),
        applier,
    );
    (seq, seal_keys)
}

#[test]
fn sequencer_uses_the_installed_applier() {
    let counting = Arc::new(CountingAcceptAll(AtomicUsize::new(0)));
    let (mut seq, seal_keys) = rig_with_applier(counting.clone());
    seq.submit_bytes(&to_bytes(&bad_revocation()), false)
        .unwrap();
    let batch = seq.tick().unwrap();
    // The canonical ledger rejects this revocation; the installed one accepted it.
    assert_eq!(batch.entries[0].outcome(), Some(Outcome::Accepted));
    assert_eq!(batch.header.state_digest, [9; 32]);
    assert_eq!(counting.0.load(Ordering::SeqCst), 1);

    // A restart rebuilds the sequencer with the same applier, or not at all.
    let config = Config::default();
    let genesis = seq.domain_genesis().v1().unwrap().clone();
    let again = Sequencer::restore_with_applier(
        genesis.clone(),
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys.clone(),
        Arc::new(TestClock::new(START)),
        seq.batches_from(1),
        counting.clone(),
    )
    .unwrap();
    assert_eq!(again.height(), 1);
    assert_eq!(counting.0.load(Ordering::SeqCst), 2);
    let canonical = Sequencer::restore(
        genesis,
        config,
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        Arc::new(TestClock::new(START)),
        seq.batches_from(1),
    );
    assert!(canonical.is_err());
}

#[test]
fn default_sequencer_is_canonical() {
    let mut r = rig();
    push(&mut r, &bad_revocation());
    let batch = r.seq.tick().unwrap();
    assert_eq!(
        batch.entries[0].outcome(),
        Some(Outcome::Rejected(Reject::UnknownParty))
    );
    assert_eq!(batch.header.state_digest, state_digest(r.seq.state()));
    // The same envelope through `Canonical` installed by hand behaves identically.
    let (mut other, _) = rig_with_applier(Arc::new(Canonical));
    other
        .submit_bytes(&to_bytes(&bad_revocation()), false)
        .unwrap();
    assert_eq!(
        other.tick().unwrap().entries[0].outcome,
        batch.entries[0].outcome
    );
}

#[test]
fn genesis_domain_label_comes_from_config() {
    assert_eq!(
        rig().seq.domain_genesis().v1().unwrap().domain_label,
        "headwater"
    );
    let mut config = Config::default();
    config.domain.label = "coop".into();
    assert_eq!(
        rig_with(config)
            .seq
            .domain_genesis()
            .v1()
            .unwrap()
            .domain_label,
        "coop"
    );
}

fn seal_keys_v1() -> SealKeyPair {
    seal().keygen(&[7; 96])
}

#[test]
fn default_profile_writes_a_version_1_genesis_identical_to_0_3() {
    use hw_sequencer::make_domain_genesis;
    use hw_types::genesis::DomainGenesis;
    let config = Config::default();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let keys = seal_keys_v1();
    let by_config = make_domain_genesis(
        &config,
        &attestor.public_key(),
        &keys.clone().into(),
        vec![vec![1]],
        START,
    )
    .unwrap();
    let as_0_3 = make_genesis(&config, &attestor.public_key(), &keys, vec![vec![1]], START);
    assert_eq!(by_config, DomainGenesis::V1(as_0_3.clone()));
    assert_eq!(by_config.canonical_bytes(), to_bytes(&as_0_3));
    assert_eq!(by_config.version(), 1);
}

#[test]
fn cnsa_profile_writes_a_version_2_genesis() {
    use hw_sequencer::{SealKeys, make_domain_genesis};
    use hw_types::alg::Profile;
    let config = Config::with_profile(Profile::Cnsa);
    let (ordering, seal_row) = hw_sequencer::key_rows(&config).unwrap();
    assert_eq!(ordering, AlgId::OrderingMlDsa87);
    assert_eq!(seal_row, AlgId::HybridSealP384);
    let attestor = hw_crypto::registry::attestor(ordering, &[5; 32]).unwrap();
    let s2 = hw_crypto::registry::seal2(seal_row).unwrap();
    let keys = SealKeys::V2(s2.keygen(&vec![7; s2.seed_len()]).unwrap());
    let g =
        make_domain_genesis(&config, &attestor.public_key(), &keys, vec![vec![1]], START).unwrap();
    let g = g.v2().expect("a version-2 genesis");
    assert_eq!(g.ordering_alg, AlgId::OrderingMlDsa87.to_u8());
    assert_eq!(g.governance_alg, AlgId::GovernanceMlDsa87.to_u8());
    assert_eq!(g.seal_alg, AlgId::HybridSealP384.to_u8());
    assert_eq!(g.root_algs, vec![AlgId::MlDsa87.to_u8()]);
    assert_eq!(g.chain_algs, vec![AlgId::P384.to_u8()]);
    assert_eq!(g.static_algs, vec![AlgId::StaticMlDsa87.to_u8()]);
    // A version-1 setting cannot hold those choices, and says which key is wrong.
    let mut v1 = config.clone();
    v1.genesis.version = 1;
    let err = hw_sequencer::genesis_version(&v1).unwrap_err();
    assert!(err.contains("genesis.version"), "{err}");
}

#[test]
fn v2_genesis_keys_match_their_algorithms() {
    use hw_sequencer::{SealKeys, make_domain_genesis};
    use hw_types::alg::Profile;
    let config = Config::with_profile(Profile::Cnsa);
    let (ordering, seal_row) = hw_sequencer::key_rows(&config).unwrap();
    let attestor = hw_crypto::registry::attestor(ordering, &[5; 32]).unwrap();
    let s2 = hw_crypto::registry::seal2(seal_row).unwrap();
    let keys = s2.keygen(&vec![7; s2.seed_len()]).unwrap();
    let g = make_domain_genesis(
        &config,
        &attestor.public_key(),
        &SealKeys::V2(keys),
        vec![],
        START,
    )
    .unwrap();
    let g = g.v2().unwrap();
    assert_eq!(g.ordering_pk.len(), ordering.pk_len().unwrap());
    assert_eq!(
        g.seal_classical_pk.len(),
        seal_row.classical_pk_len().unwrap()
    );
    assert_eq!(g.seal_kem_pk.len(), seal_row.kem_pk_len().unwrap());
    // Invalid lists are refused, naming the key.
    let mut bad = config.clone();
    bad.genesis.root_algs = String::new();
    let err = hw_sequencer::genesis_version(&bad).unwrap_err();
    assert!(err.contains("genesis.root_algs"), "{err}");
}
