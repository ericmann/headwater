// SPDX-License-Identifier: Apache-2.0

mod common;

use common::{MULTI_DOMAIN_SEEDS, SEEDS, TEST_STEPS, V2_SEEDS};
use hw_ledger::Canonical;
use hw_sim::{Params, RunResult, run};
use hw_types::config::Config;
use hw_types::records::Envelope;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Every seed of a list, run on a pool of threads, with the default fault rate.
fn run_all(seeds: &[u64], domains: usize) -> Vec<RunResult> {
    run_version(seeds, domains, 1)
}

fn run_version(seeds: &[u64], domains: usize, genesis_version: u8) -> Vec<RunResult> {
    let config = Config::default();
    let params = Params {
        steps: TEST_STEPS,
        parties: config.sim.parties as usize,
        fault_rate_ppm: config.sim.fault_rate_ppm,
        domains,
        genesis_version,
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
                        let Some(seed) = seeds.get(i) else { break };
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

fn assert_clean(r: &RunResult) {
    assert!(
        r.violations.is_empty(),
        "seed={} violated {:?}; replay: {}",
        r.seed,
        r.violations,
        hw_sim::cli::replay_command(r.seed, &r.params)
    );
}

#[test]
fn fixed_seed_list_holds_every_invariant() {
    for r in run_all(&SEEDS, 1) {
        assert_clean(&r);
        assert_eq!(r.intents.len() as u64, TEST_STEPS, "seed {}", r.seed);
    }
}

#[test]
fn the_seed_list_has_at_least_thirty_two_distinct_seeds() {
    let distinct: BTreeSet<u64> = SEEDS.iter().copied().collect();
    assert!(distinct.len() >= 32, "{} distinct seeds", distinct.len());
}

#[test]
fn multi_domain_seed_list_holds_every_invariant() {
    let domains = Config::default().sim.domains as usize;
    assert!(domains > 1);
    for r in run_all(&MULTI_DOMAIN_SEEDS, domains) {
        assert_clean(&r);
        assert_eq!(r.intents.len() as u64, TEST_STEPS, "seed {}", r.seed);
        assert_eq!(r.logs.len(), domains);
    }
}

#[test]
fn the_multi_domain_seed_list_has_at_least_thirty_two_distinct_seeds() {
    let distinct: BTreeSet<u64> = MULTI_DOMAIN_SEEDS.iter().copied().collect();
    assert!(distinct.len() >= 32, "{} distinct seeds", distinct.len());
    assert!(SEEDS.iter().all(|s| !distinct.contains(s)));
}

#[test]
fn v2_seed_list_holds_every_invariant() {
    let domains = Config::default().sim.domains as usize;
    let (one, many) = V2_SEEDS.split_at(V2_SEEDS.len() / 2);
    let mut retired = 0;
    for r in run_version(one, 1, 2)
        .into_iter()
        .chain(run_version(many, domains, 2))
    {
        assert_clean(&r);
        assert_eq!(r.intents.len() as u64, TEST_STEPS, "seed {}", r.seed);
        for log in &r.logs {
            assert_eq!(log.genesis.version(), 2, "seed {}", r.seed);
            retired += log
                .batches
                .iter()
                .flat_map(|b| &b.entries)
                .filter(|e| matches!(e.envelope, Envelope::QuantumDay(_)) && e.outcome == 0)
                .count();
        }
    }
    // The list is not vacuous for I14: algorithms were retired along the way.
    assert!(retired > 0);
}

#[test]
fn the_v2_seed_list_has_at_least_thirty_two_distinct_seeds() {
    let distinct: BTreeSet<u64> = V2_SEEDS.iter().copied().collect();
    assert!(distinct.len() >= 32, "{} distinct seeds", distinct.len());
    assert!(SEEDS.iter().all(|s| !distinct.contains(s)));
    assert!(MULTI_DOMAIN_SEEDS.iter().all(|s| !distinct.contains(s)));
}
