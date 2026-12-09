// SPDX-License-Identifier: Apache-2.0

use hw_bench::e2e::{
    BatchFeed, E2E_MODES, Participant, Rig, Timing, driver, mode_lane, run_e2e, run_lane_sweep,
};
use hw_cli::client::{
    ApiError, CommandRequest, ContractView, Health, LaneListing, LocalParticipant, ParticipantApi,
    SubmissionView,
};
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::random::os_random;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{InMemoryLink, LaneRequest, Participant as Node};
use hw_sequencer::{Clock, Sequencer, SystemClock, make_genesis};
use hw_types::batch::{Batch, Evidence};
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, ThreadId};
use std::time::Duration;

/// How often the in-process ticker orders a batch, in milliseconds.
const TICK_MS: u64 = 3;

struct MemoryFeed {
    seq: Arc<Mutex<Sequencer>>,
    /// Added to every poll that returns batches, as if publication were slow.
    delay: Duration,
}

impl BatchFeed for MemoryFeed {
    fn height(&mut self) -> Result<u64, String> {
        Ok(self.seq.lock().unwrap().height())
    }

    fn batches(&mut self, from: u64) -> Result<Vec<Batch>, String> {
        let found = self.seq.lock().unwrap().batches_from(from);
        if !found.is_empty() {
            std::thread::sleep(self.delay);
        }
        Ok(found)
    }
}

struct World {
    rig: Rig,
    stop: Arc<AtomicBool>,
    ticker: Option<JoinHandle<()>>,
}

impl Drop for World {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.ticker.take() {
            t.join().unwrap();
        }
    }
}

/// A quick configuration: ml-dsa-65 roots, unsealed submissions, short waits.
fn test_config() -> Config {
    let mut c = Config::default();
    c.algs.root = "ml-dsa-65".into();
    c.submit.sealed = false;
    c.submit.max_sequencing_ms = 200;
    c.batch.interval_ms = TICK_MS;
    c.lane.lanes_per_party = 2;
    c.bench.parties = 3;
    c.bench.warmup_secs = 0;
    c.bench.duration_secs = 1;
    c.bench.lane_sweep = vec![1, 2];
    c.bench.allow_classical_static = true;
    c
}

fn world(config: &Config, delay: Duration) -> World {
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(
        config,
        &attestor.public_key(),
        &seal_keys,
        vec![],
        SystemClock.now_micros(),
    );
    let seq = Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        Arc::new(SystemClock),
    )));
    let nodes: Vec<Arc<Mutex<Node>>> = (0..3)
        .map(|_| {
            Arc::new(Mutex::new(
                Node::new(
                    Box::new(InMemoryLink::new(seq.clone())),
                    config.clone(),
                    None,
                    Arc::new(SystemClock),
                    Box::new(|b: &mut [u8]| os_random(b)),
                )
                .unwrap(),
            ))
        })
        .collect();
    let stop = Arc::new(AtomicBool::new(false));
    let ticker = {
        let (seq, nodes, stop) = (seq.clone(), nodes.clone(), stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                seq.lock().unwrap().tick();
                for n in &nodes {
                    let _ = n.lock().unwrap().sync(0);
                }
                std::thread::sleep(Duration::from_millis(TICK_MS));
            }
        })
    };
    let participants: Vec<Participant> = nodes
        .iter()
        .map(|n| Box::new(LocalParticipant::new(n.clone())) as Participant)
        .collect();
    World {
        rig: Rig {
            participants,
            feed: Box::new(MemoryFeed { seq, delay }),
        },
        stop,
        ticker: Some(ticker),
    }
}

#[test]
fn e2e_reports_tps_and_latency_percentiles_for_four_modes() {
    let config = test_config();
    let mut w = world(&config, Duration::ZERO);
    let rows = run_e2e(&mut w.rig, &config, Timing::from_config(&config)).unwrap();
    let modes: Vec<&str> = rows.iter().map(|r| r.mode.as_str()).collect();
    assert_eq!(modes, E2E_MODES);
    for r in &rows {
        assert_eq!(r.parties, 3, "{}", r.mode);
        assert_eq!(r.duration_secs, 1);
        assert!(r.accepted > 0, "{}", r.mode);
        assert!(r.tps > 0.0, "{}", r.mode);
        assert!(r.p50_ms > 0.0 && r.p99_ms >= r.p50_ms, "{}", r.mode);
        // The rate is the accepted count over the measured window.
        assert!((r.tps - r.accepted as f64).abs() < 1e-9, "{}", r.mode);
    }
}

#[test]
fn lane_sweep_reports_one_row_per_lane_count_and_reanchors() {
    let mut config = test_config();
    // Lanes that wear out quickly, so the run re-anchors some.
    config.lane.max_uses = 25;
    let mut w = world(&config, Duration::ZERO);
    let rows = run_lane_sweep(&mut w.rig, &config, Timing::from_config(&config)).unwrap();
    let lanes: Vec<u64> = rows.iter().map(|r| r.lanes).collect();
    assert_eq!(lanes, vec![1, 2]);
    for r in &rows {
        assert_eq!(r.mode, "headwater-p256");
        assert!(r.tps_per_party > 0.0, "{} lanes", r.lanes);
    }
    assert!(
        rows.iter().map(|r| r.reanchors).sum::<u64>() > 0,
        "worn lanes are re-anchored: {rows:?}"
    );
}

#[test]
fn latency_is_measured_from_submit_to_batch_publication() {
    let config = test_config();
    let delay = Duration::from_millis(40);
    let mut w = world(&config, delay);
    let row = hw_bench::e2e::run_mode(
        &mut w.rig,
        &config,
        "headwater-p256",
        Timing::from_config(&config),
    )
    .unwrap();
    // Publication is stamped when the follower has the batch, so a slow feed shows up in
    // every latency.
    assert!(
        row.p50_ms >= delay.as_millis() as f64,
        "p50 {} ms is below the {} ms the feed adds",
        row.p50_ms,
        delay.as_millis()
    );
    assert!(row.p99_ms >= row.p50_ms);
}

/// What the generator asked of the participants during one mode.
#[derive(Default)]
struct Seen {
    parties: u64,
    /// `(lanes, algorithm, kind)` of every lane request.
    lane_requests: Vec<(u32, String, String)>,
    submitting_threads: BTreeSet<String>,
}

struct Counting {
    inner: Participant,
    seen: Arc<Mutex<Seen>>,
}

fn name_of(id: ThreadId) -> String {
    format!("{id:?}")
}

impl ParticipantApi for Counting {
    fn create_party(&mut self, label: &str) -> Result<PartyId, ApiError> {
        self.seen.lock().unwrap().parties += 1;
        self.inner.create_party(label)
    }

    fn create_lanes(
        &mut self,
        party: PartyId,
        req: &LaneRequest,
    ) -> Result<Vec<DelegationId>, ApiError> {
        self.seen.lock().unwrap().lane_requests.push((
            req.count,
            format!("{:?}", req.alg.unwrap()),
            format!("{:?}", req.kind.unwrap()),
        ));
        self.inner.create_lanes(party, req)
    }

    fn lanes(&mut self, party: PartyId) -> Result<LaneListing, ApiError> {
        self.inner.lanes(party)
    }

    fn submit_command(&mut self, req: &CommandRequest) -> Result<SubmissionId, ApiError> {
        self.seen
            .lock()
            .unwrap()
            .submitting_threads
            .insert(name_of(std::thread::current().id()));
        self.inner.submit_command(req)
    }

    fn authorize(
        &mut self,
        party: PartyId,
        submission_id: SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Result<Authorization, ApiError> {
        self.inner
            .authorize(party, submission_id, max_sequencing_time, command)
    }

    fn submission(&mut self, id: SubmissionId) -> Result<SubmissionView, ApiError> {
        self.inner.submission(id)
    }

    fn contracts(
        &mut self,
        template: Option<&str>,
        party: Option<PartyId>,
    ) -> Result<Vec<ContractView>, ApiError> {
        self.inner.contracts(template, party)
    }

    fn evidence(&mut self, id: SubmissionId) -> Result<Option<Evidence>, ApiError> {
        self.inner.evidence(id)
    }

    fn revoke(&mut self, party: PartyId, delegation: DelegationId) -> Result<(), ApiError> {
        self.inner.revoke(party, delegation)
    }

    fn health(&mut self) -> Result<Health, ApiError> {
        self.inner.health()
    }

    fn held(&mut self) -> Result<Vec<Vec<u8>>, ApiError> {
        self.inner.held()
    }
}

#[test]
fn every_e2e_mode_records_equal_driver_parameters() {
    let config = test_config();
    let mut w = world(&config, Duration::ZERO);
    let rows = run_e2e(&mut w.rig, &config, Timing::from_config(&config)).unwrap();
    assert_eq!(rows.len(), E2E_MODES.len());
    let first = rows[0].driver.clone().expect("a driver record");
    assert_eq!(first, driver(&config, 3, config.lane.lanes_per_party));
    assert_eq!(first.client_tasks, 3);
    assert_eq!(first.lanes_per_party, 2);
    assert_eq!(
        first.in_flight_per_party,
        2 * u64::from(config.lane.pipeline_depth)
    );
    for r in &rows {
        assert_eq!(r.driver.as_ref(), Some(&first), "{}", r.mode);
    }
}

#[test]
fn every_e2e_mode_runs_through_the_one_driver() {
    let config = test_config();
    for mode in E2E_MODES {
        let mut w = world(&config, Duration::ZERO);
        let seen = Arc::new(Mutex::new(Seen::default()));
        let participants = std::mem::take(&mut w.rig.participants);
        w.rig.participants = participants
            .into_iter()
            .map(|inner| {
                Box::new(Counting {
                    inner,
                    seen: seen.clone(),
                }) as Participant
            })
            .collect();
        let row = hw_bench::e2e::run_mode(&mut w.rig, &config, mode, Timing::from_config(&config))
            .unwrap();
        // What the participants saw is what the row says drove them.
        let recorded = row.driver.expect("a driver record");
        let seen = seen.lock().unwrap();
        let lane = mode_lane(mode).unwrap();
        assert_eq!(seen.parties, recorded.parties, "{mode}");
        assert_eq!(
            seen.submitting_threads.len() as u64,
            recorded.client_tasks,
            "{mode}"
        );
        for (count, alg, kind) in &seen.lane_requests {
            assert_eq!(u64::from(*count), recorded.lanes_per_party, "{mode}");
            assert_eq!(alg, &format!("{:?}", lane.alg), "{mode}");
            assert_eq!(kind, &format!("{:?}", lane.kind), "{mode}");
        }
        assert_eq!(seen.lane_requests.len() as u64, recorded.parties, "{mode}");
    }
}
