// SPDX-License-Identifier: Apache-2.0

//! Domain scaling against domains in this process.

use hw_bench::domain_scaling::{MODE, SHARED_CORES, service_urls};
use hw_bench::e2e::{BatchFeed, Participant, Rig, driver};
use hw_bench::model::Results;
use hw_bench::report::render;
use hw_bench::run_domain_scaling;
use hw_cli::benchkeys::lookup;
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

/// How often an in-process ticker orders a batch, in milliseconds.
const TICK_MS: u64 = 3;

struct MemoryFeed(Arc<Mutex<Sequencer>>);

impl BatchFeed for MemoryFeed {
    fn height(&mut self) -> Result<u64, String> {
        Ok(self.0.lock().unwrap().height())
    }

    fn batches(&mut self, from: u64) -> Result<Vec<Batch>, String> {
        Ok(self.0.lock().unwrap().batches_from(from))
    }
}

struct Ticker(Arc<AtomicBool>, Option<JoinHandle<()>>);

impl Drop for Ticker {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
        if let Some(t) = self.1.take() {
            t.join().unwrap();
        }
    }
}

fn config() -> Config {
    let mut c = Config::default();
    c.algs.root = "ml-dsa-65".into();
    c.submit.sealed = false;
    c.submit.max_sequencing_ms = 200;
    c.batch.interval_ms = TICK_MS;
    c.lane.lanes_per_party = 2;
    c.bench.parties = 3;
    c.bench.warmup_secs = 0;
    c.bench.duration_secs = 1;
    c
}

/// One domain: its own sequencer and three participants.
fn domain(config: &Config, seed: u8) -> (Rig, Ticker) {
    let attestor = MlDsa65Attestor::from_seed(&[seed; 32]);
    let seal_keys = seal().keygen(&[seed; 96]);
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
        Box::new(MlDsa65Attestor::from_seed(&[seed; 32])),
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
    let thread = {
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
    let participants = nodes
        .iter()
        .map(|n| Box::new(LocalParticipant::new(n.clone())) as Participant)
        .collect();
    (
        Rig {
            participants,
            feed: Box::new(MemoryFeed(seq)),
        },
        Ticker(stop, Some(thread)),
    )
}

/// The results of a sweep over `config.bench.domain_sweep`, as `bench.sh` drives it.
fn sweep(config: &Config) -> Results {
    let mut results = Results::default();
    for count in config.bench.domain_sweep.clone() {
        let (mut rigs, tickers): (Vec<Rig>, Vec<Ticker>) =
            (1..=count).map(|i| domain(config, i as u8)).unzip();
        results = run_domain_scaling(results, config, true, &mut rigs).unwrap();
        drop(tickers);
    }
    results
}

#[test]
fn one_row_per_domain_count_in_the_sweep() {
    let mut config = config();
    config.bench.domain_sweep = vec![2, 1];
    let results = sweep(&config);
    let rows = results.domains.clone().unwrap();
    assert_eq!(rows.iter().map(|r| r.domains).collect::<Vec<_>>(), [1, 2]);
    let doc = serde_json::to_value(&results).unwrap();
    for row in &rows {
        assert_eq!(row.per_domain_tps.len() as u64, row.domains);
        assert!(row.per_domain_tps.iter().all(|t| *t > 0.0), "{row:?}");
        assert!((row.tps - row.per_domain_tps.iter().sum::<f64>()).abs() < 1e-9);
        // A one-second window: the rate is the accepted count.
        assert!((row.tps - row.accepted as f64).abs() < 1e-9, "{row:?}");
        let key = format!("domains.{}.tps", row.domains);
        assert_eq!(lookup(&doc, &key).and_then(|v| v.as_f64()), Some(row.tps));
    }
    // Measuring a count again replaces its row.
    let (mut rigs, _tickers): (Vec<Rig>, Vec<Ticker>) = [domain(&config, 9)].into_iter().unzip();
    let again = run_domain_scaling(results, &config, true, &mut rigs).unwrap();
    assert_eq!(again.domains.unwrap().len(), 2);
}

#[test]
fn rows_use_the_shared_driver_parameters() {
    let mut config = config();
    config.bench.domain_sweep = vec![1, 2];
    for row in sweep(&config).domains.unwrap() {
        assert_eq!(row.mode, MODE);
        assert_eq!(row.mode, "headwater-p256");
        // What measurement 4 runs with, for each domain, whatever the count.
        assert_eq!(row.driver, driver(&config, 3, config.lane.lanes_per_party));
        assert_eq!(row.duration_secs, config.bench.duration_secs);
    }
    // Every domain of the compose file has a sequencer and participants of its own.
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../deploy/compose.bench.yaml"
    ))
    .unwrap();
    for index in 2..=3 {
        let (sequencer, participants) = service_urls(index);
        for url in participants.iter().chain([&sequencer]) {
            let service = url.trim_start_matches("http://").split(':').next().unwrap();
            assert!(text.contains(&format!("  {service}:\n")), "{service}");
        }
    }
    assert_eq!(service_urls(1).0, "http://sequencer:7000");
}

#[test]
fn table_states_the_cores_and_the_shared_core_caveat() {
    let mut config = config();
    config.bench.domain_sweep = vec![2];
    let mut results = sweep(&config);
    results.machine.cores = 12;
    let report = render(&results);
    let start = report.find("## Domain scaling").unwrap();
    let body = &report[start..];
    let body = &body[..body[1..].find("\n## ").map_or(body.len(), |i| i + 1)];
    assert!(body.contains("12 cores"), "{body}");
    assert!(body.contains(SHARED_CORES), "{body}");
    assert!(body.contains("share its cores") && body.contains("not a prediction"));
    assert!(body.contains("cores of the host"));
    assert!(
        body.lines()
            .any(|l| l.starts_with("| 2 |") && l.contains("| 12 |"))
    );
}
