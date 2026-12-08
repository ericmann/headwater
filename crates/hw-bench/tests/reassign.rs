// SPDX-License-Identifier: Apache-2.0

//! The reassignment measurement against the in-process network.

use hw_bench::model::Results;
use hw_bench::reassign::{ROUTE, ReassignRig, measure};
use hw_bench::run_reassign;
use hw_bench::sweeps;
use hw_cli::benchkeys::lookup;
use hw_cli::client::ParticipantApi;
use hw_cli::demo::env::Who;
use hw_cli::demo::net_env::{NetEnv, establish_links};
use hw_cli::demo::net_inproc::NetInProcEnv;
use hw_types::config::Config;
use std::time::{Duration, Instant};

/// Participant a follows `coop` and `main`; a pause optionally takes real time.
struct Local {
    env: NetInProcEnv,
    sleep: Duration,
}

impl ReassignRig for Local {
    fn participant(&mut self) -> &mut dyn ParticipantApi {
        self.env.participant(Who::A)
    }

    fn link(&mut self) -> Result<(), String> {
        establish_links(&mut self.env)
    }

    fn pause(&mut self) {
        std::thread::sleep(self.sleep);
        self.env.settle();
    }
}

fn rig(sleep: Duration) -> (Local, Config) {
    let settings = [("HW_ALGS_ROOT".to_string(), "ml-dsa-65".to_string())];
    let env = NetInProcEnv::new(&settings).unwrap();
    let config = env.config().clone();
    (Local { env, sleep }, config)
}

#[test]
fn reassign_measurement_reports_rate_p50_and_p99() {
    let (mut local, mut config) = rig(Duration::ZERO);
    // More than one window of moves.
    let count = sweeps::REASSIGN_IN_FLIGHT as u64 + 3;
    config.bench.reassign_count = count;
    let row = measure(&mut local, &config, count).unwrap();
    assert_eq!(row.route, ROUTE);
    assert_eq!(row.count, count);
    assert_eq!(row.batch_interval_ms, config.batch.interval_ms);
    assert!(row.round_trips_per_second > 0.0, "{row:?}");
    assert!(row.p50_ms > 0.0 && row.p99_ms >= row.p50_ms, "{row:?}");

    // As a results file: the three keys, and a quick run moves a share of the count.
    let (mut local, config) = rig(Duration::ZERO);
    let results = run_reassign(Results::default(), &config, true, &mut local).unwrap();
    let doc = serde_json::to_value(&results).unwrap();
    for value in ["round_trips_per_second", "p50_ms", "p99_ms"] {
        let key = format!("reassign.coop-main.{value}");
        assert!(
            lookup(&doc, &key).and_then(|v| v.as_f64()).is_some(),
            "{key}"
        );
    }
    assert_eq!(
        results.reassign.unwrap()[0].count,
        config.bench.reassign_count / sweeps::REASSIGN_QUICK_DIVISOR
    );
    assert!(measure(&mut local, &config, 0).is_err());
}

#[test]
fn latency_uses_the_wall_clock() {
    // The domains' record times are simulated and unrelated to one another; every pause
    // here takes real time, and at least one pause separates a request from its answer.
    let pause = Duration::from_millis(40);
    let (mut local, config) = rig(pause);
    let started = Instant::now();
    let row = measure(&mut local, &config, 2).unwrap();
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let pause_ms = pause.as_secs_f64() * 1000.0;
    assert!(row.p50_ms >= pause_ms, "{row:?}");
    assert!(row.p99_ms <= elapsed_ms, "{row:?} in {elapsed_ms} ms");
    assert!(
        row.round_trips_per_second <= 2.0 * 1000.0 / pause_ms,
        "{row:?}"
    );
}
