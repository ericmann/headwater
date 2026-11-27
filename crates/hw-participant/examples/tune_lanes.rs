// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Tuning sweep for `lane.lanes_per_party`, `lane.max_uses`, `lane.ttl_secs` and
//! `submit.max_sequencing_ms` (P2-11). Everything runs in process against an
//! in-memory sequencer. The sweep values below are the only place they appear.
//!
//! `cargo run --release -p hw-participant --example tune_lanes`

use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::random::os_random;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::Attestor;
use hw_participant::{InMemoryLink, LaneRequest, Participant, SubmitError};
use hw_sequencer::{Sequencer, SystemClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::ids::PartyId;
use hw_types::records::{Command, Envelope, Scope};
use hw_types::reject::{Outcome, Reject};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LANES_PER_PARTY: [u32; 4] = [1, 2, 4, 8];
const LANE_CREATES: u64 = 2_000;
const MAX_USES: [u64; 3] = [100, 1_000, 10_000];
const MAX_USES_CREATES: u64 = 5_000;
const TTL_SECS: [u64; 4] = [60, 600, 3_600, 86_400];
const MAX_SEQUENCING_MS: [u64; 3] = [500, 2_000, 8_000];
const WINDOW_CREATES: u64 = 2_000;
/// One pause in ordering during the window sweep, in milliseconds.
const STALL_MS: u64 = 1_000;
const SIGN_SAMPLES: u32 = 3;

struct Rig {
    seq: Arc<Mutex<Sequencer>>,
    node: Participant,
}

fn rig(mut config: Config, root: AlgId) -> Rig {
    config.algs.root = root.name().to_string();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], 1);
    let clock = Arc::new(SystemClock);
    let seq = Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        clock.clone(),
    )));
    let node = Participant::new(
        Box::new(InMemoryLink::new(seq.clone())),
        config,
        None,
        clock,
        Box::new(|b: &mut [u8]| os_random(b)),
    )
    .expect("participant");
    Rig { seq, node }
}

impl Rig {
    fn order_and_sync(&mut self) {
        if let Ok(mut s) = self.seq.lock() {
            s.tick();
        }
        self.node.sync(0).expect("sync");
    }

    /// A party with the configured number of lanes, accepted.
    fn party(&mut self, lanes: u32) -> PartyId {
        let p = self.node.create_party("tune").expect("party");
        self.node
            .create_lanes(
                p,
                LaneRequest {
                    count: lanes,
                    ..LaneRequest::default()
                },
            )
            .expect("lanes");
        self.order_and_sync();
        p
    }
}

fn iou(p: PartyId, n: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: p,
            owner: p,
            amount: n,
        }
        .to_bytes(),
    }
}

/// Send `n` creates as fast as the pipeline allows; ordering happens when it is full.
fn send_all(r: &mut Rig, p: PartyId, n: u64) {
    let mut sent = 0;
    while sent < n {
        match r
            .node
            .submit_command(p, iou(p, sent + 1), vec![], None, None)
        {
            Ok(_) => sent += 1,
            Err(SubmitError::Busy) => r.order_and_sync(),
            Err(e) => panic!("{e}"),
        }
    }
    for _ in 0..4 {
        r.order_and_sync();
    }
}

/// Mean time of one root signature, in seconds, and the size of a delegation signed
/// with that root.
fn root_sign_cost(alg: AlgId) -> (f64, usize, usize) {
    let scheme = root_scheme(alg).expect("root scheme");
    let keys = scheme
        .keygen(&vec![9; scheme.seed_len()])
        .expect("root keys");
    let started = Instant::now();
    for _ in 0..SIGN_SAMPLES {
        scheme.sign(&keys.sk, &[1; 32]).expect("sign");
    }
    let per_sign = started.elapsed().as_secs_f64() / f64::from(SIGN_SAMPLES);
    let d = hw_ledger::build::new_delegation(
        scheme,
        &keys,
        hw_ledger::build::DelegationParams {
            party: PartyId([1; 32]),
            domain: hw_types::ids::DomainId([2; 32]),
            kind: hw_types::records::DelegationKind::Chain {
                alg: AlgId::P256.to_u8(),
                c1: [3; 32],
            },
            scope: Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: 1,
            max_uses: 1,
            supersedes: None,
            nonce: [4; 16],
        },
    );
    (per_sign, d.root_sig.len(), to_bytes(&d).len())
}

fn accepted(r: &Rig, p: PartyId) -> usize {
    r.node.contracts(Some("Iou"), Some(p)).len()
}

fn lanes_per_party() {
    for lanes in LANES_PER_PARTY {
        let mut config = Config::default();
        config.lane.lanes_per_party = lanes;
        let mut r = rig(config, AlgId::MlDsa65);
        let p = r.party(lanes);
        let started = Instant::now();
        send_all(&mut r, p, LANE_CREATES);
        let secs = started.elapsed().as_secs_f64();
        let info = r.node.lanes(&p);
        let used = info.lanes.iter().filter(|l| l.uses > 0).count();
        let ok = accepted(&r, p);
        println!(
            "lanes_per_party={lanes} creates={LANE_CREATES} accepted={ok} lanes_used={used} \
             root_signatures={} secs={secs:.3} accepted_per_sec={:.0}",
            info.root_signatures,
            ok as f64 / secs
        );
    }
}

fn max_uses() {
    for alg in [AlgId::MlDsa65, AlgId::SlhDsaSha2_128s] {
        let (per_sign, _, _) = root_sign_cost(alg);
        for uses in MAX_USES {
            let mut config = Config::default();
            config.lane.max_uses = uses;
            let mut r = rig(config, alg);
            let p = r.party(Config::default().lane.lanes_per_party);
            let started = Instant::now();
            send_all(&mut r, p, MAX_USES_CREATES);
            let wall = started.elapsed().as_secs_f64();
            let info = r.node.lanes(&p);
            let signing = info.reanchors as f64 * per_sign;
            println!(
                "root={} max_uses={uses} creates={MAX_USES_CREATES} accepted={} reanchors={} \
                 root_sign_secs_per_sig={per_sign:.4} root_sign_secs_spent={signing:.3} \
                 wall_secs={wall:.3} root_share_of_wall={:.1}%",
                alg.name(),
                accepted(&r, p),
                info.reanchors,
                100.0 * signing / wall
            );
        }
    }
}

fn ttl() {
    let lanes = Config::default().lane.lanes_per_party;
    for alg in [AlgId::MlDsa65, AlgId::SlhDsaSha2_128s] {
        let (per_sign, sig_bytes, delegation_bytes) = root_sign_cost(alg);
        for ttl in TTL_SECS {
            let per_hour = 3_600.0 / ttl as f64 * f64::from(lanes);
            println!(
                "root={} ttl_secs={ttl} reanchor_sign_secs={per_sign:.4} root_sig_bytes={sig_bytes} \
                 delegation_bytes={delegation_bytes} reanchors_per_hour_per_party={per_hour:.1} \
                 root_sign_secs_per_hour={:.3} delegation_bytes_per_hour={:.0}",
                alg.name(),
                per_hour * per_sign,
                per_hour * delegation_bytes as f64
            );
        }
    }
}

fn sequencing_window() {
    for stall in [false, true] {
        for window in MAX_SEQUENCING_MS {
            let mut config = Config::default();
            config.submit.max_sequencing_ms = window;
            let interval = Duration::from_millis(config.batch.interval_ms);
            let mut r = rig(config, AlgId::MlDsa65);
            let p = r.party(Config::default().lane.lanes_per_party);
            let mut sent = 0;
            let mut stalled = !stall;
            while sent < WINDOW_CREATES {
                match r
                    .node
                    .submit_command(p, iou(p, sent + 1), vec![], None, None)
                {
                    Ok(_) => sent += 1,
                    Err(SubmitError::Busy) => {
                        // The batch timer: one batch per interval; one pause in ordering.
                        std::thread::sleep(interval);
                        if !stalled && sent > WINDOW_CREATES / 2 {
                            std::thread::sleep(Duration::from_millis(STALL_MS));
                            stalled = true;
                        }
                        r.order_and_sync();
                    }
                    Err(e) => panic!("{e}"),
                }
            }
            for _ in 0..8 {
                std::thread::sleep(interval);
                r.order_and_sync();
            }
            let info = r.node.lanes(&p);
            let too_late = count_outcome(&r, Outcome::Rejected(Reject::MaxSequencingTime));
            println!(
                "max_sequencing_ms={window} stall_ms={} creates={WINDOW_CREATES} accepted={} \
                 holder_rule_reanchors={} rejected_max_sequencing_time={too_late}",
                if stall { STALL_MS } else { 0 },
                accepted(&r, p),
                info.reanchors,
            );
        }
    }
}

/// How many sequenced submissions ended with `outcome`.
fn count_outcome(r: &Rig, outcome: Outcome) -> usize {
    let Ok(seq) = r.seq.lock() else { return 0 };
    seq.batches_from(1)
        .iter()
        .flat_map(|b| b.entries.iter())
        .filter(|e| matches!(e.envelope, Envelope::Submission(_)) && e.outcome == outcome.to_u8())
        .count()
}

fn main() {
    lanes_per_party();
    max_uses();
    ttl();
    sequencing_window();
}
