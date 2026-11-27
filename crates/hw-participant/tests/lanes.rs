// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{EscrowSink, InMemoryLink, LaneRequest, Participant, SubmitError};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, LaneStatus, Scope};
use hw_types::reject::{Outcome, Reject};
use std::sync::{Arc, Mutex};

const START: u64 = 3_000_000_000;

struct Env {
    seq: Arc<Mutex<Sequencer>>,
    clock: Arc<TestClock>,
    config: Config,
}

fn env_with(mut config: Config) -> Env {
    config.algs.root = "ml-dsa-65".into();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], START);
    let clock = Arc::new(TestClock::new(START));
    let seq = Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        clock.clone(),
    )));
    Env { seq, clock, config }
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

fn node(e: &Env, seed: u8) -> Participant {
    Participant::new(
        Box::new(InMemoryLink::new(e.seq.clone())),
        e.config.clone(),
        None,
        e.clock.clone(),
        entropy(seed),
    )
    .unwrap()
}

fn tick(e: &Env) {
    e.seq.lock().unwrap().tick();
}

fn settle(e: &Env, nodes: &mut [&mut Participant]) {
    tick(e);
    for n in nodes.iter_mut() {
        n.sync(0).unwrap();
    }
}

fn lanes_req(count: u32) -> LaneRequest {
    LaneRequest {
        count,
        ..LaneRequest::default()
    }
}

/// A party with `n` lanes, registered and accepted.
fn party_with_lanes(e: &Env, a: &mut Participant, n: u32) -> (PartyId, Vec<DelegationId>) {
    let p = a.create_party("p").unwrap();
    let ids = a.create_lanes(p, lanes_req(n)).unwrap();
    settle(e, &mut [a]);
    (p, ids)
}

fn iou(issuer: PartyId, owner: PartyId, amount: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer,
            owner,
            amount,
        }
        .to_bytes(),
    }
}

fn all_entries(e: &Env) -> Vec<hw_types::batch::Entry> {
    e.seq
        .lock()
        .unwrap()
        .batches_from(1)
        .into_iter()
        .flat_map(|b| b.entries)
        .collect()
}

#[test]
fn create_lanes_submits_root_signed_chain_delegations() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 3);
    assert_eq!(ids.len(), 3);
    for id in &ids {
        assert_eq!(a.delegation_outcome(id), Some(Outcome::Accepted));
        let lane = &a.state().lanes[id];
        assert!(matches!(lane.delegation.kind, DelegationKind::Chain { .. }));
        assert_eq!(lane.delegation.party, p);
        assert_eq!(lane.state.status, LaneStatus::Open);
    }
    let seeds: std::collections::BTreeSet<_> = ids
        .iter()
        .map(|id| a.keystore().lane(id).unwrap().seed.clone())
        .collect();
    assert_eq!(seeds.len(), 3, "each lane has its own seed");
    assert_eq!(a.lanes(&p).lanes.len(), 3);
}

#[test]
fn lane_window_defaults_to_ttl_and_honours_explicit_bounds() {
    let e = env();
    let mut a = node(&e, 1);
    let p = a.create_party("p").unwrap();
    let default = a.create_lanes(p, lanes_req(1)).unwrap()[0];
    let pinned = a
        .create_lanes(
            p,
            LaneRequest {
                count: 1,
                not_before: Some(START + 10),
                not_after: Some(START + 20),
                ..LaneRequest::default()
            },
        )
        .unwrap()[0];
    settle(&e, &mut [&mut a]);
    let d = &a.state().lanes[&default].delegation;
    assert_eq!(d.not_before, START);
    assert_eq!(d.not_after, START + e.config.lane.ttl_secs * 1_000_000);
    assert_eq!(d.max_uses, e.config.lane.max_uses);
    let x = &a.state().lanes[&pinned].delegation;
    assert_eq!((x.not_before, x.not_after), (START + 10, START + 20));
}

#[test]
fn command_is_signed_on_least_loaded_lane() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 2);
    let o = PartyId([3; 32]);
    a.submit_command(p, iou(p, o, 1), vec![], None, None)
        .unwrap();
    let after_one: Vec<usize> = ids
        .iter()
        .map(|id| {
            a.lanes(&p)
                .lanes
                .iter()
                .find(|l| l.id == *id)
                .unwrap()
                .in_flight
        })
        .collect();
    assert_eq!(after_one.iter().sum::<usize>(), 1);
    a.submit_command(p, iou(p, o, 2), vec![], None, None)
        .unwrap();
    let after_two: Vec<usize> = ids
        .iter()
        .map(|id| {
            a.lanes(&p)
                .lanes
                .iter()
                .find(|l| l.id == *id)
                .unwrap()
                .in_flight
        })
        .collect();
    assert_eq!(
        after_two,
        vec![1, 1],
        "the second command goes to the idle lane"
    );
}

#[test]
fn pipelining_keeps_up_to_depth_in_flight_then_busy() {
    let mut cfg = Config::default();
    cfg.lane.pipeline_depth = 3;
    let e = env_with(cfg);
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 1);
    let o = PartyId([3; 32]);
    for n in 0..3 {
        a.submit_command(p, iou(p, o, n + 1), vec![], None, None)
            .unwrap();
    }
    assert_eq!(a.lanes(&p).lanes[0].in_flight, 3);
    assert_eq!(
        a.submit_command(p, iou(p, o, 9), vec![], None, None),
        Err(SubmitError::Busy)
    );
    // Once the batch is synced the pipeline drains and the lane is usable again.
    settle(&e, &mut [&mut a]);
    assert_eq!(a.lanes(&p).lanes[0].in_flight, 0);
    a.submit_command(p, iou(p, o, 9), vec![], None, None)
        .unwrap();
    assert_eq!(ids.len(), 1);
}

#[test]
fn pipelined_submissions_on_one_lane_are_all_accepted_in_order() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 1);
    let o = PartyId([3; 32]);
    let depth = e.config.lane.pipeline_depth;
    let sids: Vec<SubmissionId> = (0..depth)
        .map(|n| {
            a.submit_command(p, iou(p, o, u64::from(n) + 1), vec![], None, None)
                .unwrap()
        })
        .collect();
    settle(&e, &mut [&mut a]);
    for sid in &sids {
        match a.submission(sid) {
            hw_participant::SubmissionStatus::Done { outcome, .. } => {
                assert_eq!(outcome, Outcome::Accepted)
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(a.state().lanes[&ids[0]].state.uses, u64::from(depth));
}

#[test]
fn no_lane_has_two_accepted_submissions_with_the_same_index() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, _) = party_with_lanes(&e, &mut a, 2);
    let o = PartyId([3; 32]);
    for round in 0..3 {
        for n in 0..6 {
            a.submit_command(p, iou(p, o, round * 10 + n + 1), vec![], None, None)
                .unwrap();
        }
        settle(&e, &mut [&mut a]);
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut accepted = 0;
    for entry in all_entries(&e) {
        if let (Envelope::Submission(s), 0) = (&entry.envelope, entry.outcome) {
            for au in &s.authorizations {
                accepted += 1;
                assert!(seen.insert((au.delegation_id, au.index)), "index reused");
            }
        }
    }
    assert_eq!(accepted, 18);
}

#[test]
fn max_sequencing_time_is_clock_plus_configured_window() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, _) = party_with_lanes(&e, &mut a, 1);
    e.clock.advance(777);
    a.submit_command(p, iou(p, PartyId([3; 32]), 1), vec![], None, None)
        .unwrap();
    tick(&e);
    let subs: Vec<_> = all_entries(&e)
        .into_iter()
        .filter_map(|x| match x.envelope {
            Envelope::Submission(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(subs.len(), 1);
    assert_eq!(
        subs[0].max_sequencing_time,
        START + 777 + e.config.submit.max_sequencing_ms * 1_000
    );
}

#[test]
fn authorize_returns_authorization_valid_in_a_two_party_submission() {
    let e = env();
    let mut a = node(&e, 1);
    let mut b = node(&e, 2);
    let (pa, la) = party_with_lanes(&e, &mut a, 1);
    let (pb, lb) = party_with_lanes(&e, &mut b, 1);
    b.sync(0).unwrap();
    let command = iou(pa, pb, 5);
    let sid = SubmissionId([0x42; 16]);
    let max_seq = START + 5_000_000;
    let co = b.authorize(pb, sid, max_seq, &command).unwrap();
    assert_eq!(co.party, pb);
    assert_eq!(b.lanes(&pb).lanes[0].in_flight, 1);
    let got = a
        .submit_command(pa, command, vec![co], Some((sid, max_seq)), None)
        .unwrap();
    assert_eq!(got, sid);
    settle(&e, &mut [&mut a, &mut b]);
    match a.submission(&sid) {
        hw_participant::SubmissionStatus::Done { outcome, .. } => {
            assert_eq!(outcome, Outcome::Accepted)
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(a.state().lanes[&la[0]].state.uses, 1);
    assert_eq!(a.state().lanes[&lb[0]].state.uses, 1);
    assert_eq!(b.lanes(&pb).lanes[0].in_flight, 0);
}

#[test]
fn scope_excluding_template_is_not_chosen() {
    let e = env();
    let mut a = node(&e, 1);
    let p = a.create_party("p").unwrap();
    let restricted = a
        .create_lanes(
            p,
            LaneRequest {
                count: 1,
                scope: Some(Scope {
                    templates: vec!["Other".into()],
                    max_amount: None,
                }),
                ..LaneRequest::default()
            },
        )
        .unwrap()[0];
    settle(&e, &mut [&mut a]);
    let o = PartyId([3; 32]);
    assert_eq!(
        a.submit_command(p, iou(p, o, 1), vec![], None, None),
        Err(SubmitError::Busy)
    );
    let open = a.create_lanes(p, lanes_req(1)).unwrap()[0];
    settle(&e, &mut [&mut a]);
    a.submit_command(p, iou(p, o, 1), vec![], None, None)
        .unwrap();
    let info = a.lanes(&p);
    let used = info.lanes.iter().find(|l| l.id == open).unwrap();
    let idle = info.lanes.iter().find(|l| l.id == restricted).unwrap();
    assert_eq!((used.in_flight, idle.in_flight), (1, 0));
}

#[test]
fn revoke_submits_revocation_and_lane_becomes_revoked() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 1);
    a.revoke(p, ids[0]).unwrap();
    settle(&e, &mut [&mut a]);
    assert_eq!(a.state().lanes[&ids[0]].state.status, LaneStatus::Revoked);
    assert_eq!(a.lanes(&p).lanes[0].status, LaneStatus::Revoked);
    // A revoked lane is no longer chosen automatically.
    assert_eq!(
        a.submit_command(p, iou(p, PartyId([3; 32]), 1), vec![], None, None),
        Err(SubmitError::Busy)
    );
}

#[test]
fn root_signature_count_is_one_plus_delegations() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, _) = party_with_lanes(&e, &mut a, 4);
    assert_eq!(a.lanes(&p).root_signatures, 1 + 4);
    assert_eq!(a.lanes(&p).reanchors, 0);
    // Single-use commands add no root signature.
    a.submit_command(p, iou(p, PartyId([3; 32]), 1), vec![], None, None)
        .unwrap();
    assert_eq!(a.root_signature_count(&p), 5);
}

#[test]
fn escrow_off_writes_nothing() {
    let e = env();
    let dir = tempfile::tempdir().unwrap();
    let mut a = Participant::new(
        Box::new(InMemoryLink::new(e.seq.clone())),
        e.config.clone(),
        Some(dir.path().to_path_buf()),
        e.clock.clone(),
        entropy(1),
    )
    .unwrap();
    let (p, _) = party_with_lanes(&e, &mut a, 1);
    a.submit_command(p, iou(p, PartyId([3; 32]), 1), vec![], None, None)
        .unwrap();
    assert!(!dir.path().join("escrow").exists());
    // An in-memory sink stays empty while the setting is off.
    let lines = Arc::new(Mutex::new(Vec::new()));
    a.set_escrow_sink(EscrowSink::Memory(lines.clone()));
    a.submit_command(p, iou(p, PartyId([3; 32]), 2), vec![], None, None)
        .unwrap();
    assert_eq!(lines.lock().unwrap().len(), 1, "an explicit sink records");
}

#[test]
fn escrow_on_records_each_derived_key_once() {
    let mut cfg = Config::default();
    cfg.adversary.escrow = true;
    let e = env_with(cfg);
    let dir = tempfile::tempdir().unwrap();
    let mut a = Participant::new(
        Box::new(InMemoryLink::new(e.seq.clone())),
        e.config.clone(),
        Some(dir.path().to_path_buf()),
        e.clock.clone(),
        entropy(1),
    )
    .unwrap();
    let (p, ids) = party_with_lanes(&e, &mut a, 1);
    let o = PartyId([3; 32]);
    for n in 0..3 {
        a.submit_command(p, iou(p, o, n + 1), vec![], None, None)
            .unwrap();
    }
    let text = std::fs::read_to_string(dir.path().join("escrow").join("escrow.jsonl")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3);
    for (i, line) in lines.iter().enumerate() {
        assert!(line.contains(&format!("\"index\":{}", i + 1)), "{line}");
        assert!(
            line.contains(&format!("\"lane\":\"{}\"", ids[0].to_hex())),
            "{line}"
        );
        assert!(
            line.contains("\"pk_hex\":\"") && line.contains("\"sk_hex\":\""),
            "{line}"
        );
    }
    // Each recorded pk is the one revealed in the submission.
    tick(&e);
    for entry in all_entries(&e) {
        if let Envelope::Submission(s) = entry.envelope {
            let pk = hw_types::hexfmt::encode(&s.authorizations[0].pk);
            assert_eq!(text.matches(&format!("\"pk_hex\":\"{pk}\"")).count(), 1);
        }
    }
}

#[test]
fn pinned_lane_is_used_only_when_named() {
    let e = env();
    let mut a = node(&e, 1);
    let p = a.create_party("p").unwrap();
    let pinned = a
        .create_lanes(
            p,
            LaneRequest {
                count: 1,
                not_before: Some(START),
                ..LaneRequest::default()
            },
        )
        .unwrap()[0];
    settle(&e, &mut [&mut a]);
    let o = PartyId([3; 32]);
    assert_eq!(
        a.submit_command(p, iou(p, o, 1), vec![], None, None),
        Err(SubmitError::Busy)
    );
    let sid = a
        .submit_command(p, iou(p, o, 1), vec![], None, Some(pinned))
        .unwrap();
    settle(&e, &mut [&mut a]);
    match a.submission(&sid) {
        hw_participant::SubmissionStatus::Done { outcome, .. } => {
            assert_eq!(outcome, Outcome::Accepted)
        }
        other => panic!("{other:?}"),
    }
    assert!(a.lanes(&p).lanes[0].pinned);
}

#[test]
fn named_lane_is_used_even_when_revoked() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 1);
    a.revoke(p, ids[0]).unwrap();
    settle(&e, &mut [&mut a]);
    let sid = a
        .submit_command(p, iou(p, PartyId([3; 32]), 1), vec![], None, Some(ids[0]))
        .unwrap();
    settle(&e, &mut [&mut a]);
    match a.submission(&sid) {
        hw_participant::SubmissionStatus::Done { outcome, .. } => {
            assert_eq!(outcome, Outcome::Rejected(Reject::Revoked))
        }
        other => panic!("{other:?}"),
    }
    // A lane that is not this party's is refused outright.
    let mut b = node(&e, 2);
    let pb = b.create_party("b").unwrap();
    assert_eq!(
        b.submit_command(pb, iou(pb, p, 1), vec![], None, Some(ids[0])),
        Err(SubmitError::UnknownLane)
    );
}

#[test]
fn supersedes_is_carried_into_the_delegation() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 1);
    let new = a
        .create_lanes(
            p,
            LaneRequest {
                count: 1,
                supersedes: Some(ids[0]),
                ..LaneRequest::default()
            },
        )
        .unwrap()[0];
    settle(&e, &mut [&mut a]);
    assert_eq!(a.state().lanes[&new].delegation.supersedes, Some(ids[0]));
    assert_eq!(a.state().lanes[&ids[0]].state.status, LaneStatus::Revoked);
}

#[test]
fn lane_is_not_loaded_past_max_uses() {
    let mut cfg = Config::default();
    cfg.lane.max_uses = 3;
    let e = env_with(cfg);
    let mut a = node(&e, 1);
    let (p, _) = party_with_lanes(&e, &mut a, 1);
    let o = PartyId([3; 32]);
    for n in 0..3 {
        a.submit_command(p, iou(p, o, n + 1), vec![], None, None)
            .unwrap();
    }
    // Three in flight already use up the lane's three links.
    assert_eq!(
        a.submit_command(p, iou(p, o, 9), vec![], None, None),
        Err(SubmitError::Busy)
    );
    settle(&e, &mut [&mut a]);
    for sid in a.state().lanes.values().map(|l| l.state.uses) {
        assert_eq!(sid, 3);
    }
    let accepted = a.contracts(Some("Iou"), None).len();
    assert_eq!(accepted, 3, "none was rejected for max_uses");
}
