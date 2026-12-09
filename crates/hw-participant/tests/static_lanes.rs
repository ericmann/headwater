// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::build::{approve_quantum_day, new_quantum_day};
use hw_ledger::quantum_day::quantum_day_time;
use hw_participant::{
    EscrowSink, InMemoryLink, LaneKind, LaneRequest, Participant, SubmissionStatus,
};
use hw_sequencer::{Clock, Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, LaneStatus};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

const START: u64 = 4_000_000_000;
const SECOND: u64 = 1_000_000;

struct Env {
    seq: Arc<Mutex<Sequencer>>,
    clock: Arc<TestClock>,
    config: Config,
    gov: Vec<KeyPair>,
}

fn env_with(mut config: Config) -> Env {
    config.algs.root = "ml-dsa-65".into();
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let gov: Vec<KeyPair> = (0..3u8)
        .map(|i| scheme.keygen(&vec![90 + i; scheme.seed_len()]).unwrap())
        .collect();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(
        &config,
        &attestor.public_key(),
        &seal_keys,
        gov.iter().map(|k| k.pk.clone()).collect(),
        START,
    );
    let clock = Arc::new(TestClock::new(START));
    let seq = Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        clock.clone(),
    )));
    Env {
        seq,
        clock,
        config,
        gov,
    }
}

fn env() -> Env {
    env_with(Config::default())
}

fn entropy(start: u8) -> hw_participant::Entropy {
    // splitmix64: no short cycle, so generated ids never repeat in a test.
    let mut state = u64::from(start) << 32 | 0x9E37_79B9;
    Box::new(move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *b = ((z ^ (z >> 31)) >> 24) as u8;
        }
    })
}

fn node(e: &Env) -> Participant {
    Participant::new(
        Box::new(InMemoryLink::new(e.seq.clone())),
        e.config.clone(),
        None,
        e.clock.clone(),
        entropy(1),
    )
    .unwrap()
}

fn settle(e: &Env, a: &mut Participant) {
    e.seq.lock().unwrap().tick();
    a.sync(0).unwrap();
}

fn iou(issuer: PartyId, amount: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer,
            owner: PartyId([3; 32]),
            amount,
        }
        .to_bytes(),
    }
}

fn status_of(a: &Participant, sid: &SubmissionId) -> Option<Outcome> {
    match a.submission(sid) {
        SubmissionStatus::Done { outcome, .. } => Some(outcome),
        SubmissionStatus::Pending => None,
    }
}

fn static_request() -> LaneRequest {
    LaneRequest {
        count: 1,
        kind: Some(LaneKind::Static),
        ..LaneRequest::default()
    }
}

/// A registered party with one Chain lane.
fn party_with_chain(e: &Env, a: &mut Participant) -> (PartyId, DelegationId) {
    let p = a.create_party("p").unwrap();
    let ids = a
        .create_lanes(
            p,
            LaneRequest {
                count: 1,
                ..LaneRequest::default()
            },
        )
        .unwrap();
    settle(e, a);
    (p, ids[0])
}

/// Schedule a quantum day `notice + 1s` ahead; returns its effective record time.
fn schedule(e: &Env, a: &mut Participant) -> u64 {
    let notice = e.config.quantum_day.min_notice_ms * 1000;
    let effective = e.clock.now_micros() + notice + SECOND;
    let affected = vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()];
    let domain = a.state().domain;
    let approvals = [0u32, 2]
        .iter()
        .map(|m| {
            approve_quantum_day(
                *m,
                &e.gov[*m as usize],
                domain,
                effective,
                affected.clone(),
                [1; 16],
            )
        })
        .collect();
    let q = new_quantum_day(domain, effective, affected, [1; 16], approvals);
    e.seq
        .lock()
        .unwrap()
        .submit_bytes(&to_bytes(&Envelope::QuantumDay(q)), false)
        .unwrap();
    settle(e, a);
    assert_eq!(quantum_day_time(a.state()), Some(effective));
    effective
}

/// Move the clock past `effective` and sequence one record so the node sees it.
fn cross(e: &Env, a: &mut Participant, effective: u64) {
    e.clock.set(effective + SECOND);
    a.create_party("trigger").unwrap();
    settle(e, a);
    assert!(a.latest_record_time() >= effective);
}

fn static_lanes_of(a: &Participant, p: &PartyId) -> Vec<hw_participant::LaneInfo> {
    a.lanes(p)
        .lanes
        .into_iter()
        .filter(|l| l.kind == LaneKind::Static)
        .collect()
}

#[test]
fn static_lane_delegation_is_accepted() {
    let e = env();
    let mut a = node(&e);
    let p = a.create_party("p").unwrap();
    settle(&e, &mut a);
    let ids = a.create_lanes(p, static_request()).unwrap();
    settle(&e, &mut a);
    assert_eq!(a.delegation_outcome(&ids[0]), Some(Outcome::Accepted));
    let lane = &a.state().lanes[&ids[0]];
    match &lane.delegation.kind {
        DelegationKind::Static { alg, pk } => {
            assert_eq!(*alg, AlgId::MlDsa44.to_u8());
            assert!(!pk.is_empty());
        }
        other => panic!("{other:?}"),
    }
    let info = a.lanes(&p).lanes;
    assert_eq!(info[0].kind, LaneKind::Static);
    assert_eq!(info[0].alg, AlgId::MlDsa44);
}

#[test]
fn static_lane_signs_repeatedly_with_fresh_submission_ids() {
    let e = env();
    let mut a = node(&e);
    let p = a.create_party("p").unwrap();
    settle(&e, &mut a);
    let ids = a.create_lanes(p, static_request()).unwrap();
    settle(&e, &mut a);
    let sids: Vec<SubmissionId> = (1..=3)
        .map(|i| a.submit_command(p, iou(p, i), vec![], None, None).unwrap())
        .collect();
    let distinct: BTreeSet<SubmissionId> = sids.iter().copied().collect();
    assert_eq!(distinct.len(), 3);
    settle(&e, &mut a);
    for sid in &sids {
        assert_eq!(status_of(&a, sid), Some(Outcome::Accepted));
    }
    assert_eq!(a.state().lanes[&ids[0]].state.uses, 3);
    assert_eq!(a.state().lanes[&ids[0]].state.status, LaneStatus::Open);
}

#[test]
fn participant_switches_to_static_lane_when_quantum_day_takes_effect() {
    let e = env();
    let mut a = node(&e);
    let (p, _chain) = party_with_chain(&e, &mut a);
    let effective = schedule(&e, &mut a);
    assert!(
        static_lanes_of(&a, &p).is_empty(),
        "no switch before the day"
    );
    let before = a.root_signature_count(&p);
    cross(&e, &mut a, effective);
    assert_eq!(static_lanes_of(&a, &p).len(), 1);
    assert_eq!(a.root_signature_count(&p), before + 1, "one root signature");
    settle(&e, &mut a);
    let sid = a.submit_command(p, iou(p, 1), vec![], None, None).unwrap();
    settle(&e, &mut a);
    assert_eq!(status_of(&a, &sid), Some(Outcome::Accepted));
    let st = static_lanes_of(&a, &p);
    assert_eq!(st[0].uses, 1, "the command went out on the Static lane");
    // No second Static lane appears on later syncs.
    settle(&e, &mut a);
    assert_eq!(static_lanes_of(&a, &p).len(), 1);
}

#[test]
fn chain_lanes_keep_working_until_the_effective_time() {
    let e = env();
    let mut a = node(&e);
    let (p, chain) = party_with_chain(&e, &mut a);
    schedule(&e, &mut a);
    let sid = a.submit_command(p, iou(p, 1), vec![], None, None).unwrap();
    settle(&e, &mut a);
    assert_eq!(status_of(&a, &sid), Some(Outcome::Accepted));
    assert_eq!(a.state().lanes[&chain].state.uses, 1);
    assert!(static_lanes_of(&a, &p).is_empty());
}

#[test]
fn command_rejected_by_quantum_day_is_resigned_on_static_lane() {
    let e = env();
    let mut a = node(&e);
    let (p, _chain) = party_with_chain(&e, &mut a);
    let effective = schedule(&e, &mut a);
    // The clock has passed the day but this node has not seen a record that late.
    e.clock.set(effective + SECOND);
    let sid = a.submit_command(p, iou(p, 7), vec![], None, None).unwrap();
    settle(&e, &mut a);
    assert_eq!(
        status_of(&a, &sid),
        Some(Outcome::Rejected(Reject::QuantumDay))
    );
    assert_eq!(a.resubmitted_as(&sid), None, "no Static lane is open yet");
    settle(&e, &mut a);
    let new = a.resubmitted_as(&sid).expect("re-signed");
    settle(&e, &mut a);
    assert_eq!(status_of(&a, &new), Some(Outcome::Accepted));
    assert_eq!(static_lanes_of(&a, &p).len(), 1);
}

#[test]
fn named_chain_lane_after_cutover_is_sent_and_rejected() {
    let e = env();
    let mut a = node(&e);
    let (p, chain) = party_with_chain(&e, &mut a);
    let effective = schedule(&e, &mut a);
    cross(&e, &mut a, effective);
    let sid = a
        .submit_command(p, iou(p, 1), vec![], None, Some(chain))
        .unwrap();
    settle(&e, &mut a);
    assert_eq!(
        status_of(&a, &sid),
        Some(Outcome::Rejected(Reject::QuantumDay))
    );
    settle(&e, &mut a);
    assert_eq!(a.resubmitted_as(&sid), None);
}

#[test]
fn no_chain_reanchor_after_cutover() {
    let mut config = Config::default();
    config.lane.max_uses = 3;
    let e = env_with(config);
    let mut a = node(&e);
    let (p, chain) = party_with_chain(&e, &mut a);
    let effective = schedule(&e, &mut a);
    cross(&e, &mut a, effective);
    for i in 1..=3 {
        a.submit_command(p, iou(p, i), vec![], None, Some(chain))
            .unwrap();
        settle(&e, &mut a);
    }
    assert_eq!(a.state().lanes[&chain].state.uses, 3, "the lane is used up");
    settle(&e, &mut a);
    assert_eq!(a.lanes(&p).reanchors, 0);
    assert!(a.reanchor_events().is_empty());
}

#[test]
fn escrow_ignores_static_keys() {
    let e = env();
    let mut a = node(&e);
    let lines = Arc::new(Mutex::new(Vec::new()));
    a.set_escrow_sink(EscrowSink::Memory(lines.clone()));
    let p = a.create_party("p").unwrap();
    settle(&e, &mut a);
    a.create_lanes(p, static_request()).unwrap();
    settle(&e, &mut a);
    for i in 1..=2 {
        a.submit_command(p, iou(p, i), vec![], None, None).unwrap();
    }
    settle(&e, &mut a);
    assert!(
        lines.lock().unwrap().is_empty(),
        "Static keys are not escrowed"
    );
    // Control: a Chain lane key is.
    a.create_lanes(
        p,
        LaneRequest {
            count: 1,
            ..LaneRequest::default()
        },
    )
    .unwrap();
    settle(&e, &mut a);
    a.submit_command(p, iou(p, 3), vec![], None, None).unwrap();
    assert_eq!(lines.lock().unwrap().len(), 1);
}
