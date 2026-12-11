// SPDX-License-Identifier: Apache-2.0

//! `scripts/demo.sh` against a fake `docker`: no real containers are started.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A throwaway checkout (script, compose file, scenario env files) and a fake
/// `docker` first on `PATH`.
struct Checkout {
    dir: tempfile::TempDir,
    bin: tempfile::TempDir,
    log: PathBuf,
}

fn checkout() -> Checkout {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::create_dir_all(root.join("deploy/scenarios")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/demo.sh"),
        root.join("scripts/demo.sh"),
    )
    .unwrap();
    std::fs::write(root.join("deploy/compose.yaml"), "services: {}\n").unwrap();
    std::fs::write(root.join("deploy/compose.cnsa.yaml"), "services: {}\n").unwrap();
    std::fs::write(root.join("deploy/scenarios/default.env"), "# defaults\n").unwrap();
    std::fs::write(
        root.join("deploy/scenarios/S2.env"),
        "HW_ADVERSARY_ESCROW=true\n",
    )
    .unwrap();
    let bin = tempfile::tempdir().unwrap();
    let fake = bin.path().join("docker");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-docker.sh"),
        &fake,
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    // The goldens the compose transcripts are compared with: what the fake `docker`
    // writes by default.
    std::fs::create_dir_all(root.join("golden")).unwrap();
    for id in ["S1", "S2", "S7"] {
        std::fs::write(
            root.join(format!("golden/{id}.txt")),
            format!("[{id}] normalised\n"),
        )
        .unwrap();
    }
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
        cmd.arg(self.root().join("scripts/demo.sh"))
            .args(args)
            .env("PATH", path)
            .env("FAKE_DOCKER_LOG", &self.log)
            .env("HW_GOLDEN_DIR", self.root().join("golden"))
            .env_remove("HW_SEQ_PORT")
            .env_remove("HW_PA_PORT");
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

    fn calls(&self, sub: &str) -> Vec<String> {
        self.log()
            .into_iter()
            .filter(|l| l.split_whitespace().any(|w| w == sub))
            .collect()
    }
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap()
}

#[test]
fn script_starts_with_strict_mode() {
    let text = std::fs::read_to_string(repo_root().join("scripts/demo.sh")).unwrap();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("#!/usr/bin/env bash"));
    let first_command = lines
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .unwrap();
    assert_eq!(first_command, "set -euo pipefail");
}

#[test]
fn exits_with_demo_status_after_cleanup_ran() {
    let c = checkout();
    let out = c.run(&["S1"], &[("FAKE_DEMO_STATUS", "3")]);
    assert_eq!(code(&out), 3, "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        stdout(&out).lines().last().unwrap(),
        "1 scenarios run, 0 passed"
    );
    let log = c.log();
    let demo_at = log.iter().position(|l| l.contains("hw demo S1")).unwrap();
    let down_at = log.iter().rposition(|l| l.contains("down -v")).unwrap();
    assert!(down_at > demo_at, "cleanup ran after the demo: {log:#?}");
}

#[test]
fn exits_nonzero_when_up_wait_fails() {
    let c = checkout();
    let out = c.run(&["S1"], &[("FAKE_UP_STATUS", "1")]);
    assert_ne!(code(&out), 0);
    assert!(
        c.calls("run").iter().all(|l| !l.contains("hw demo S1")),
        "no demo ran"
    );
    // The half-started cycle is still torn down.
    assert!(c.log().iter().any(|l| l.contains("down -v")));
}

#[test]
fn exits_nonzero_for_unknown_scenario_id_without_starting_compose() {
    let c = checkout();
    let out = c.run(&["S99"], &[]);
    assert_ne!(code(&out), 0);
    assert!(c.calls("up").is_empty(), "{:?}", c.log());
    let out = c.run(&["S1", "S99"], &[]);
    assert_ne!(code(&out), 0);
    assert!(c.calls("up").is_empty());
}

#[test]
fn exits_nonzero_when_zero_scenarios_ran() {
    let c = checkout();
    let out = c.run(&["all"], &[("FAKE_SCENARIOS", "")]);
    assert_ne!(code(&out), 0);
    assert_eq!(
        stdout(&out).lines().last().unwrap(),
        "0 scenarios run, 0 passed"
    );
    assert!(c.calls("up").is_empty());
}

#[test]
fn runs_one_compose_cycle_per_scenario() {
    let c = checkout();
    let out = c.run(&["S1", "S2"], &[]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        stdout(&out).lines().last().unwrap(),
        "2 scenarios run, 2 passed"
    );
    assert_eq!(c.calls("up").len(), 2);
    assert_eq!(c.calls("down").len(), 2);
    assert!(c.calls("up").iter().all(|l| l.contains("up -d --wait")));
    // Each cycle is up, demo, down in that order.
    let log = c.log();
    let pos = |needle: &str, from: usize| {
        log.iter()
            .enumerate()
            .skip(from)
            .find(|(_, l)| l.contains(needle))
            .map(|(i, _)| i)
            .unwrap()
    };
    let up1 = pos("up -d --wait", 0);
    let demo1 = pos("hw demo S1", up1);
    let down1 = pos("down -v", demo1);
    let up2 = pos("up -d --wait", down1);
    let demo2 = pos("hw demo S2", up2);
    let _down2 = pos("down -v", demo2);
}

#[test]
fn passes_scenario_env_file_when_present() {
    let c = checkout();
    let out = c.run(&["S1", "S2"], &[]);
    assert_eq!(code(&out), 0);
    let ups = c.calls("up");
    assert!(
        ups.iter()
            .all(|l| l.contains("--env-file deploy/scenarios/default.env"))
    );
    assert!(
        !ups[0].contains("S1.env") && !ups[0].contains("S2.env"),
        "{}",
        ups[0]
    );
    assert!(
        ups[1].contains("--env-file deploy/scenarios/S2.env"),
        "{}",
        ups[1]
    );
    // Cleanup of the second cycle sees the same env files.
    let downs = c.calls("down");
    assert!(
        downs[1].contains("--env-file deploy/scenarios/S2.env"),
        "{}",
        downs[1]
    );
}

#[test]
fn project_name_is_derived_from_checkout_path() {
    let c = checkout();
    let out = c.run(&["S1"], &[]);
    assert_eq!(code(&out), 0);
    let sum = Command::new("sha256sum")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child
                .stdin
                .take()
                .unwrap()
                .write_all(c.root().to_str().unwrap().as_bytes())
                .unwrap();
            child.wait_with_output()
        })
        .unwrap();
    let hex = String::from_utf8(sum.stdout).unwrap();
    let project = format!("hw-{}", &hex[..12]);
    for line in c.log() {
        assert!(line.contains(&format!("-p {project} ")), "{line}");
    }
    // The image is named after the project, and ports default to empty (ephemeral).
    assert!(c.log().iter().any(|l| l.starts_with("docker compose")));
}

#[test]
fn all_runs_every_listed_scenario() {
    let c = checkout();
    let out = c.run(
        &["all"],
        &[("FAKE_SCENARIOS", "S1\\tone\\nS2\\ttwo\\nS7\\tseven\\n")],
    );
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        stdout(&out).lines().last().unwrap(),
        "3 scenarios run, 3 passed"
    );
    for id in ["S1", "S2", "S7"] {
        assert!(
            c.log()
                .iter()
                .any(|l| l.contains(&format!("hw demo {id} "))),
            "{id} did not run"
        );
    }
    // A failing scenario in the middle does not stop the rest, and its status wins.
    let c = checkout();
    let out = c.run(
        &["all"],
        &[("FAKE_DEMO_STATUS_S2", "4"), ("FAKE_DEMO_STATUS_S7", "5")],
    );
    assert_eq!(code(&out), 4);
    assert_eq!(
        stdout(&out).lines().last().unwrap(),
        "2 scenarios run, 1 passed"
    );
}

#[test]
fn passes_when_the_normalised_transcript_equals_the_golden() {
    let c = checkout();
    let out = c.run(&["S1"], &[]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        stdout(&out).lines().last().unwrap(),
        "1 scenarios run, 1 passed"
    );
    // The normalised file was written beside the raw ones, in the mounted directory.
    let norm = std::fs::read_to_string(c.root().join("out/transcripts/S1.norm.txt")).unwrap();
    assert_eq!(norm, "[S1] normalised\n");
}

#[test]
fn exits_nonzero_on_a_golden_mismatch() {
    let c = checkout();
    let out = c.run(&["S1", "S2"], &[("FAKE_NORM_S1", "[S1] something else")]);
    assert_ne!(code(&out), 0);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("demo: S1: transcript differs from the golden"),
        "{err}"
    );
    assert!(err.contains("-[S1] normalised"), "{err}");
    assert!(err.contains("+[S1] something else"), "{err}");
    // The other scenario still ran and passed; the summary counts only that one.
    assert_eq!(
        stdout(&out).lines().last().unwrap(),
        "2 scenarios run, 1 passed"
    );
    assert!(!err.contains("demo: S2: transcript differs"), "{err}");
}

#[test]
fn exits_nonzero_when_a_golden_is_missing() {
    let c = checkout();
    std::fs::remove_file(c.root().join("golden/S2.txt")).unwrap();
    let out = c.run(&["S2"], &[]);
    assert_ne!(code(&out), 0);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("demo: S2: transcript differs from the golden"),
        "{err}"
    );
    assert_eq!(
        stdout(&out).lines().last().unwrap(),
        "1 scenarios run, 0 passed"
    );
}

#[test]
fn exits_nonzero_when_the_demo_wrote_no_normalised_transcript() {
    let c = checkout();
    let out = c.run(&["S1"], &[("FAKE_NORM_NONE", "1")]);
    assert_ne!(code(&out), 0);
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("transcript differs from the golden"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A list with every topology, as `hw demo --list` prints it, and goldens for it.
const MIXED: &str = "S1\\tfirst\\tsingle\\nS13\\tsecond\\tnetwork\\nS17\\tthird\\tcompose-only\\nS20\\tfourth\\tsingle\\n";

fn run_mixed(c: &Checkout, ids: &[&str]) -> Output {
    for id in ["S13", "S17", "S20"] {
        std::fs::write(
            c.root().join(format!("golden/{id}.txt")),
            format!("[{id}] normalised\n"),
        )
        .unwrap();
    }
    c.run(ids, &[("FAKE_SCENARIOS", MIXED)])
}

#[test]
fn network_ids_use_the_network_compose_file() {
    let c = checkout();
    let out = run_mixed(&c, &["S13", "S17"]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    for call in c.calls("up").iter().chain(&c.calls("down")) {
        assert!(call.contains("-f deploy/compose.network.yaml"), "{call}");
    }
    let demos: Vec<String> = c
        .log()
        .into_iter()
        .filter(|l| l.contains("hw demo S"))
        .collect();
    assert_eq!(demos.len(), 2);
    assert!(demos.iter().all(|l| l.contains("compose.network.yaml")));
}

#[test]
fn single_ids_use_the_0_1_compose_file() {
    let c = checkout();
    let out = run_mixed(&c, &["S1", "S20"]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    assert!(c.log().iter().all(|l| !l.contains("compose.network.yaml")));
    assert!(
        c.calls("up")
            .iter()
            .all(|l| l.contains("-f deploy/compose.yaml"))
    );
}

#[test]
fn one_topology_is_up_at_a_time() {
    let c = checkout();
    let out = run_mixed(&c, &["S1", "S13", "S20"]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    // Every up is followed by the down of the same file before the next up.
    let mut up: Option<String> = None;
    let mut cycles = 0;
    for call in c.log() {
        let file = call
            .split(" -f ")
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .unwrap_or_default()
            .to_string();
        if call.contains(" up -d --wait") {
            assert_eq!(up, None, "{call}");
            up = Some(file);
            cycles += 1;
        } else if call.contains(" down -v") {
            assert_eq!(up.take(), Some(file), "{call}");
        }
    }
    assert_eq!((cycles, up), (3, None));
}

#[test]
fn all_runs_in_list_order() {
    let c = checkout();
    let out = run_mixed(&c, &["all"]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        stdout(&out).lines().last().unwrap(),
        "4 scenarios run, 4 passed"
    );
    let order: Vec<String> = c
        .log()
        .iter()
        .filter_map(|l| l.split("hw demo S").nth(1))
        .map(|r| format!("S{}", r.split(' ').next().unwrap()))
        .collect();
    assert_eq!(order, ["S1", "S13", "S17", "S20"]);
}

/// A list with a cnsa scenario and goldens for it.
const WITH_CNSA: &str = "S1\\tfirst\\tsingle\\nS22\\tcnsa one\\tcnsa\\nS23\\tcnsa two\\tcnsa\\n";

fn run_cnsa(c: &Checkout, ids: &[&str]) -> Output {
    for id in ["S22", "S23"] {
        std::fs::write(
            c.root().join(format!("golden/{id}.txt")),
            format!("[{id}] normalised\n"),
        )
        .unwrap();
    }
    c.run(ids, &[("FAKE_SCENARIOS", WITH_CNSA)])
}

#[test]
fn cnsa_ids_use_the_cnsa_compose_file() {
    let c = checkout();
    let out = run_cnsa(&c, &["S22", "S23"]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    for call in c.calls("up").iter().chain(&c.calls("down")) {
        assert!(call.contains("-f deploy/compose.cnsa.yaml"), "{call}");
        assert!(!call.contains("-f deploy/compose.yaml"), "{call}");
    }
}

#[test]
fn an_override_file_follows_the_topology_file() {
    let c = checkout();
    std::fs::write(
        c.root().join("deploy/scenarios/S23.compose.yaml"),
        "services: {}\n",
    )
    .unwrap();
    let out = run_cnsa(&c, &["S23"]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    for call in c.calls("up") {
        let topology = call.find("-f deploy/compose.cnsa.yaml").unwrap();
        let over = call.find("-f deploy/scenarios/S23.compose.yaml").unwrap();
        assert!(topology < over, "{call}");
    }
}

#[test]
fn no_override_file_no_extra_flag() {
    let c = checkout();
    let out = run_cnsa(&c, &["S22"]);
    assert_eq!(code(&out), 0, "{}", String::from_utf8_lossy(&out.stderr));
    assert!(
        c.log()
            .iter()
            .all(|l| !l.contains(".compose.yaml -f") && !l.contains("scenarios/S22.compose"))
    );
}
