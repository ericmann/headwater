// SPDX-License-Identifier: Apache-2.0

mod common;

use common::{SEEDS, TEST_STEPS};
use hw_ledger::Canonical;
use hw_sim::{Params, RunResult, run};
use hw_types::config::Config;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Every fixed seed, run on a pool of threads, with the default fault rate.
fn run_all() -> Vec<RunResult> {
    let config = Config::default();
    let params = Params {
        steps: TEST_STEPS,
        parties: config.sim.parties as usize,
        fault_rate_ppm: config.sim.fault_rate_ppm,
        domains: 1,
    };
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map(|p| p.get())
        .unwrap_or(1);
    let mut results: Vec<RunResult> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        let Some(seed) = SEEDS.get(i) else { break };
                        let dir = tempfile::tempdir().unwrap();
                        mine.push(run(
                            *seed,
                            &params,
                            &config,
                            Arc::new(Canonical),
                            dir.path(),
                        ));
                    }
                    mine
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    results.sort_by_key(|r| r.seed);
    results
}

#[test]
fn fixed_seed_list_holds_every_invariant() {
    for r in run_all() {
        assert!(
            r.violations.is_empty(),
            "seed={} violated {:?}; replay: hw-sim run --seed {} --steps {} --parties {} --fault-rate-ppm {}",
            r.seed,
            r.violations,
            r.seed,
            r.params.steps,
            r.params.parties,
            r.params.fault_rate_ppm
        );
        assert_eq!(r.intents.len() as u64, TEST_STEPS, "seed {}", r.seed);
    }
}

#[test]
fn the_seed_list_has_at_least_thirty_two_distinct_seeds() {
    let distinct: BTreeSet<u64> = SEEDS.iter().copied().collect();
    assert!(distinct.len() >= 32, "{} distinct seeds", distinct.len());
}
