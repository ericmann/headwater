// SPDX-License-Identifier: Apache-2.0

use hw_ledger::Applier;
use hw_ledger::Canonical;
use hw_ledger::state::State;
use hw_sim::cli::run_cli_with;
use hw_types::config::Config;
use hw_types::records::Envelope;
use hw_types::reject::Outcome;
use std::sync::Arc;

/// A ledger that reports a digest which is not the digest of its store.
struct SkewedDigest;

impl Applier for SkewedDigest {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        Canonical.apply(state, t, e)
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        let mut d = Canonical.state_digest(state);
        d[0] ^= 1;
        d
    }
}

fn small() -> Config {
    let mut c = Config::default();
    c.sim.steps = 12;
    c.sim.parties = 3;
    c.sim.fault_rate_ppm = 0;
    c.sim.soak_seeds = 2;
    c
}

fn args(a: &[&str]) -> Vec<String> {
    std::iter::once("hw-sim")
        .chain(a.iter().copied())
        .map(String::from)
        .collect()
}

fn cli(a: &[&str], config: &Config, applier: Arc<dyn Applier>) -> (i32, String) {
    let mut out = Vec::new();
    let code = run_cli_with(&args(a), config, applier, &mut out);
    (code, String::from_utf8(out).unwrap())
}

#[test]
fn run_prints_the_seed_and_the_replay_command_on_a_violation() {
    let (code, text) = cli(&["run", "--seed", "41"], &small(), Arc::new(SkewedDigest));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("violation: invariant=I1"), "{text}");
    assert!(text.contains("seed=41"), "{text}");
    assert!(
        text.contains("hw-sim run --seed 41 --steps 12 --parties 3 --fault-rate-ppm 0"),
        "{text}"
    );
}

#[test]
fn run_exits_zero_on_a_clean_seed() {
    let (code, text) = cli(&["run", "--seed", "41"], &small(), Arc::new(Canonical));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("seed=41 steps=12 parties=3"), "{text}");
    assert!(text.contains("every invariant held"), "{text}");
    assert!(!text.contains("violation"), "{text}");
}

#[test]
fn soak_with_zero_seeds_exits_nonzero() {
    let (code, text) = cli(&["soak", "--seeds", "0"], &small(), Arc::new(Canonical));
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("soak: 0 seeds, 0 failed"), "{text}");
}

#[test]
fn soak_reports_each_failing_seed() {
    let (code, text) = cli(
        &["soak", "--seeds", "3", "--from", "10"],
        &small(),
        Arc::new(SkewedDigest),
    );
    assert_eq!(code, 1, "{text}");
    for seed in [10, 11, 12] {
        assert!(
            text.lines()
                .any(|l| l.starts_with(&format!("seed={seed} invariant=I1"))),
            "{text}"
        );
    }
    assert_eq!(text.lines().last().unwrap(), "soak: 3 seeds, 3 failed");
    // A clean ledger passes the same seeds, and the default count comes from the config.
    let (code, text) = cli(&["soak", "--from", "10"], &small(), Arc::new(Canonical));
    assert_eq!(code, 0, "{text}");
    assert_eq!(text.lines().last().unwrap(), "soak: 2 seeds, 0 failed");
}

#[test]
fn flags_override_config_values() {
    let (code, text) = cli(
        &[
            "run",
            "--seed",
            "5",
            "--steps",
            "7",
            "--parties",
            "2",
            "--fault-rate-ppm",
            "1000",
        ],
        &small(),
        Arc::new(Canonical),
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("steps=7 parties=2 fault_rate_ppm=1000"),
        "{text}"
    );
    // The binary reads HW_SIM_* from the environment, and a flag still wins over it.
    let exe = env!("CARGO_BIN_EXE_hw-sim");
    let from_env = std::process::Command::new(exe)
        .args(["run", "--seed", "5"])
        .env("HW_SIM_STEPS", "9")
        .env("HW_SIM_PARTIES", "3")
        .env("HW_SIM_FAULT_RATE_PPM", "0")
        .output()
        .unwrap();
    let text = String::from_utf8(from_env.stdout).unwrap();
    assert!(from_env.status.success(), "{text}");
    assert!(
        text.contains("steps=9 parties=3 fault_rate_ppm=0"),
        "{text}"
    );
    let flag_wins = std::process::Command::new(exe)
        .args(["run", "--seed", "5", "--steps", "4"])
        .env("HW_SIM_STEPS", "9")
        .env("HW_SIM_PARTIES", "3")
        .env("HW_SIM_FAULT_RATE_PPM", "0")
        .output()
        .unwrap();
    let text = String::from_utf8(flag_wins.stdout).unwrap();
    assert!(text.contains("steps=4 parties=3"), "{text}");
}

#[test]
fn soak_summarises_what_the_faults_did() {
    let mut config = small();
    config.sim.steps = 60;
    config.sim.fault_rate_ppm = 200_000;
    let (code, text) = cli(&["soak", "--seeds", "3"], &config, Arc::new(Canonical));
    assert_eq!(code, 0, "{text}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(*lines.last().unwrap(), "soak: 3 seeds, 0 failed");
    let kinds = lines
        .iter()
        .find(|l| l.starts_with("faults: seeds with at least one: drop "))
        .unwrap_or_else(|| panic!("{text}"));
    for kind in [
        "duplicate ",
        "hold-late ",
        "feed-delay ",
        "restart-participant ",
        "restart-sequencer ",
    ] {
        assert!(kinds.contains(kind), "{kinds}");
    }
    assert!(kinds.ends_with("/3"), "{kinds}");
    // "commands: E expected to succeed, H hit by a fault, R recovered, L lost and recorded"
    let commands = lines
        .iter()
        .find(|l| l.starts_with("commands: "))
        .unwrap_or_else(|| panic!("{text}"));
    let n: Vec<u64> = commands
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|p| p.parse().ok())
        .collect();
    assert_eq!(n.len(), 4, "{commands}");
    assert!(n[0] > 0 && n[1] > 0, "{commands}");
    assert!(n[0] >= n[1] && n[1] == n[2] + n[3], "{commands}");
}

#[test]
fn soak_runs_half_its_seeds_multi_domain() {
    let config = small();
    let (code, text) = cli(
        &["soak", "--seeds", "5", "--from", "7"],
        &config,
        Arc::new(Canonical),
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.lines()
            .any(|l| l == "domains: 3 seeds on one domain, 2 on 3"),
        "{text}"
    );
    // The parameters go by position in the soak, whatever the first seed is, and a
    // failing multi-domain seed says so in its replay command.
    for (index, domains) in [(0, 1), (1, 3), (2, 1), (3, 3)] {
        assert_eq!(
            hw_sim::cli::soak_params(index, &config).domains,
            domains,
            "{index}"
        );
    }
    let (_, text) = cli(
        &["soak", "--seeds", "2", "--from", "10"],
        &config,
        Arc::new(SkewedDigest),
    );
    assert!(text.contains("--seed 10 --steps 12 --parties 3 --fault-rate-ppm 0 --domains 1"));
    assert!(text.contains("--seed 11 --steps 12 --parties 3 --fault-rate-ppm 0 --domains 3"));
}

#[test]
fn soak_runs_every_combination_of_domains_and_version() {
    let config = small();
    let combos: Vec<(usize, u8)> = (0..4)
        .map(|i| {
            let p = hw_sim::cli::soak_params(i, &config);
            (p.domains, p.genesis_version)
        })
        .collect();
    assert_eq!(combos, [(1, 1), (3, 1), (1, 2), (3, 2)]);
    // The combinations repeat with period four, whatever the first seed is.
    for i in 0..4 {
        let (a, b) = (
            hw_sim::cli::soak_params(i, &config),
            hw_sim::cli::soak_params(i + 4, &config),
        );
        assert_eq!(a, b);
    }
    let (code, text) = cli(
        &["soak", "--seeds", "7", "--from", "10"],
        &config,
        Arc::new(Canonical),
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.lines()
            .any(|l| l == "genesis: 4 seeds at version 1, 3 at version 2"),
        "{text}"
    );
    let (_, text) = cli(
        &["soak", "--seeds", "4", "--from", "10"],
        &config,
        Arc::new(SkewedDigest),
    );
    assert!(
        text.contains(
            "--seed 12 --steps 12 --parties 3 --fault-rate-ppm 0 --domains 1 --genesis 2"
        )
    );
    assert!(
        text.contains(
            "--seed 13 --steps 12 --parties 3 --fault-rate-ppm 0 --domains 3 --genesis 2"
        )
    );
    // `run` takes the version too, and refuses any other.
    let (code, text) = cli(
        &["run", "--seed", "5", "--genesis", "2"],
        &config,
        Arc::new(Canonical),
    );
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("domains=3 genesis=2"), "{text}");
    let (code, text) = cli(
        &["run", "--seed", "5", "--genesis", "3"],
        &config,
        Arc::new(Canonical),
    );
    assert_ne!(code, 0, "{text}");
}
