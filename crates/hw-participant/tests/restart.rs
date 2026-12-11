// SPDX-License-Identifier: Apache-2.0

//! A participant that restarts from its keystore and `batches.log` can sign again.

use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::build::{approve_quantum_day, new_quantum_day};
use hw_ledger::quantum_day::quantum_day_time;
use hw_participant::{
    InMemoryLink, LaneInfo, LaneKind, LaneRequest, Participant, SubmissionStatus,
};
use hw_sequencer::{Clock, Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, LaneStatus};
use hw_types::reject::Outcome;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const START: u64 = 4_000_000_000;
const SECOND: u64 = 1_000_000;

struct Env {
    seq: Arc<Mutex<Sequencer>>,
    clock: Arc<TestClock>,
    config: Config,
    gov: Vec<KeyPair>,
    dir: tempfile::TempDir,
}

fn env() -> Env {
    let mut config = Config::default();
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
        dir: tempfile::tempdir().unwrap(),
    }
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

/// Start (or restart) the participant on the environment's data directory. Each start
/// uses its own entropy stream, as a new process would.
fn start(e: &Env, seed: u8) -> Participant {
    Participant::new(
        Box::new(InMemoryLink::new(e.seq.clone())),
        e.config.clone(),
        Some(e.dir.path().to_path_buf()),
        e.clock.clone(),
        entropy(seed),
    )
    .unwrap()
}

fn settle(e: &Env, a: &mut Participant) {
    e.seq.lock().unwrap().tick();
    a.sync(0).unwrap();
    // Re-anchoring delegations submitted by that sync are sequenced by the next one.
    e.seq.lock().unwrap().tick();
    a.sync(0).unwrap();
}

fn iou(issuer: PartyId) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer,
            owner: PartyId([3; 32]),
            amount: 1,
        }
        .to_bytes(),
    }
}

fn chain_request(count: u32) -> LaneRequest {
    LaneRequest {
        count,
        ..LaneRequest::default()
    }
}

fn static_request() -> LaneRequest {
    LaneRequest {
        count: 1,
        kind: Some(LaneKind::Static),
        ..LaneRequest::default()
    }
}

fn status_of(a: &Participant, sid: &SubmissionId) -> Option<Outcome> {
    match a.submission(sid) {
        SubmissionStatus::Done { outcome, .. } => Some(outcome),
        SubmissionStatus::Pending => None,
    }
}

fn open_lanes(a: &Participant, p: &PartyId, kind: LaneKind) -> Vec<LaneInfo> {
    a.lanes(p)
        .lanes
        .into_iter()
        .filter(|l| l.kind == kind && l.status == LaneStatus::Open && l.accepted)
        .collect()
}

/// Every delegation the sequencer has ordered after batch height `from`.
fn delegations_since(e: &Env, from: u64) -> Vec<hw_types::records::Delegation> {
    e.seq
        .lock()
        .unwrap()
        .batches_from(from + 1)
        .into_iter()
        .flat_map(|b| b.entries)
        .filter_map(|entry| match entry.envelope {
            Envelope::Delegation(d) => Some(d),
            _ => None,
        })
        .collect()
}

fn schedule_quantum_day(e: &Env, a: &mut Participant) -> u64 {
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

#[test]
fn restart_reaches_the_same_height_and_state_digest() {
    let e = env();
    let mut a = start(&e, 1);
    let p = a.create_party("p").unwrap();
    a.create_lanes(p, chain_request(2)).unwrap();
    settle(&e, &mut a);
    let before = a.health();
    assert!(before.0 >= 1);
    drop(a);
    let again = start(&e, 2);
    assert_eq!(again.health(), before);
    assert_eq!(again.state().parties.len(), 1);
}

#[test]
fn restart_keeps_open_static_lanes_usable() {
    let e = env();
    let mut a = start(&e, 1);
    let p = a.create_party("p").unwrap();
    settle(&e, &mut a);
    let ids = a.create_lanes(p, static_request()).unwrap();
    settle(&e, &mut a);
    assert_eq!(open_lanes(&a, &p, LaneKind::Static).len(), 1);
    drop(a);

    let mut b = start(&e, 2);
    let lanes = open_lanes(&b, &p, LaneKind::Static);
    assert_eq!(lanes.len(), 1);
    assert_eq!(lanes[0].id, ids[0]);
    // It signs at once, with no new delegation.
    let before = e.seq.lock().unwrap().height();
    let sid = b.submit_command(p, iou(p), vec![], None, None).unwrap();
    settle(&e, &mut b);
    assert_eq!(status_of(&b, &sid), Some(Outcome::Accepted));
    assert!(
        delegations_since(&e, before).is_empty(),
        "a Static lane needs no replacement"
    );
}

#[test]
fn restart_supersedes_every_open_chain_lane() {
    let e = env();
    let mut a = start(&e, 1);
    let p = a.create_party("p").unwrap();
    let old = a.create_lanes(p, chain_request(2)).unwrap();
    settle(&e, &mut a);
    assert_eq!(open_lanes(&a, &p, LaneKind::Chain).len(), 2);
    drop(a);

    let mut b = start(&e, 2);
    let height = e.seq.lock().unwrap().height();
    let at_restart = b.latest_record_time();
    // Nothing is replaced until outcomes are processed.
    assert!(delegations_since(&e, height).is_empty());
    settle(&e, &mut b);
    let superseding = delegations_since(&e, height);
    assert_eq!(superseding.len(), 2);
    let mut replaced: Vec<DelegationId> = superseding.iter().filter_map(|d| d.supersedes).collect();
    replaced.sort();
    let mut want = old.clone();
    want.sort();
    assert_eq!(replaced, want);
    for d in &superseding {
        assert!(matches!(d.kind, DelegationKind::Chain { .. }));
    }
    // The old lanes are no longer open; two new ones are.
    for id in &old {
        assert_ne!(b.state().lanes[id].state.status, LaneStatus::Open);
    }
    assert_eq!(open_lanes(&b, &p, LaneKind::Chain).len(), 2);
    let events = b.reanchor_events();
    assert_eq!(events.len(), 2);
    assert!(
        events
            .iter()
            .all(|ev| ev.first_failure_record_time == Some(at_restart))
    );
}

#[test]
fn restarted_participant_submits_and_is_accepted() {
    let e = env();
    let mut a = start(&e, 1);
    let p = a.create_party("p").unwrap();
    a.create_lanes(p, chain_request(2)).unwrap();
    settle(&e, &mut a);
    drop(a);

    let mut b = start(&e, 2);
    // Before the replacement lanes exist there is nothing to sign on.
    assert!(b.submit_command(p, iou(p), vec![], None, None).is_err());
    settle(&e, &mut b);
    let sid = b.submit_command(p, iou(p), vec![], None, None).unwrap();
    settle(&e, &mut b);
    assert_eq!(status_of(&b, &sid), Some(Outcome::Accepted));
}

#[test]
fn restart_ignores_a_lane_seed_without_an_accepted_delegation() {
    let e = env();
    let mut a = start(&e, 1);
    let p = a.create_party("p").unwrap();
    settle(&e, &mut a);
    drop(a);
    // A seed on disk whose delegation the ledger never saw.
    let stray = DelegationId([0xAB; 32]);
    let path: PathBuf = Path::new(e.dir.path())
        .join("keystore")
        .join(format!("lane-{}.key", stray.to_hex()));
    let mut bytes = vec![AlgId::P256.to_u8()];
    bytes.extend_from_slice(&[7u8; 32]);
    std::fs::write(&path, bytes).unwrap();

    let mut b = start(&e, 2);
    assert!(b.lanes(&p).lanes.iter().all(|l| l.id != stray));
    let height = e.seq.lock().unwrap().height();
    settle(&e, &mut b);
    // Nothing was submitted on its behalf.
    assert!(delegations_since(&e, height).is_empty());
    assert!(b.lanes(&p).lanes.is_empty());
}

#[test]
fn restart_after_an_effective_quantum_day_issues_no_chain_delegation() {
    let e = env();
    let mut a = start(&e, 1);
    let p = a.create_party("p").unwrap();
    a.create_lanes(p, chain_request(1)).unwrap();
    settle(&e, &mut a);
    let effective = schedule_quantum_day(&e, &mut a);
    // A record past the effective time is sequenced, but the first node stops before it
    // has seen it: only the restarted one learns that the day has come.
    e.clock.set(effective + SECOND);
    a.create_party("trigger").unwrap();
    e.seq.lock().unwrap().tick();
    assert!(a.latest_record_time() < effective);
    drop(a);

    let mut b = start(&e, 2);
    assert!(b.latest_record_time() < effective);
    let height = e.seq.lock().unwrap().height();
    settle(&e, &mut b);
    assert!(b.latest_record_time() >= effective);
    let issued = delegations_since(&e, height);
    assert!(!issued.is_empty(), "the party needs a Static lane");
    for d in &issued {
        assert!(
            matches!(d.kind, DelegationKind::Static { .. }),
            "a Chain delegation was issued after the quantum day: {d:?}"
        );
    }
    assert!(!open_lanes(&b, &p, LaneKind::Static).is_empty());
}

#[test]
fn a_lane_accepted_after_the_restart_replay_is_adopted_at_the_next_sync() {
    // Found by the simulation (seed 1, 60 steps, three parties, fault rate 200000 ppm): a
    // participant that restarted with a batch log that did not yet hold its lane's
    // delegation never learned of the lane and could not sign again.
    let e = env();
    let mut a = start(&e, 1);
    let party = a.create_party("A").unwrap();
    settle(&e, &mut a);
    let ids = a
        .create_lanes(
            party,
            LaneRequest {
                count: 1,
                kind: Some(LaneKind::Static),
                ..LaneRequest::default()
            },
        )
        .unwrap();
    // The delegation is sequenced, but the participant restarts before it has seen it.
    e.seq.lock().unwrap().tick();
    drop(a);
    let mut a = start(&e, 2);
    assert!(a.lanes(&party).lanes.is_empty());
    assert!(
        a.submit_command(party, iou(party), vec![], None, None)
            .is_err()
    );
    a.sync(0).unwrap();
    let lanes = a.lanes(&party).lanes;
    assert_eq!(lanes.len(), 1);
    assert_eq!(lanes[0].id, ids[0]);
    assert!(lanes[0].accepted);
    let sid = a
        .submit_command(party, iou(party), vec![], None, None)
        .unwrap();
    settle(&e, &mut a);
    assert!(matches!(
        a.submission(&sid),
        SubmissionStatus::Done {
            outcome: Outcome::Accepted,
            ..
        }
    ));
}
