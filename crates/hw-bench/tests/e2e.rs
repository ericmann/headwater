// SPDX-License-Identifier: Apache-2.0

use hw_bench::e2e::{BatchFeed, E2E_MODES, Participant, Rig, Timing, run_e2e, run_lane_sweep};
use hw_cli::client::LocalParticipant;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::random::os_random;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{InMemoryLink, Participant as Node};
use hw_sequencer::{Clock, Sequencer, SystemClock, make_genesis};
use hw_types::batch::Batch;
use hw_types::config::Config;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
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
