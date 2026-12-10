// SPDX-License-Identifier: Apache-2.0

//! Shared by the tests that run the fixed seed list. These are test-file constants, not
//! `Config` keys (SPEC 5).

/// The seeds `cargo test` runs: Fibonacci numbers, so that they are spread out and none is
/// a small round number a human would pick.
pub const SEEDS: [u64; 32] = [
    1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233, 377, 610, 987, 1_597, 2_584, 4_181, 6_765, 10_946,
    17_711, 28_657, 46_368, 75_025, 121_393, 196_418, 317_811, 514_229, 832_040, 1_346_269,
    2_178_309, 3_524_578,
];

/// The seeds run on `sim.domains` domains: primes, distinct from the list above.
#[allow(dead_code)]
pub const MULTI_DOMAIN_SEEDS: [u64; 32] = [
    101, 103, 107, 109, 113, 127, 131, 137, 139, 149, 151, 157, 163, 167, 173, 179, 181, 191, 193,
    197, 199, 211, 223, 227, 229, 239, 241, 251, 257, 263, 269, 271,
];

/// The seeds run on version-2 genesis: primes above the multi-domain list.
#[allow(dead_code)]
pub const V2_SEEDS: [u64; 32] = [
    277, 281, 283, 293, 307, 311, 313, 317, 331, 337, 347, 349, 353, 359, 367, 373, 379, 383, 389,
    397, 401, 409, 419, 421, 431, 433, 439, 443, 449, 457, 461, 463,
];

/// Steps per seed in the test profile.
pub const TEST_STEPS: u64 = 120;

use hw_ledger::Applier;
use hw_sim::{Params, RunResult, run};
use hw_types::config::Config;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Run `SEEDS`, in order, at `TEST_STEPS` and the default fault rate, on a pool of threads
/// with `applier` installed on the sequencer and every participant. With `stop_at_first`,
/// seeds after the first failing one are not started; every seed before it has finished, so
/// the lowest failing seed in the list is always among the results. Results are sorted by
/// seed.
#[allow(dead_code)]
pub fn run_seeds(applier: Arc<dyn Applier>, stop_at_first: bool) -> Vec<RunResult> {
    let config = Config::default();
    let params = Params {
        steps: TEST_STEPS,
        parties: config.sim.parties as usize,
        fault_rate_ppm: config.sim.fault_rate_ppm,
        domains: 1,
        genesis_version: 1,
    };
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let threads = std::thread::available_parallelism()
        .map(|p| p.get())
        .unwrap_or(1);
    let mut results: Vec<RunResult> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    while !(stop_at_first && stop.load(Ordering::SeqCst)) {
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        let Some(seed) = SEEDS.get(i) else { break };
                        let dir = tempfile::tempdir().unwrap();
                        let r = run(*seed, &params, &config, applier.clone(), dir.path());
                        if !r.violations.is_empty() {
                            stop.store(true, Ordering::SeqCst);
                        }
                        mine.push(r);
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

/// The lowest failing seed and the invariant that reported it.
#[allow(dead_code)]
pub fn first_failure(results: &[RunResult]) -> Option<(u64, String)> {
    results
        .iter()
        .find(|r| !r.violations.is_empty())
        .map(|r| (r.seed, r.violations[0].invariant.clone()))
}
