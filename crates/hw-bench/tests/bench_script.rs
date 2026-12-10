// SPDX-License-Identifier: Apache-2.0

//! `scripts/bench.sh` against a fake `docker`: no real containers are started.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A throwaway checkout (script and compose files) and a fake `docker` first on `PATH`.
struct Checkout {
    dir: tempfile::TempDir,
    bin: tempfile::TempDir,
    log: PathBuf,
}

fn checkout() -> Checkout {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::create_dir_all(root.join("deploy")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/bench.sh"),
        root.join("scripts/bench.sh"),
    )
    .unwrap();
    std::fs::write(root.join("deploy/compose.yaml"), "services: {}\n").unwrap();
    std::fs::write(root.join("deploy/compose.bench.yaml"), "services: {}\n").unwrap();
    let bin = tempfile::tempdir().unwrap();
    let fake = bin.path().join("docker");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-docker.sh"),
        &fake,
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let log = root.join("docker.log");
    Checkout { dir, bin, log }
}

impl Checkout {
    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let mut cmd = Command::new("bash");
        cmd.arg(self.root().join("scripts/bench.sh"))
            .args(args)
            .env("PATH", path)
            .env("FAKE_DOCKER_LOG", &self.log)
            .env_remove("HW_SEQ_PORT")
            .env_remove("HW_PA_PORT")
            .env_remove("HW_BENCH_DURATION_SECS")
            .env_remove("HW_BENCH_WARMUP_SECS")
            .env_remove("HW_BENCH_LANE_SWEEP");
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.output().unwrap()
    }

    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Logged calls that ran this `hw-bench` step.
    fn step_calls(&self, step: &str) -> Vec<String> {
        self.log()
            .into_iter()
            .filter(|l| {
                let words: Vec<&str> = l.split_whitespace().collect();
                words.windows(2).any(|w| w[0] == "hw-bench" && w[1] == step)
            })
            .collect()
    }
}

#[test]
fn script_starts_with_strict_mode() {
    let text = std::fs::read_to_string(repo_root().join("scripts/bench.sh")).unwrap();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("#!/usr/bin/env bash"));
    let first_command = lines
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .unwrap();
    assert_eq!(first_command, "set -euo pipefail");
}

#[test]
fn exits_nonzero_when_a_step_fails_and_still_cleans_up() {
    let c = checkout();
    let out = c.run(&["--quick"], &[("FAKE_FAIL_STEP", "e2e")]);
    assert!(!out.status.success());
    assert_eq!(
        out.status.code(),
        Some(3),
        "the failing step's status is the script's"
    );
    assert!(!c.step_calls("static").is_empty());
    assert!(!c.step_calls("inprocess").is_empty());
    assert!(!c.step_calls("e2e").is_empty());
    assert!(
        c.step_calls("report").is_empty(),
        "nothing runs after the failure"
    );
    let log = c.log();
    assert!(
        log.last().unwrap().contains(" down -v"),
        "the topology is torn down last: {log:?}"
    );
    // A failed build or start also fails the script; a failed start still tears down.
    let c = checkout();
    assert!(
        !c.run(&["--quick"], &[("FAKE_BUILD_STATUS", "1")])
            .status
            .success()
    );
    assert!(c.step_calls("static").is_empty());
    let c = checkout();
    assert!(
        !c.run(&["--quick"], &[("FAKE_UP_STATUS", "1")])
            .status
            .success()
    );
    assert!(c.log().last().unwrap().contains(" down -v"));
}

#[test]
fn quick_mode_does_not_write_docs_bench_results() {
    let c = checkout();
    let out = c.run(&["--quick"], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let root = c.root();
    assert!(!root.join("docs/bench/RESULTS.md").exists());
    assert!(root.join("out/bench/quick/RESULTS.md").exists());
    // Every step got --quick and the short settings were exported.
    // The end-to-end step is one call per mode of each profile and one for the lane sweep.
    for (step, count) in [("static", 1), ("inprocess", 1), ("e2e", 7)] {
        let calls = c.step_calls(step);
        assert_eq!(calls.len(), count, "{step}");
        for call in calls {
            assert!(call.contains("--quick"), "{call}");
            assert!(call.contains("out/bench/quick:"), "{call}");
        }
    }
    // A full run publishes the report.
    let full = checkout();
    let out = full.run(&[], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(full.root().join("docs/bench/RESULTS.md").exists());
    assert!(full.step_calls("e2e")[0].contains("out/bench:"));
    assert!(!full.step_calls("e2e")[0].contains("--quick"));
}

#[test]
fn project_name_has_bench_suffix() {
    let c = checkout();
    assert!(c.run(&["--quick"], &[]).status.success());
    // `docker version` (for the machine description) is not a compose call and has no project.
    let log: Vec<String> = c
        .log()
        .into_iter()
        .filter(|l| !l.starts_with("docker version"))
        .collect();
    assert!(!log.is_empty());
    assert!(c.log().iter().any(|l| l.starts_with("docker version")));
    for l in &log {
        let words: Vec<&str> = l.split_whitespace().collect();
        let i = words
            .iter()
            .position(|w| *w == "-p")
            .expect("a project name");
        let project = words[i + 1];
        let hex = project
            .strip_prefix("hw-")
            .and_then(|r| r.strip_suffix("-bench"))
            .unwrap_or_else(|| panic!("{project} is not hw-<hex>-bench"));
        assert_eq!(hex.len(), 12);
        assert!(hex.chars().all(|ch| ch.is_ascii_hexdigit()));
        assert!(l.contains("compose.bench.yaml"), "{l}");
    }
    // Two checkouts get two names.
    let d = checkout();
    assert!(d.run(&["--quick"], &[]).status.success());
    let other: Vec<String> = d
        .log()
        .into_iter()
        .filter(|l| !l.starts_with("docker version"))
        .collect();
    assert_ne!(log[0], other[0]);
}

#[test]
fn every_end_to_end_mode_gets_its_own_ledger() {
    let c = checkout();
    assert!(c.run(&["--quick"], &[]).status.success());
    let log = c.log();
    let runs: Vec<usize> = (0..log.len())
        .filter(|i| log[*i].contains("hw-bench e2e"))
        .collect();
    let mut wanted: Vec<String> = hw_bench::e2e::E2E_MODES
        .iter()
        .map(|m| format!("--mode {m}"))
        .collect();
    wanted.push("--lane-sweep".to_string());
    // Then the two lanes of a `cnsa` domain, each on a ledger of its own.
    wanted.extend(
        hw_bench::e2e::CNSA_E2E_MODES
            .iter()
            .map(|m| format!("--mode {m}")),
    );
    assert_eq!(runs.len(), wanted.len(), "{log:?}");
    for (i, want) in runs.iter().zip(wanted) {
        assert!(log[*i].ends_with(&want), "{}", log[*i]);
        // Torn down with its volumes and started again just before.
        assert!(log[i - 2].contains(" down -v"), "{log:?}");
        assert!(log[i - 1].contains(" up -d --wait"), "{log:?}");
    }
}

#[test]
fn network_profile_is_started_only_for_the_reassign_step() {
    let c = checkout();
    let out = c.run(&["--quick"], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = c.log();
    let profiled: Vec<usize> = (0..log.len())
        .filter(|i| log[*i].contains("--profile network"))
        .collect();
    // Up, the measurement and down, one after the other, and a last `down` on the way
    // out, which removes the volumes the report's container mounted again.
    assert_eq!(profiled.len(), 4, "{log:?}");
    assert_eq!(
        profiled[..3],
        (profiled[0]..profiled[0] + 3).collect::<Vec<_>>()
    );
    assert_eq!(profiled[3], log.len() - 1);
    assert!(log[profiled[3]].ends_with("down -v"));
    assert!(log[profiled[0]].ends_with("up -d --wait participant-net"));
    assert!(log[profiled[1]].contains("hw-bench reassign --quick"));
    assert!(log[profiled[1]].contains("--no-deps"));
    assert!(log[profiled[2]].ends_with("down -v"));
    // The one-domain topology is gone first, and every other measurement ran before.
    assert!(log[profiled[0] - 1].ends_with("down -v"), "{log:?}");
    let last_e2e = log
        .iter()
        .rposition(|l| l.contains("hw-bench e2e"))
        .unwrap();
    assert!(last_e2e < profiled[0]);

    // A failed measurement still takes the network down, with its profile.
    let c = checkout();
    let out = c.run(&["--quick"], &[("FAKE_FAIL_STEP", "reassign")]);
    assert!(!out.status.success());
    let last = c.log().pop().unwrap();
    assert!(
        last.contains("--profile network") && last.ends_with("down -v"),
        "{last}"
    );
}

#[test]
fn domain_scaling_runs_each_count_of_the_sweep_on_its_own_topology() {
    let c = checkout();
    let out = c.run(&["--quick"], &[("FAKE_DOMAIN_SWEEP", "1 3")]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = c.log();
    let runs: Vec<usize> = (0..log.len())
        .filter(|i| log[*i].contains("--domains "))
        .collect();
    assert_eq!(runs.len(), 2, "{log:?}");
    for (i, (count, last)) in runs
        .iter()
        .zip([("1", "participant-c"), ("3", "participant-3-c")])
    {
        assert!(
            log[*i].ends_with(&format!("--domains {count}")),
            "{}",
            log[*i]
        );
        assert!(log[i - 2].ends_with("--profile domains down -v"), "{log:?}");
        assert!(log[i - 1].contains("--profile domains up -d --wait participant-a"));
        assert!(log[i - 1].ends_with(last), "{}", log[i - 1]);
    }
    // A count with no topology, or no count at all, fails the run.
    for sweep in ["4", ""] {
        let c = checkout();
        let out = c.run(&["--quick"], &[("FAKE_DOMAIN_SWEEP", sweep)]);
        assert!(!out.status.success(), "{sweep:?}");
        assert!(c.step_calls("report").is_empty());
        assert!(c.log().last().unwrap().ends_with("down -v"));
    }
}

/// The `env HW_BENCH_HOST_CPU=` lines the fake docker wrote for each `run`.
fn env_log(c: &Checkout) -> Vec<String> {
    let path = format!("{}.env", c.log.display());
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn host_cpu_is_passed_into_the_container() {
    // A value in the host environment is passed through as it is.
    let c = checkout();
    assert!(
        c.run(&["--quick"], &[("HW_BENCH_HOST_CPU", "Test CPU 9000")])
            .status
            .success()
    );
    let seen = env_log(&c);
    assert!(!seen.is_empty());
    assert!(
        seen.iter()
            .all(|l| l == "env HW_BENCH_HOST_CPU=Test CPU 9000"),
        "{seen:?}"
    );
    // Without one the script looks the host's up and still passes the variable on.
    let d = checkout();
    assert!(d.run(&["--quick"], &[]).status.success());
    let own = env_log(&d);
    assert!(!own.is_empty());
    assert!(
        own.iter().all(|l| l != "env HW_BENCH_HOST_CPU=unset"),
        "{own:?}"
    );
}

/// The `hw-bench e2e` calls of a run, as logged.
fn e2e_calls(c: &Checkout) -> Vec<String> {
    c.log()
        .into_iter()
        .filter(|l| l.contains("hw-bench e2e"))
        .collect()
}

#[test]
fn both_profiles_run_in_quick_mode() {
    let c = checkout();
    let out = c.run(&["--quick"], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let calls = e2e_calls(&c);
    // Every mode of both profiles, quick, and the lane sweep.
    for mode in hw_bench::e2e::E2E_MODES
        .iter()
        .chain(&hw_bench::e2e::CNSA_E2E_MODES)
    {
        let own: Vec<&String> = calls
            .iter()
            .filter(|l| l.ends_with(&format!("--mode {mode}")))
            .collect();
        assert_eq!(own.len(), 1, "{mode}: {calls:?}");
        assert!(own[0].contains("--quick"), "{}", own[0]);
    }
    // The static and in-process steps measure both profiles in one call each.
    assert_eq!(c.step_calls("static").len(), 1);
    assert_eq!(c.step_calls("inprocess").len(), 1);
}

#[test]
fn cnsa_services_start_only_for_cnsa_steps() {
    let c = checkout();
    assert!(c.run(&["--quick"], &[]).status.success());
    let log = c.log();
    let cnsa_modes = hw_bench::e2e::CNSA_E2E_MODES;
    for (i, line) in log.iter().enumerate() {
        // A cnsa service is started only with its profile.
        if line.contains(" up -d --wait") && line.contains("-cnsa") {
            assert!(line.contains("--profile cnsa"), "{line}");
        }
        // And the profile is used for nothing but those services, their measurement and
        // their removal.
        if line.contains("--profile cnsa") {
            let starts = line.contains(" up -d --wait");
            let measures = cnsa_modes
                .iter()
                .any(|m| line.ends_with(&format!("--mode {m}")));
            let removes = line.ends_with(" down -v");
            assert!(starts || measures || removes, "{line}");
        }
        // A default-profile measurement never points at the cnsa domain.
        if line.contains("hw-bench e2e") && !line.contains("--profile cnsa") {
            assert!(!line.contains("HW_ALGS_PROFILE=cnsa"), "{i}: {line}");
        }
    }
    // The cnsa measurements run against the cnsa domain and say so.
    for call in e2e_calls(&c)
        .iter()
        .filter(|l| l.contains("--profile cnsa"))
    {
        assert!(call.contains("HW_ALGS_PROFILE=cnsa"), "{call}");
        assert!(
            call.contains("HW_SEQUENCER_URL=http://sequencer-cnsa:7000"),
            "{call}"
        );
    }
    // And every cnsa stack comes down, with its volumes, before the next step.
    let ups = log
        .iter()
        .filter(|l| l.contains("--profile cnsa") && l.contains(" up -d --wait"))
        .count();
    assert_eq!(ups, cnsa_modes.len(), "{log:?}");
    let last_cnsa = log
        .iter()
        .rposition(|l| l.contains("--profile cnsa"))
        .unwrap();
    assert!(log[last_cnsa].ends_with(" down -v") || last_cnsa == log.len() - 1);
}

#[test]
fn cnsa_duration_is_halved_only_when_flagged() {
    // Not flagged: no cnsa call sets the duration, and the configured value is not read.
    let c = checkout();
    assert!(
        c.run(&["--quick"], &[("FAKE_DURATION", "10")])
            .status
            .success()
    );
    assert!(c.step_calls("duration").is_empty());
    for call in e2e_calls(&c) {
        assert!(!call.contains("-e HW_BENCH_DURATION_SECS="), "{call}");
    }
    // Flagged: the cnsa calls, and only they, run for half of what `hw-bench duration` says.
    let c = checkout();
    let out = c.run(
        &["--quick"],
        &[
            ("HW_BENCH_CNSA_HALVE_DURATION", "1"),
            ("FAKE_DURATION", "10"),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(c.step_calls("duration").len(), 1);
    let calls = e2e_calls(&c);
    let halved: Vec<&String> = calls
        .iter()
        .filter(|l| l.contains("-e HW_BENCH_DURATION_SECS=5"))
        .collect();
    assert_eq!(
        halved.len(),
        hw_bench::e2e::CNSA_E2E_MODES.len(),
        "{calls:?}"
    );
    assert!(
        halved.iter().all(|l| l.contains("--profile cnsa")),
        "{halved:?}"
    );
    // An odd value rounds down and never to zero.
    let c = checkout();
    assert!(
        c.run(
            &["--quick"],
            &[
                ("HW_BENCH_CNSA_HALVE_DURATION", "1"),
                ("FAKE_DURATION", "1")
            ],
        )
        .status
        .success()
    );
    assert!(
        e2e_calls(&c)
            .iter()
            .any(|l| l.contains("-e HW_BENCH_DURATION_SECS=1")),
    );
}
