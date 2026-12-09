// SPDX-License-Identifier: Apache-2.0

//! `scripts/recovery.sh` against a fake `docker` and a fake `hw`: no container starts and no
//! network is touched. Both fakes append to one log, so the order of what the script does
//! to the stack and to the ledger can be read from it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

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
    std::fs::create_dir_all(root.join("state")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/recovery.sh"),
        root.join("scripts/recovery.sh"),
    )
    .unwrap();
    std::fs::write(root.join("deploy/compose.yaml"), "services: {}\n").unwrap();
    std::fs::write(root.join("deploy/scenarios/default.env"), "# defaults\n").unwrap();
    let bin = tempfile::tempdir().unwrap();
    let docker = bin.path().join("docker");
    std::fs::write(
        &docker,
        "#!/usr/bin/env bash\n\
         echo \"docker $*\" >> \"${FAKE_HW_LOG:?}\"\n\
         args=(\"$@\")\n\
         for i in \"${!args[@]}\"; do\n\
           case \"${args[$i]}\" in\n\
             build) exit \"${FAKE_BUILD_STATUS:-0}\" ;;\n\
             up)\n\
               echo \"env HW_BATCH_INTERVAL_MS=${HW_BATCH_INTERVAL_MS-unset}\" >> \"$FAKE_HW_LOG\"\n\
               exit \"${FAKE_UP_STATUS:-0}\" ;;\n\
             down) exit 0 ;;\n\
             start)\n\
               case \"${args[$((i + 1))]}\" in\n\
                 participant-b) : > \"$FAKE_STATE/b-started\" ;;\n\
                 sequencer) : > \"$FAKE_STATE/sequencer-restarted\" ;;\n\
               esac\n\
               exit 0 ;;\n\
             stop) exit 0 ;;\n\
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
    let log = root.join("calls.log");
    Checkout { dir, bin, log }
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
        cmd.arg(self.root().join("scripts/recovery.sh"))
            .env("PATH", path)
            .env("FAKE_HW_LOG", &self.log)
            .env("FAKE_STATE", self.root().join("state"))
            .env(
                "HW_BIN",
                Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-hw.sh"),
            )
            .env("RECOVERY_BLOCK", "2")
            .env("RECOVERY_POLLS", "3")
            .env("RECOVERY_PAUSE", "0")
            .env("RECOVERY_NUDGE_EVERY", "0");
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.output().unwrap()
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn passes_on_a_consistent_run() {
    let c = checkout();
    let o = c.run(&[]);
    assert_eq!(o.status.code(), Some(0), "{}\n{}", stdout(&o), stderr(&o));
    assert_eq!(stdout(&o).lines().last(), Some("recovery: ok"));
    // Sixteen commands in blocks of two: 3 + 2 + 1 + 2 blocks, each accepted once.
    assert!(
        stdout(&o).contains("16 commands, 16 Ious"),
        "{}",
        stdout(&o)
    );
    assert!(c.calls().last().unwrap().ends_with(" down -v"));
}

#[test]
fn fails_when_heights_have_a_gap() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_BATCH_HEIGHTS", "1 2 4 5")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        stderr(&o).contains("height 4 where 3 was expected"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn fails_when_a_height_repeats() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_BATCH_HEIGHTS", "1 2 2 3 4 5")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        stderr(&o).contains("height 2 where 3 was expected"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn fails_when_the_record_time_does_not_increase() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_FLAT_TIMES", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        stderr(&o).contains("last_time does not increase"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn fails_when_b_reports_a_digest_that_differs_from_the_header() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_B_BAD_SAMPLE", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("b reported digest"), "{}", stderr(&o));
    assert!(stderr(&o).contains("the header says"), "{}", stderr(&o));
}

#[test]
fn fails_when_an_accepted_submission_disappears() {
    let c = checkout();
    // The first command is pending again once the sequencer has restarted.
    let o = c.run(&[("FAKE_HW_VANISH", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        stderr(&o).contains("was accepted and is now: pending"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn fails_when_the_contract_count_is_short() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_IOU_DELTA", "-1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        stderr(&o).contains("15 active Ious for 16 commands sent"),
        "{}",
        stderr(&o)
    );
    // One too many is as wrong: a command accepted twice.
    let c = checkout();
    let o = c.run(&[("FAKE_HW_IOU_DELTA", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        stderr(&o).contains("17 active Ious for 16 commands sent"),
        "{}",
        stderr(&o)
    );
}

#[test]
fn a_command_sent_again_is_followed_to_its_acceptance() {
    // The fourteenth command is refused for its lane and signed again as number 1014.
    let c = checkout();
    let o = c.run(&[("FAKE_HW_RESIGN", "14")]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(
        c.calls().iter().any(|l| l.contains(&format!(
            "submission --participant http://127.0.0.1:7101 {:032x}",
            1014
        )) || l.contains(&format!(
            "submission --participant http://127.0.0.1:7103 {:032x}",
            1014
        ))),
        "{:?}",
        c.calls()
    );
    // A command that is never accepted fails the run.
    let c = checkout();
    let o = c.run(&[("FAKE_HW_OUTCOME", "E_AUTHORIZATION")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("was not accepted"), "{}", stderr(&o));
}

#[test]
fn the_stack_runs_with_a_batch_interval_that_leaves_commands_queued() {
    let c = checkout();
    let o = c.run(&[]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(
        c.calls()
            .iter()
            .any(|l| l == "env HW_BATCH_INTERVAL_MS=1000"),
        "{:?}",
        c.calls()
    );
    // It can be changed from the environment, and only that way.
    let c = checkout();
    let o = c.run(&[("RECOVERY_BATCH_INTERVAL_MS", "250")]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(
        c.calls()
            .iter()
            .any(|l| l == "env HW_BATCH_INTERVAL_MS=250")
    );
}

#[test]
fn stops_and_starts_participant_b_then_the_sequencer() {
    let c = checkout();
    let o = c.run(&[]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let calls = c.calls();
    let at = |needle: &str| {
        calls
            .iter()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("no call with {needle:?} in {calls:?}"))
    };
    let stop_b = at(" stop participant-b");
    let start_b = at(" start participant-b");
    let stop_seq = at(" stop sequencer");
    let start_seq = at(" start sequencer");
    assert!(stop_b < start_b && start_b < stop_seq && stop_seq < start_seq);
    // While b is down, commands go through a and c, never b.
    let during: Vec<&String> = calls[stop_b..start_b]
        .iter()
        .filter(|l| l.starts_with("hw iou issue"))
        .collect();
    assert!(!during.is_empty());
    assert!(
        during
            .iter()
            .all(|l| l.contains(":7101") || l.contains(":7103")),
        "{during:?}"
    );
    // b is sampled after it starts, and then a block goes through it.
    assert!(
        calls[start_b..stop_seq]
            .iter()
            .any(|l| l.starts_with("hw status --participant http://127.0.0.1:7102"))
    );
    assert!(
        calls[start_b..stop_seq]
            .iter()
            .any(|l| l.starts_with("hw iou issue") && l.contains(":7102"))
    );
    // Commands are in flight when the sequencer stops, and none is sent while it is down.
    assert!(
        calls[..stop_seq]
            .iter()
            .rev()
            .take(3)
            .any(|l| l.starts_with("hw iou issue"))
    );
    assert!(
        !calls[stop_seq..start_seq]
            .iter()
            .any(|l| l.starts_with("hw iou issue"))
    );
}

#[test]
fn tears_down_after_a_failure() {
    let cases: [(&str, &str); 4] = [
        ("FAKE_HW_BATCH_HEIGHTS", "1 3"),
        ("FAKE_HW_VANISH", "2"),
        ("FAKE_HW_IOU_DELTA", "-2"),
        ("FAKE_HW_DIGEST_C", "ff"),
    ];
    for (k, v) in cases {
        let c = checkout();
        let o = c.run(&[(k, v)]);
        assert_eq!(o.status.code(), Some(1), "{k}: {}", stderr(&o));
        let calls = c.calls();
        assert!(
            calls.last().unwrap().ends_with(" down -v"),
            "{k}: {calls:?}"
        );
        assert_eq!(
            calls.iter().filter(|l| l.ends_with(" down -v")).count(),
            1,
            "{k}"
        );
    }
    // A stack that does not come up is taken down too, and nothing is driven.
    let c = checkout();
    let o = c.run(&[("FAKE_UP_STATUS", "1")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(c.calls().last().unwrap().ends_with(" down -v"));
    assert!(!c.calls().iter().any(|l| l.starts_with("hw ")));
}

#[test]
fn script_starts_with_strict_mode() {
    let t = std::fs::read_to_string(repo_root().join("scripts/recovery.sh")).unwrap();
    assert_eq!(t.lines().next(), Some("#!/usr/bin/env bash"));
    let first = t
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
}

/// The calls made for one network case: those between its `up` and its `down`.
fn case_calls(c: &Checkout, case: &str) -> Vec<String> {
    let calls = c.calls();
    let project = format!("-recovery-{case} ");
    let first = calls
        .iter()
        .position(|l| l.contains(&project))
        .unwrap_or_else(|| panic!("no {case} case in {calls:?}"));
    let last = calls.iter().rposition(|l| l.contains(&project)).unwrap();
    calls[first..=last].to_vec()
}

fn at(calls: &[String], needle: &str) -> usize {
    calls
        .iter()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no call with {needle:?} in {calls:?}"))
}

#[test]
fn runs_the_participant_restart_reassignment_case() {
    let c = checkout();
    let o = c.run(&[]);
    assert_eq!(o.status.code(), Some(0), "{}\n{}", stdout(&o), stderr(&o));
    let calls = case_calls(&c, "pause");
    assert!(calls[0].contains("--env-file deploy/scenarios/S17.env"));
    assert!(calls[0].contains("-f deploy/compose.network.yaml"));
    let order = [
        at(&calls, "hw link --domain coop --peer main"),
        at(&calls, "hw iou issue"),
        at(&calls, "hw reassign --participant"),
        at(&calls, "hw reassignments"),
        at(&calls, " down -v"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    assert!(stdout(&o).contains("recovery: pause: assigned once, active on main only"));
    // A dropped connection, which is how a process that exits answers, is accepted too.
    let c = checkout();
    let o = c.run(&[("FAKE_HW_REASSIGN_STATUS", "1")]);
    assert!(stdout(&o).contains("recovery: pause: assigned once"));
}

#[test]
fn runs_the_main_sequencer_restart_case() {
    let c = checkout();
    let o = c.run(&[]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let calls = case_calls(&c, "target-down");
    assert!(!calls[0].contains("S17.env"), "{}", calls[0]);
    let order = [
        at(&calls, " stop sequencer-main"),
        at(&calls, "hw reassign --participant"),
        at(&calls, " start sequencer-main"),
        at(&calls, "hw reassignments"),
        at(&calls, " down -v"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    assert!(stdout(&o).contains("recovery: target-down: assigned once, active on main only"));
}

#[test]
fn fails_when_the_contract_is_active_on_two_domains() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_STILL_ON_COOP", "1")]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert!(
        stderr(&o).contains("listed 1 times on coop"),
        "{}",
        stderr(&o)
    );
    assert!(!stdout(&o).contains("recovery: ok"));
}

#[test]
fn fails_when_the_assign_is_accepted_twice() {
    let c = checkout();
    let o = c.run(&[("FAKE_HW_DECIDED_TWICE", "1")]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert!(stderr(&o).contains("2 times, not once"), "{}", stderr(&o));
}

#[test]
fn network_stacks_are_taken_down_on_failure() {
    for (k, v) in [
        ("FAKE_HW_DECIDED_TWICE", "1"),
        ("FAKE_HW_REASSIGN_STATUS", "0"),
    ] {
        let c = checkout();
        let o = c.run(&[(k, v)]);
        assert_eq!(o.status.code(), Some(1), "{k}: {}", stderr(&o));
        let last = c.calls().last().unwrap().clone();
        assert!(
            last.contains("-recovery-pause ") && last.ends_with(" down -v"),
            "{k}: {last}"
        );
    }
}

#[test]
fn runs_the_participant_restart_case_on_the_cnsa_domain() {
    let c = checkout();
    let o = c.run(&[]);
    assert_eq!(o.status.code(), Some(0), "{}\n{}", stdout(&o), stderr(&o));
    let calls = c.calls();
    let up = calls
        .iter()
        .position(|l| l.contains("-recovery-cnsa ") && l.contains(" up -d --wait"))
        .expect("the cnsa stack was not brought up");
    assert!(
        calls[up].contains("-f deploy/compose.cnsa.yaml"),
        "{}",
        calls[up]
    );
    let after: Vec<&String> = calls[up..].iter().collect();
    let order = |needle: &str| {
        after
            .iter()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("no {needle} in {after:?}"))
    };
    assert!(
        order(" stop participant-b") < order(" start participant-b")
            && order(" start participant-b") < order("-recovery-cnsa ") + after.len(),
        "{after:?}"
    );
    assert!(
        stdout(&o)
            .contains("recovery: cnsa: the restarted participant replayed to the same digest")
    );
    assert_eq!(stdout(&o).lines().last(), Some("recovery: ok"));
    assert!(
        calls
            .iter()
            .filter(|l| l.contains("-recovery-cnsa ") && l.contains(" down -v"))
            .count()
            == 1
    );
}

#[test]
fn cnsa_stack_is_taken_down_on_failure() {
    let c = checkout();
    // The restarted participant reports a version-1 genesis: the case fails.
    let o = c.run(&[("FAKE_HW_ALGS", "other")]);
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(
        stderr(&o).contains("does not report a version-2 genesis"),
        "{}",
        stderr(&o)
    );
    let calls = c.calls();
    let downs = calls
        .iter()
        .filter(|l| l.contains("-recovery-cnsa ") && l.contains(" down -v"))
        .count();
    assert_eq!(downs, 1, "{calls:?}");
    assert!(calls.last().unwrap().ends_with(" down -v"));
}
