// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{
    DebugHooks, InMemoryLink, LaneRequest, LaneSelector, Participant, SequencerLink,
    SubmissionStatus,
};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::batch::Batch;
use hw_types::canon::from_bytes;
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope, LaneStatus};
use hw_types::reject::{Outcome, Reject};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const START: u64 = 4_000_000_000;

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

fn node_over(e: &Env, link: Box<dyn SequencerLink>, seed: u8) -> Participant {
    Participant::new(link, e.config.clone(), None, e.clock.clone(), entropy(seed)).unwrap()
}

fn node(e: &Env, seed: u8) -> Participant {
    node_over(e, Box::new(InMemoryLink::new(e.seq.clone())), seed)
}

fn tick(e: &Env) {
    e.seq.lock().unwrap().tick();
}

fn settle(e: &Env, a: &mut Participant) {
    tick(e);
    a.sync(0).unwrap();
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

fn party_with_lanes(e: &Env, a: &mut Participant, n: u32) -> (PartyId, Vec<DelegationId>) {
    let p = a.create_party("p").unwrap();
    let ids = a
        .create_lanes(
            p,
            LaneRequest {
                count: n,
                ..LaneRequest::default()
            },
        )
        .unwrap();
    settle(e, a);
    (p, ids)
}

fn status_of(a: &Participant, sid: &SubmissionId) -> Option<Outcome> {
    match a.submission(sid) {
        SubmissionStatus::Done { outcome, .. } => Some(outcome),
        SubmissionStatus::Pending => None,
    }
}

/// The submission id and lane of a held envelope.
fn held_identity(bytes: &[u8]) -> (SubmissionId, DelegationId) {
    match from_bytes::<Envelope>(bytes, u32::MAX).unwrap() {
        Envelope::Submission(s) => (s.submission_id, s.authorizations[0].delegation_id),
        other => panic!("{other:?}"),
    }
}

/// Send `n` Iou creates with distinct amounts; returns their ids.
fn send_n(a: &mut Participant, p: PartyId, n: u64) -> Vec<SubmissionId> {
    (1..=n)
        .map(|i| {
            a.submit_command(p, iou(p, PartyId([3; 32]), i), vec![], None, None)
                .unwrap()
        })
        .collect()
}

/// One lane, five commands, the hook drops index 3.
fn dropped_on_single_lane() -> (Env, Participant, PartyId, DelegationId, Vec<SubmissionId>) {
    let e = env();
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 1);
    a.set_debug_hooks(DebugHooks::parse(Some("*:3")).unwrap());
    let sids = send_n(&mut a, p, 5);
    (e, a, p, ids[0], sids)
}

#[test]
fn drop_hook_holds_submission_and_later_ones_mismatch() {
    let (e, mut a, _p, _lane, sids) = dropped_on_single_lane();
    assert_eq!(a.held().len(), 1);
    assert_eq!(held_identity(&a.held()[0]).0, sids[2]);
    settle(&e, &mut a);
    assert_eq!(status_of(&a, &sids[0]), Some(Outcome::Accepted));
    assert_eq!(status_of(&a, &sids[1]), Some(Outcome::Accepted));
    assert_eq!(status_of(&a, &sids[2]), None, "the held one was never sent");
    for sid in &sids[3..] {
        assert_eq!(
            status_of(&a, sid),
            Some(Outcome::Rejected(Reject::CommitmentMismatch))
        );
    }
    // The hook fires once.
    assert_eq!(a.held().len(), 1);
}

#[test]
fn mismatch_stops_lane_and_issues_superseding_delegation() {
    let (e, mut a, p, lane, _sids) = dropped_on_single_lane();
    settle(&e, &mut a);
    let events = a.reanchor_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].old_lane, lane);
    assert_eq!(events[0].party, p);
    // The lane is no longer used, even though it is still open in the ledger until
    // the superseding delegation is sequenced.
    assert_eq!(a.lanes(&p).reanchors, 1);
    settle(&e, &mut a);
    let new = events[0].new_lane;
    assert_eq!(a.state().lanes[&new].delegation.supersedes, Some(lane));
}

#[test]
fn superseding_delegation_is_accepted_and_old_lane_revoked() {
    let (e, mut a, _p, lane, _sids) = dropped_on_single_lane();
    settle(&e, &mut a);
    settle(&e, &mut a);
    let new = a.reanchor_events()[0].new_lane;
    assert_eq!(a.delegation_outcome(&new), Some(Outcome::Accepted));
    assert_eq!(a.state().lanes[&lane].state.status, LaneStatus::Revoked);
    assert_eq!(a.state().lanes[&new].state.status, LaneStatus::Open);
}

#[test]
fn late_delivery_of_held_submission_is_revoked() {
    let (e, mut a, _p, _lane, _sids) = dropped_on_single_lane();
    settle(&e, &mut a);
    settle(&e, &mut a);
    let held = a.held()[0].clone();
    let (sid, _) = held_identity(&held);
    e.seq.lock().unwrap().submit_bytes(&held, false).unwrap();
    settle(&e, &mut a);
    assert_eq!(
        status_of(&a, &sid),
        Some(Outcome::Rejected(Reject::Revoked))
    );
}

#[test]
fn failed_commands_are_resigned_on_another_lane_and_accepted() {
    let e = env();
    let mut a = node(&e, 1);
    let (p, _) = party_with_lanes(&e, &mut a, 2);
    a.set_debug_hooks(DebugHooks::parse(Some("*:3")).unwrap());
    let sids = send_n(&mut a, p, 12);
    let (held_sid, bad_lane) = held_identity(&a.held()[0]);
    for _ in 0..4 {
        settle(&e, &mut a);
    }
    let failed: Vec<&SubmissionId> = sids
        .iter()
        .filter(|s| status_of(&a, s) != Some(Outcome::Accepted))
        .collect();
    assert!(failed.contains(&&held_sid));
    assert!(
        failed.len() >= 2,
        "the held one and at least one later one failed"
    );
    for sid in failed {
        let again = a
            .resubmitted_as(sid)
            .unwrap_or_else(|| panic!("{sid:?} was not re-signed"));
        assert_eq!(status_of(&a, &again), Some(Outcome::Accepted));
        // The new command was signed on a lane other than the failed one.
        let lane_of_again = e
            .seq
            .lock()
            .unwrap()
            .batches_from(1)
            .into_iter()
            .flat_map(|b| b.entries)
            .find_map(|en| match en.envelope {
                Envelope::Submission(s) if s.submission_id == again => {
                    Some(s.authorizations[0].delegation_id)
                }
                _ => None,
            })
            .expect("the re-signed command was sequenced");
        assert_ne!(lane_of_again, bad_lane);
    }
    assert_eq!(a.contracts(Some("Iou"), None).len(), 12);
    assert_eq!(a.state().lanes[&bad_lane].state.status, LaneStatus::Revoked);
}

#[test]
fn reanchor_count_and_timing_are_recorded() {
    let (e, mut a, p, _lane, _sids) = dropped_on_single_lane();
    settle(&e, &mut a);
    let first = a.reanchor_events()[0].clone();
    assert!(first.first_failure_record_time.is_some());
    assert_eq!(first.delegation_record_time, None, "not sequenced yet");
    settle(&e, &mut a);
    let done = a.reanchor_events()[0].clone();
    let (t1, t2) = (
        done.first_failure_record_time.unwrap(),
        done.delegation_record_time.unwrap(),
    );
    assert!(t2 > t1, "{t1} {t2}");
    assert_eq!(a.lanes(&p).reanchors, 1);
    // One root signature for the registration, the first lane, and the superseding lane.
    assert_eq!(a.lanes(&p).root_signatures, 3);
}

/// Pretends to deliver submissions while the flag is set, and forwards nothing.
struct LossyLink {
    inner: InMemoryLink,
    lose: Arc<AtomicBool>,
}

impl SequencerLink for LossyLink {
    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        self.inner.genesis()
    }
    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        if self.lose.load(Ordering::SeqCst) {
            return Ok([0; 16]);
        }
        self.inner.submit(body, sealed)
    }
    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<Batch>, String> {
        self.inner.batches(from, wait_ms)
    }
}

#[test]
fn unsequenced_submission_past_max_sequencing_time_triggers_holder_rule() {
    let e = env();
    let lose = Arc::new(AtomicBool::new(false));
    let link = LossyLink {
        inner: InMemoryLink::new(e.seq.clone()),
        lose: lose.clone(),
    };
    let mut a = node_over(&e, Box::new(link), 1);
    let (p, _) = party_with_lanes(&e, &mut a, 2);
    lose.store(true, Ordering::SeqCst);
    let lost = a
        .submit_command(p, iou(p, PartyId([3; 32]), 1), vec![], None, None)
        .unwrap();
    lose.store(false, Ordering::SeqCst);
    // Before its max_sequencing_time passes nothing happens.
    settle(&e, &mut a);
    assert!(a.reanchor_events().is_empty());
    assert_eq!(status_of(&a, &lost), None);
    // Time moves on; another party's registration produces a later batch.
    e.clock
        .advance(e.config.submit.max_sequencing_ms * 1_000 + 1_000_000);
    let mut b = node(&e, 2);
    b.create_party("b").unwrap();
    settle(&e, &mut a);
    assert_eq!(a.reanchor_events().len(), 1, "the holder rule fired");
    let again = a
        .resubmitted_as(&lost)
        .expect("re-signed on the other lane");
    settle(&e, &mut a);
    assert_eq!(status_of(&a, &again), Some(Outcome::Accepted));
    assert_eq!(a.contracts(Some("Iou"), None).len(), 1);
}

#[test]
fn lane_is_reanchored_at_max_uses() {
    let mut cfg = Config::default();
    cfg.lane.max_uses = 3;
    let e = env_with(cfg);
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 1);
    send_n(&mut a, p, 3);
    settle(&e, &mut a);
    assert_eq!(a.state().lanes[&ids[0]].state.uses, 3);
    let events = a.reanchor_events();
    assert_eq!(events.len(), 1, "used up, so replaced without any failure");
    assert_eq!(events[0].first_failure_record_time, None);
    settle(&e, &mut a);
    assert_eq!(a.state().lanes[&ids[0]].state.status, LaneStatus::Revoked);
    assert_eq!(
        a.delegation_outcome(&events[0].new_lane),
        Some(Outcome::Accepted)
    );
    // The new lane takes over.
    let sid = a
        .submit_command(p, iou(p, PartyId([3; 32]), 9), vec![], None, None)
        .unwrap();
    settle(&e, &mut a);
    assert_eq!(status_of(&a, &sid), Some(Outcome::Accepted));
}

#[test]
fn lane_is_reanchored_before_not_after() {
    let mut cfg = Config::default();
    cfg.lane.ttl_secs = 3;
    let e = env_with(cfg);
    let mut a = node(&e, 1);
    let (p, ids) = party_with_lanes(&e, &mut a, 1);
    assert!(a.reanchor_events().is_empty());
    // Two seconds later the lane is within one max_sequencing window of its end.
    e.clock.advance(2_000_000);
    let mut b = node(&e, 2);
    b.create_party("b").unwrap();
    settle(&e, &mut a);
    let events = a.reanchor_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].old_lane, ids[0]);
    settle(&e, &mut a);
    assert_eq!(a.state().lanes[&ids[0]].state.status, LaneStatus::Revoked);
    assert_eq!(a.lanes(&p).reanchors, 1);
}

#[test]
fn pinned_lanes_are_never_reanchored() {
    let mut cfg = Config::default();
    cfg.lane.max_uses = 1;
    let e = env_with(cfg);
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
    settle(&e, &mut a);
    a.submit_command(p, iou(p, PartyId([3; 32]), 1), vec![], None, Some(pinned))
        .unwrap();
    settle(&e, &mut a);
    settle(&e, &mut a);
    assert!(a.reanchor_events().is_empty());
}

#[test]
fn drop_spec_parses_hex_lane_and_wildcard_and_rejects_garbage() {
    assert_eq!(
        DebugHooks::parse(Some("*:5")).unwrap().drop,
        Some((LaneSelector::Any, 5))
    );
    let id = DelegationId([0xAB; 32]);
    assert_eq!(
        DebugHooks::parse(Some(&format!("{}:7", id.to_hex())))
            .unwrap()
            .drop,
        Some((LaneSelector::Lane(id), 7))
    );
    for bad in [
        "nonsense", "*", "*:x", "*:-1", "zz:1", ":3", "abcd:1", "*:1:2",
    ] {
        assert!(DebugHooks::parse(Some(bad)).is_err(), "{bad}");
    }
    let hooks = DebugHooks::parse(Some("*:2")).unwrap();
    assert!(hooks.matches(&id, 2));
    assert!(!hooks.matches(&id, 3));
    let named = DebugHooks::parse(Some(&format!("{}:2", id.to_hex()))).unwrap();
    assert!(named.matches(&id, 2));
    assert!(!named.matches(&DelegationId([1; 32]), 2));
}

#[test]
fn no_hook_without_configuration() {
    assert_eq!(DebugHooks::parse(None).unwrap(), DebugHooks::none());
    assert_eq!(DebugHooks::parse(Some("")).unwrap(), DebugHooks::none());
    let e = env();
    let mut a = node(&e, 1);
    let (p, _) = party_with_lanes(&e, &mut a, 1);
    let sids = send_n(&mut a, p, 4);
    assert!(a.held().is_empty());
    settle(&e, &mut a);
    for sid in sids {
        assert_eq!(status_of(&a, &sid), Some(Outcome::Accepted));
    }
}
