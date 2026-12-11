// SPDX-License-Identifier: Apache-2.0

//! The `hw-sim` command line: `run` replays or explores one seed, `soak` runs many.

use crate::faults::Fault;
use crate::invariants::is_command;
use crate::oracle::Expect;
use crate::runner::{Params, RunResult, Violation, run};
use clap::{Parser, Subcommand};
use hw_ledger::Applier;
use hw_types::config::Config;
use hw_types::records::Envelope;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Parser, Debug)]
#[command(name = "hw-sim", about = "Deterministic simulation of the ledger")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Run one seed and check every invariant.
    Run {
        #[arg(long)]
        seed: u64,
        /// Steps to take; default `sim.steps`.
        #[arg(long)]
        steps: Option<u64>,
        /// Participants; default `sim.parties`.
        #[arg(long)]
        parties: Option<usize>,
        /// Chance of each fault kind per step, in parts per million; default
        /// `sim.fault_rate_ppm`.
        #[arg(long)]
        fault_rate_ppm: Option<u32>,
        /// Domains in the world; default `sim.domains`.
        #[arg(long)]
        domains: Option<usize>,
        /// The genesis version of every domain.
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(1..=2))]
        genesis: u8,
    },
    /// Run many seeds on a pool of threads.
    Soak {
        /// How many seeds; default `sim.soak_seeds`.
        #[arg(long)]
        seeds: Option<u64>,
        /// The first seed.
        #[arg(long, default_value_t = 0)]
        from: u64,
    },
}

/// The command that replays `seed` with exactly these parameters.
pub fn replay_command(seed: u64, p: &Params) -> String {
    format!(
        "hw-sim run --seed {seed} --steps {} --parties {} --fault-rate-ppm {} --domains {} --genesis {}",
        p.steps, p.parties, p.fault_rate_ppm, p.domains, p.genesis_version
    )
}

/// One run in its own temporary directory, removed afterwards.
fn one_run(seed: u64, params: &Params, config: &Config, applier: Arc<dyn Applier>) -> RunResult {
    match tempfile::tempdir() {
        Ok(dir) => run(seed, params, config, applier, dir.path()),
        Err(e) => RunResult {
            seed,
            params: params.clone(),
            intents: Vec::new(),
            batches: Vec::new(),
            logs: Vec::new(),
            faults: Vec::new(),
            violations: vec![Violation {
                invariant: "setup".into(),
                step: None,
                height: None,
                detail: format!("no temporary directory: {e}"),
            }],
            genesis: None,
            resubmitted: std::collections::BTreeMap::new(),
            config: config.clone(),
        },
    }
}

/// The six fault kinds, in the order the summary prints them.
const KIND_NAMES: [&str; Fault::KINDS] = [
    "drop",
    "duplicate",
    "hold-late",
    "feed-delay",
    "restart-participant",
    "restart-sequencer",
];

/// What the faults of one or more runs did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FaultStats {
    pub seeds: u64,
    /// Seeds in which each kind fired at least once, in `KIND_NAMES` order.
    pub seeds_with: [u64; Fault::KINDS],
    /// Commands expected to succeed.
    pub expected: u64,
    /// Of those, the ones a fault was recorded against.
    pub hit: u64,
    /// Of the hit ones, accepted exactly once all the same.
    pub recovered: u64,
    /// Of the hit ones, never accepted: recorded as lost.
    pub lost: u64,
}

impl FaultStats {
    pub fn of(r: &RunResult) -> FaultStats {
        let mut stats = FaultStats {
            seeds: 1,
            ..FaultStats::default()
        };
        for (i, name) in KIND_NAMES.iter().enumerate() {
            stats.seeds_with[i] = u64::from(r.faults.iter().any(|f| f.kind == *name));
        }
        let mut accepted: BTreeMap<_, u64> = BTreeMap::new();
        for e in r.batches.iter().flat_map(|b| b.entries.iter()) {
            if let Envelope::Submission(s) = &e.envelope
                && e.outcome == 0
            {
                *accepted.entry(s.submission_id).or_insert(0) += 1;
            }
        }
        for intent in &r.intents {
            if intent.expect != Expect::Accepted || !is_command(intent.kind) {
                continue;
            }
            stats.expected += 1;
            if !r.faults.iter().any(|f| f.step_no == intent.step_no) {
                continue;
            }
            stats.hit += 1;
            let mut ids = Vec::new();
            for first in &intent.submissions {
                let mut at = *first;
                ids.push(at);
                while let Some(next) = r.resubmitted.get(&at) {
                    if ids.contains(next) {
                        break;
                    }
                    ids.push(*next);
                    at = *next;
                }
            }
            let n: u64 = ids
                .iter()
                .map(|id| accepted.get(id).copied().unwrap_or(0))
                .sum();
            if n == 0 {
                stats.lost += 1;
            } else {
                stats.recovered += 1;
            }
        }
        stats
    }

    pub fn add(&mut self, other: &FaultStats) {
        self.seeds += other.seeds;
        for i in 0..Fault::KINDS {
            self.seeds_with[i] += other.seeds_with[i];
        }
        self.expected += other.expected;
        self.hit += other.hit;
        self.recovered += other.recovered;
        self.lost += other.lost;
    }

    /// The two summary lines.
    pub fn lines(&self) -> Vec<String> {
        let kinds: Vec<String> = KIND_NAMES
            .iter()
            .zip(self.seeds_with)
            .map(|(name, n)| format!("{name} {n}/{}", self.seeds))
            .collect();
        vec![
            format!("faults: seeds with at least one: {}", kinds.join(", ")),
            format!(
                "commands: {} expected to succeed, {} hit by a fault, {} recovered, {} lost and recorded",
                self.expected, self.hit, self.recovered, self.lost
            ),
        ]
    }
}

fn describe(v: &Violation) -> String {
    let step = v.step.map_or("-".to_string(), |s| s.to_string());
    let height = v.height.map_or("-".to_string(), |h| h.to_string());
    format!(
        "invariant={} step={step} height={height}: {}",
        v.invariant, v.detail
    )
}

fn say(out: &mut dyn Write, line: &str) {
    // A closed pipe is the reader's business; the exit code still says what happened.
    let _ = writeln!(out, "{line}");
}

/// Run the command line with the configuration from the environment (`HW_SIM_*` and the
/// rest of `hw_sequencer::boot::load_config`). `args[0]` is the program name.
pub fn run_cli(args: &[String], applier: Arc<dyn Applier>, out: &mut dyn Write) -> i32 {
    match hw_sequencer::boot::load_config() {
        Ok(config) => run_cli_with(args, &config, applier, out),
        Err(e) => {
            say(out, &format!("hw-sim: configuration: {e}"));
            2
        }
    }
}

/// `run_cli` with the configuration given.
pub fn run_cli_with(
    args: &[String],
    config: &Config,
    applier: Arc<dyn Applier>,
    out: &mut dyn Write,
) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            say(out, &e.to_string());
            return e.exit_code();
        }
    };
    match cli.command {
        Command::Run {
            seed,
            steps,
            parties,
            fault_rate_ppm,
            domains,
            genesis,
        } => {
            let mut params = Params::from_config(config);
            if let Some(s) = steps {
                params.steps = s;
            }
            if let Some(p) = parties {
                params.parties = p;
            }
            if let Some(f) = fault_rate_ppm {
                params.fault_rate_ppm = f;
            }
            if let Some(d) = domains {
                params.domains = d;
            }
            params.genesis_version = genesis;
            run_one(seed, &params, config, applier, out)
        }
        Command::Soak { seeds, from } => {
            let n = seeds.unwrap_or(config.sim.soak_seeds);
            soak(n, from, config, applier, out)
        }
    }
}

fn run_one(
    seed: u64,
    params: &Params,
    config: &Config,
    applier: Arc<dyn Applier>,
    out: &mut dyn Write,
) -> i32 {
    let r = one_run(seed, params, config, applier);
    say(
        out,
        &format!(
            "hw-sim: seed={seed} steps={} parties={} fault_rate_ppm={} domains={} genesis={} batches={} faults={}",
            params.steps,
            params.parties,
            params.fault_rate_ppm,
            params.domains,
            params.genesis_version,
            r.batches.len(),
            r.faults.len()
        ),
    );
    match r.violations.first() {
        None => {
            say(out, "hw-sim: every invariant held");
            0
        }
        Some(v) => {
            say(out, &format!("violation: {}", describe(v)));
            say(out, &format!("seed={seed}"));
            say(out, &format!("replay: {}", replay_command(seed, params)));
            1
        }
    }
}

/// The parameters `soak` runs its `index`-th seed with: even indexes on one domain, odd
/// ones on `sim.domains`, so that half of a soak is multi-domain; and version-2 genesis
/// where `index / 2` is odd, so that half is version 2 and all four combinations run.
pub fn soak_params(index: u64, config: &Config) -> Params {
    let mut params = Params::from_config(config);
    if index.is_multiple_of(2) {
        params.domains = 1;
    }
    params.genesis_version = if (index / 2).is_multiple_of(2) { 1 } else { 2 };
    params
}

fn soak(n: u64, from: u64, config: &Config, applier: Arc<dyn Applier>, out: &mut dyn Write) -> i32 {
    let next = AtomicU64::new(0);
    let failures: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
    let totals: Mutex<FaultStats> = Mutex::new(FaultStats::default());
    let threads = std::thread::available_parallelism()
        .map(|p| p.get())
        .unwrap_or(1)
        .min(usize::try_from(n).unwrap_or(usize::MAX))
        .max(1);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= n {
                        break;
                    }
                    let seed = from.wrapping_add(i);
                    let params = soak_params(i, config);
                    let r = one_run(seed, &params, config, applier.clone());
                    if let Ok(mut t) = totals.lock() {
                        t.add(&FaultStats::of(&r));
                    }
                    if let Some(v) = r.violations.first()
                        && let Ok(mut f) = failures.lock()
                    {
                        f.push((
                            seed,
                            format!(
                                "seed={seed} {} replay: {}",
                                describe(v),
                                replay_command(seed, &params)
                            ),
                        ));
                    }
                }
            });
        }
    });
    let mut failed = failures.into_inner().unwrap_or_default();
    failed.sort_by_key(|(seed, _)| *seed);
    for (_, line) in &failed {
        say(out, line);
    }
    if let Ok(t) = totals.lock()
        && t.seeds > 0
    {
        for line in t.lines() {
            say(out, &line);
        }
    }
    let multi = n / 2;
    say(
        out,
        &format!(
            "domains: {} seeds on one domain, {multi} on {}",
            n - multi,
            config.sim.domains
        ),
    );
    let version_2 = (0..n)
        .filter(|i| soak_params(*i, config).genesis_version == 2)
        .count() as u64;
    say(
        out,
        &format!(
            "genesis: {} seeds at version 1, {version_2} at version 2",
            n - version_2
        ),
    );
    say(out, &format!("soak: {n} seeds, {} failed", failed.len()));
    i32::from(!failed.is_empty() || n == 0)
}
