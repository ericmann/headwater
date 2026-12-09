// SPDX-License-Identifier: Apache-2.0

//! `scripts/smoke.sh` against a fake `docker` and a fake `hw`: no container starts and no
//! network is touched.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A throwaway checkout (the script, a compose file, the default environment file) and a
/// fake `docker` first on `PATH`. `FAKE_UP_STATUS` and `FAKE_BUILD_STATUS` set what
/// `compose up` and `compose build` return; `compose port` answers with the ports the fake
/// `hw` knows.
struct Checkout {
    dir: tempfile::TempDir,
    bin: tempfile::TempDir,
    docker_log: PathBuf,
    hw_log: PathBuf,
}

fn checkout() -> Checkout {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::create_dir_all(root.join("deploy/scenarios")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/smoke.sh"),
        root.join("scripts/smoke.sh"),
    )
    .unwrap();
    std::fs::write(root.join("deploy/compose.yaml"), "services: {}\n").unwrap();
    std::fs::write(root.join("deploy/scenarios/default.env"), "# defaults\n").unwrap();
    let bin = tempfile::tempdir().unwrap();
    let docker = bin.path().join("docker");
    std::fs::write(
        &docker,
        "#!/usr/bin/env bash\n\
         echo \"docker $*\" >> \"${FAKE_DOCKER_LOG:?}\"\n\
         args=(\"$@\")\n\
         for i in \"${!args[@]}\"; do\n\
           case \"${args[$i]}\" in\n\
             build) exit \"${FAKE_BUILD_STATUS:-0}\" ;;\n\
             up) exit \"${FAKE_UP_STATUS:-0}\" ;;\n\
             down) exit 0 ;;\n\
             port)\n\
               case \"${args[$((i + 1))]}\" in\n\
                 sequencer) echo '0.0.0.0:7000' ;;\n\
                 participant-a) echo '127.0.0.1:7101' ;;\n\
                 participant-b) echo '127.0.0.1:7102' ;;\n\
                 participant-c) echo '127.0.0.1:7103' ;;\n\
               esac\n\
               exit 0 ;;\n\
           esac\n\
         done\n\
         exit 0\n",
    )
    .unwrap();
    std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).unwrap();
    let docker_log = root.join("docker.log");
    let hw_log = root.join("hw.log");
    Checkout {
        dir,
        bin,
        docker_log,
        hw_log,
    }
}

impl Checkout {
    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn run(&self, env: &[(&str, &str)]) -> Output {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let mut cmd = Command::new("bash");
        cmd.arg(self.root().join("scripts/smoke.sh"))
            .env("PATH", path)
            .env("FAKE_DOCKER_LOG", &self.docker_log)
            .env("FAKE_HW_LOG", &self.hw_log)
            .env(
                "HW_BIN",
                Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-hw.sh"),
            )
            .env("SMOKE_POLLS", "3")
            .env("SMOKE_PAUSE", "0");
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.output().unwrap()
    }

    fn docker(&self) -> Vec<String> {
        lines(&self.docker_log)
    }

    fn hw(&self) -> Vec<String> {
        lines(&self.hw_log)
    }
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn passes_when_three_digests_are_equal() {
    let c = checkout();
    let o = c.run(&[]);
    assert_eq!(o.status.code(), Some(0), "{}\n{}", stdout(&o), stderr(&o));
    assert_eq!(stdout(&o).lines().last(), Some("smoke: ok"));
    assert!(stdout(&o).contains(&"d".repeat(64)));
    let docker = c.docker();
    // The image is built, the stack brought up and waited for, and taken down with its volumes.
    assert!(docker.iter().any(|l| l.contains(" build")), "{docker:?}");
    assert!(
        docker.iter().any(|l| l.contains(" up -d --wait")),
        "{docker:?}"
    );
    assert!(docker.last().unwrap().ends_with(" down -v"), "{docker:?}");
    // Each project is the checkout's own with a smoke suffix, and the default env file is used.
    assert!(
        docker.iter().all(|l| {
            (l.contains("-smoke ") || l.contains("-smoke-net ") || l.contains("-smoke-cnsa "))
                && l.contains("deploy/scenarios/default.env")
        }),
        "{docker:?}"
    );
    // The flow the script drives, in order, through the published ports.
    let hw = c.hw();
    let pos = |needle: &str| hw.iter().position(|l| l.contains(needle));
    let create = pos("party create").unwrap();
    let issue = pos("iou issue").unwrap();
    let contracts = pos("contracts --participant http://127.0.0.1:7102").unwrap();
    let transfer = pos("iou transfer").unwrap();
    let status = pos("status --participant").unwrap();
    assert!(create < issue && issue < contracts && contracts < transfer && transfer < status);
    assert!(
        hw.iter()
            .any(|l| l.contains("--participant http://127.0.0.1:7101"))
    );
    assert!(hw.iter().any(|l| l.contains("--no-wait")));
}

#[test]
fn fails_when_one_digest_differs() {
    let c = checkout();
    let other = "e".repeat(64);
    let o = c.run(&[("FAKE_HW_DIGEST_B", &other)]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert!(
        stderr(&o).contains("the state digests differ"),
        "{}",
        stderr(&o)
    );
    assert_ne!(stdout(&o).lines().last(), Some("smoke: ok"));
}

#[test]
fn fails_when_a_digest_is_empty() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_DIGEST_C", "")]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert!(stderr(&o).contains("empty state digest"), "{}", stderr(&o));
}

#[test]
fn fails_when_up_wait_fails() {
    let c = checkout();
    let o = c.run(&[("FAKE_UP_STATUS", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        stderr(&o).contains("did not become healthy"),
        "{}",
        stderr(&o)
    );
    // Nothing was driven, and what may have started is taken down.
    assert!(c.hw().is_empty());
    assert!(c.docker().last().unwrap().ends_with(" down -v"));
    // A failing build does not start anything, so there is nothing to take down.
    let c = checkout();
    let o = c.run(&[("FAKE_BUILD_STATUS", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(!c.docker().iter().any(|l| l.contains(" up ")));
}

#[test]
fn tears_down_after_a_failure() {
    // A digest mismatch, a never-accepted issue and a missing Iou each fail the run, and
    // each leaves the stack taken down as the last thing docker was asked to do.
    let cases: [(&str, &str); 3] = [
        ("FAKE_HW_DIGEST_A", "ff"),
        ("FAKE_HW_OUTCOME", "E_AUTHORIZATION"),
        ("FAKE_HW_NO_IOU_C", "1"),
    ];
    for (k, v) in cases {
        let c = checkout();
        let o = c.run(&[(k, v)]);
        assert_eq!(o.status.code(), Some(1), "{k}: {}", stderr(&o));
        let docker = c.docker();
        assert!(
            docker.last().unwrap().ends_with(" down -v"),
            "{k}: {docker:?}"
        );
        assert_eq!(
            docker.iter().filter(|l| l.ends_with(" down -v")).count(),
            1,
            "{k}: {docker:?}"
        );
    }
}

#[test]
fn fails_when_the_participants_never_reach_the_sequencer_height() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_HEIGHT_B", "4")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        stderr(&o).contains("did not reach the sequencer's height"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn fails_when_no_lane_ever_opens() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_ISSUE_STATUS", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        stderr(&o).contains("the issue did not succeed"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn script_starts_with_strict_mode() {
    let t = std::fs::read_to_string(repo_root().join("scripts/smoke.sh")).unwrap();
    assert_eq!(t.lines().next(), Some("#!/usr/bin/env bash"));
    let first = t
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
}

#[test]
fn network_topology_is_checked_after_the_0_1_one() {
    let c = checkout();
    let o = c.run(&[]);
    assert_eq!(o.status.code(), Some(0), "{}\n{}", stdout(&o), stderr(&o));
    let docker = c.docker();
    let at = |needle: &str| {
        docker
            .iter()
            .position(|l| l.contains(needle) && l.contains("-smoke-net "))
    };
    let first_down = docker
        .iter()
        .position(|l| l.contains(" down -v") && l.contains("compose.yaml"))
        .unwrap();
    let up = at(" up -d --wait").expect("the network was not brought up");
    let down = at(" down -v").expect("the network was not taken down");
    assert!(first_down < up && up < down, "{docker:?}");
    assert!(docker[up].contains("-f deploy/compose.network.yaml"));
    // Each participant is asked what it follows.
    let asked = c
        .hw()
        .iter()
        .filter(|l| l.starts_with("hw domains "))
        .count();
    assert_eq!(asked, 3);
}

#[test]
fn fails_when_a_participant_lacks_a_followed_domain() {
    for (var, labels) in [
        ("FAKE_HW_DOMAINS_A", "main"),
        ("FAKE_HW_DOMAINS_B", "bank"),
        ("FAKE_HW_DOMAINS_C", "coop main"),
    ] {
        let c = checkout();
        let o = c.run(&[(var, labels)]);
        assert_ne!(o.status.code(), Some(0), "{var}={labels}");
        assert!(stderr(&o).contains("follows"), "{}", stderr(&o));
        assert!(!stdout(&o).contains("smoke: ok"));
    }
}

#[test]
fn network_stack_is_taken_down_on_failure() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_DOMAINS_B", "")]);
    assert_ne!(o.status.code(), Some(0));
    let downs: Vec<String> = c
        .docker()
        .into_iter()
        .filter(|l| l.contains("-smoke-net ") && l.contains(" down -v"))
        .collect();
    assert_eq!(downs.len(), 1, "{:?}", c.docker());
}

#[test]
fn cnsa_topology_is_checked_after_the_network_one() {
    let c = checkout();
    let o = c.run(&[]);
    assert_eq!(o.status.code(), Some(0), "{}\n{}", stdout(&o), stderr(&o));
    let docker = c.docker();
    let net_down = docker
        .iter()
        .position(|l| l.contains("-smoke-net ") && l.contains(" down -v"))
        .expect("the network was not taken down");
    let up = docker
        .iter()
        .position(|l| l.contains("-smoke-cnsa ") && l.contains(" up -d --wait"))
        .expect("the cnsa stack was not brought up");
    let down = docker
        .iter()
        .position(|l| l.contains("-smoke-cnsa ") && l.contains(" down -v"))
        .expect("the cnsa stack was not taken down");
    assert!(net_down < up && up < down, "{docker:?}");
    assert!(docker[up].contains("-f deploy/compose.cnsa.yaml"));
    assert!(stdout(&o).contains("smoke: the cnsa participants report version 2"));
    assert_eq!(stdout(&o).lines().last(), Some("smoke: ok"));
}

#[test]
fn fails_when_a_participant_reports_other_algorithms() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_ALGS", "other")]);
    assert_ne!(o.status.code(), Some(0), "{}", stdout(&o));
    assert!(stderr(&o).contains("does not report"), "{}", stderr(&o));
    assert!(!stdout(&o).contains("smoke: ok"));
}

#[test]
fn cnsa_stack_is_taken_down_on_failure() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_ALGS", "other")]);
    assert_ne!(o.status.code(), Some(0));
    let downs: Vec<String> = c
        .docker()
        .into_iter()
        .filter(|l| l.contains("-smoke-cnsa ") && l.contains(" down -v"))
        .collect();
    assert_eq!(downs.len(), 1, "{:?}", c.docker());
}
