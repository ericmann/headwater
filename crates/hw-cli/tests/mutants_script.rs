// SPDX-License-Identifier: Apache-2.0

//! `scripts/mutants.sh` against a fake `cargo` that plays `cargo mutants`: no mutant is
//! generated or tested.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A throwaway checkout holding a copy of the script, and a fake `cargo`.
struct Checkout {
    dir: tempfile::TempDir,
    bin: tempfile::TempDir,
    log: PathBuf,
}

fn checkout() -> Checkout {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/mutants.sh"),
        root.join("scripts/mutants.sh"),
    )
    .unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cargo = bin.path().join("cargo");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-cargo.sh"),
        &cargo,
    )
    .unwrap();
    std::fs::set_permissions(&cargo, std::fs::Permissions::from_mode(0o755)).unwrap();
    let log = root.join("calls.log");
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
        cmd.arg(self.root().join("scripts/mutants.sh"))
            .args(args)
            .env("PATH", path)
            .env("FAKE_STEP_LOG", &self.log)
            .env_remove("MUTANTS_SCOPE");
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

    fn write_table(&self, body: &str) {
        let dir = self.root().join("docs").join("testing");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mutants.md"), body).unwrap();
    }
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

const TABLE: &str = "# Mutants\n\n## Survivors\n\n| File | Mutation | Why |\n|---|---|---|\n| a.rs | x | y |\n\n\
## Killed by new tests\n\n| File | Mutation | Test |\n|---|---|---|\n\
| crates/hw-ledger/src/a.rs | replace f -> bool with true | rule_6_1_01_x |\n\
| crates/hw-types/src/canon.rs | replace || with && in g | canon_y |\n\n\
## Equivalent\n\n| File | Mutation | Reason |\n|---|---|---|\n| z.rs | q | r |\n";

#[test]
fn installs_the_pinned_version_when_absent() {
    let c = checkout();
    let o = c.run(&["--list"], &[]);
    assert!(o.status.success(), "{}", text(&o));
    let installs: Vec<String> = c
        .calls()
        .into_iter()
        .filter(|l| l.starts_with("cargo install"))
        .collect();
    assert_eq!(installs.len(), 1, "{:?}", c.calls());
    assert!(
        installs[0].contains("cargo-mutants --version"),
        "{}",
        installs[0]
    );
    assert!(installs[0].ends_with("--locked"), "{}", installs[0]);

    // With the pinned version present nothing is installed.
    let script = std::fs::read_to_string(repo_root().join("scripts/mutants.sh")).unwrap();
    let pinned = script
        .lines()
        .find_map(|l| l.strip_prefix("version=\""))
        .and_then(|l| l.strip_suffix('"'))
        .unwrap()
        .to_string();
    let c = checkout();
    let o = c.run(&["--list"], &[("FAKE_MUTANTS_VERSION", &pinned)]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(!c.calls().iter().any(|l| l.starts_with("cargo install")));
}

#[test]
fn list_prints_a_count_per_package_and_runs_nothing() {
    let c = checkout();
    let o = c.run(&["--list"], &[("FAKE_MUTANTS_LIST", "7")]);
    let out = text(&o);
    for pkg in ["hw-types", "hw-ledger", "hw-contracts", "hw-crypto"] {
        assert!(out.contains(&format!("{pkg}: 7")), "{out}");
    }
    assert!(
        !c.calls().iter().any(|l| l.contains("-o ")),
        "no run: {:?}",
        c.calls()
    );
}

#[test]
fn full_run_fails_when_no_mutant_was_generated() {
    let c = checkout();
    let ok = c.run(&[], &[("FAKE_MUTANTS_VERSION", "x")]);
    // The fake writes three caught mutants by default.
    assert!(ok.status.success(), "{}", text(&ok));
    assert!(
        text(&ok).contains("3 caught, 0 missed, 0 timeout, 0 unviable"),
        "{}",
        text(&ok)
    );

    let c = checkout();
    let o = c.run(
        &[],
        &[("FAKE_MUTANTS_VERSION", "x"), ("FAKE_MUTANTS_CAUGHT", "0")],
    );
    assert!(!o.status.success());
    assert!(text(&o).contains("no mutant was generated"), "{}", text(&o));
}

#[test]
fn full_run_covers_the_four_packages_and_the_lane_key_file() {
    let c = checkout();
    let o = c.run(
        &[],
        &[("FAKE_MUTANTS_VERSION", "x"), ("FAKE_MUTANTS_MISSED", "2")],
    );
    // Survivors are a result, not a failure.
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("3 caught, 2 missed"), "{}", text(&o));
    let run = c.calls().into_iter().find(|l| l.contains(" -o ")).unwrap();
    for needle in [
        "crates/hw-types/src/**/*.rs",
        "crates/hw-ledger/src/**/*.rs",
        "crates/hw-contracts/src/**/*.rs",
        "crates/hw-crypto/src/lane_key.rs",
        "--test-package hw-types",
        "--test-package hw-contracts",
        "--test-package hw-ledger",
        "--test-package hw-crypto",
        "--timeout 120",
        "--jobs 2",
    ] {
        assert!(run.contains(needle), "{needle} is not in {run}");
    }
}

#[test]
fn restricted_scope_is_passed_through() {
    let c = checkout();
    let o = c.run(
        &[],
        &[
            ("FAKE_MUTANTS_VERSION", "x"),
            ("MUTANTS_SCOPE", "restricted"),
            ("MUTANTS_TIMEOUT_SECS", "33"),
            ("MUTANTS_JOBS", "5"),
        ],
    );
    assert!(o.status.success(), "{}", text(&o));
    let run = c.calls().into_iter().find(|l| l.contains(" -o ")).unwrap();
    assert!(run.contains("crates/hw-ledger/src/**/*.rs"), "{run}");
    assert!(run.contains("crates/hw-types/src/canon.rs"), "{run}");
    assert!(!run.contains("hw-contracts/src"), "{run}");
    assert!(!run.contains("lane_key.rs"), "{run}");
    assert!(
        run.contains("--timeout 33") && run.contains("--jobs 5"),
        "{run}"
    );
}

#[test]
fn check_fails_when_the_killed_table_is_missing_or_empty() {
    // No file at all.
    let c = checkout();
    let o = c.run(&["--check"], &[("FAKE_MUTANTS_VERSION", "x")]);
    assert!(!o.status.success());
    assert!(text(&o).contains("mutants.md is missing"), "{}", text(&o));

    // A file without the heading.
    c.write_table(
        "# Mutants\n\n## Survivors\n\n| File | Mutation | Why |\n|---|---|---|\n| a | b | c |\n",
    );
    let o = c.run(&["--check"], &[("FAKE_MUTANTS_VERSION", "x")]);
    assert!(!o.status.success());
    assert!(text(&o).contains("no rows under"), "{}", text(&o));

    // The heading with an empty table.
    c.write_table("## Killed by new tests\n\n| File | Mutation | Test |\n|---|---|---|\n");
    let o = c.run(&["--check"], &[("FAKE_MUTANTS_VERSION", "x")]);
    assert!(!o.status.success());
    assert!(text(&o).contains("no rows under"), "{}", text(&o));
    assert!(
        !c.calls().iter().any(|l| l.contains(" -F ")),
        "nothing was run"
    );
}

/// The lines cargo-mutants would write for the two rows of `TABLE`.
const CAUGHT_A: &str = "crates/hw-ledger/src/a.rs:10:5: replace f -> bool with true";
const CAUGHT_B: &str = "crates/hw-types/src/canon.rs:20:5: replace || with && in g";

fn list(dir: &Path, name: &str, lines: &[&str]) -> String {
    let path = dir.join(name);
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    path.display().to_string()
}

#[test]
fn check_passes_when_every_listed_mutant_is_caught() {
    let c = checkout();
    c.write_table(TABLE);
    let caught = list(&c.root(), "caught.list", &[CAUGHT_A, CAUGHT_B]);
    let o = c.run(
        &["--check"],
        &[
            ("FAKE_MUTANTS_VERSION", "x"),
            ("FAKE_MUTANTS_CAUGHT_LIST", &caught),
        ],
    );
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("2 mutants caught"), "{}", text(&o));
    // One run covers both rows, each by a regex that allows any line and column and
    // keeps the mutation text literal (the pipes are escaped).
    let runs: Vec<String> = c
        .calls()
        .into_iter()
        .filter(|l| l.contains(" -F "))
        .collect();
    assert_eq!(runs.len(), 1, "{runs:?}");
    let run = &runs[0];
    assert!(run.contains("-f crates/hw-ledger/src/a.rs"), "{run}");
    assert!(run.contains("-f crates/hw-types/src/canon.rs"), "{run}");
    assert!(
        run.contains(":[0-9]+:[0-9]+: replace f -> bool with true$)"),
        "{run}"
    );
    assert!(run.contains("replace \\|\\| with && in g$)"), "{run}");
}

#[test]
fn check_fails_when_a_listed_mutant_is_missed() {
    let c = checkout();
    c.write_table(TABLE);
    let caught = list(&c.root(), "caught.list", &[CAUGHT_A]);
    let missed = list(&c.root(), "missed.list", &[CAUGHT_B]);
    let o = c.run(
        &["--check"],
        &[
            ("FAKE_MUTANTS_VERSION", "x"),
            ("FAKE_MUTANTS_CAUGHT_LIST", &caught),
            ("FAKE_MUTANTS_MISSED_LIST", &missed),
        ],
    );
    assert!(!o.status.success());
    let out = text(&o);
    assert!(
        out.contains(
            "not caught (missed or timed out): crates/hw-types/src/canon.rs: replace || with && in g"
        ),
        "{out}"
    );
    // The other listed mutant is still reported as caught.
    assert!(out.contains("caught: crates/hw-ledger/src/a.rs"), "{out}");
}

#[test]
fn check_fails_when_a_listed_mutant_was_not_generated() {
    let c = checkout();
    c.write_table(TABLE);
    // Only one of the two rows exists in the source any more.
    let caught = list(&c.root(), "caught.list", &[CAUGHT_A]);
    let o = c.run(
        &["--check"],
        &[
            ("FAKE_MUTANTS_VERSION", "x"),
            ("FAKE_MUTANTS_CAUGHT_LIST", &caught),
        ],
    );
    assert!(!o.status.success());
    assert!(
        text(&o).contains("no such mutant was generated): crates/hw-types/src/canon.rs"),
        "{}",
        text(&o)
    );
}

#[test]
fn script_starts_with_strict_mode() {
    let t = std::fs::read_to_string(repo_root().join("scripts/mutants.sh")).unwrap();
    assert_eq!(t.lines().next(), Some("#!/usr/bin/env bash"));
    let first = t
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
}

#[test]
fn reassign_scope_mutates_only_the_0_3_files() {
    let c = checkout();
    let o = c.run(
        &[],
        &[("FAKE_MUTANTS_VERSION", "x"), ("MUTANTS_SCOPE", "reassign")],
    );
    assert!(o.status.success(), "{}", text(&o));
    let run = c.calls().into_iter().find(|l| l.contains(" -o ")).unwrap();
    for needle in [
        "-f crates/hw-ledger/src/{links,reassign}.rs",
        "-f crates/hw-contracts/src/{swap,interpreter,iou,treasury,proposal}.rs",
        // Whole files for three of them, single functions of the rest.
        "--re (links|reassign|swap)\\.rs:|reassigners|Renew|fetch",
    ] {
        assert!(run.contains(needle), "{needle} is not in {run}");
    }
    for absent in ["**", "hw-types/src", "lane_key.rs"] {
        assert!(!run.contains(absent), "{absent} is in {run}");
    }
}

#[test]
fn algorithms_scope_mutates_only_the_0_4_files() {
    let c = checkout();
    let o = c.run(
        &[],
        &[
            ("FAKE_MUTANTS_VERSION", "x"),
            ("MUTANTS_SCOPE", "algorithms"),
        ],
    );
    assert!(o.status.success(), "{}", text(&o));
    let run = c.calls().into_iter().find(|l| l.contains(" -o ")).unwrap();
    for needle in [
        "-f crates/hw-ledger/src/{quantum_day,identity,links,submission,reassign,state}.rs",
        "-f crates/hw-types/src/genesis.rs",
        // Whole files for three of them, single functions of the rest.
        "--re (quantum_day|identity|links)\\.rs:|(submission|reassign)\\.rs:.*(quantum_day_check|lane_retired|assign)|state\\.rs:.*genesis_state_params|genesis\\.rs:.*(DomainParams|ParamsError|row_of|rows_of)",
    ] {
        assert!(run.contains(needle), "{needle} is not in {run}");
    }
    for absent in ["**", "canon.rs", "lane_key.rs", "crates/hw-contracts"] {
        assert!(!run.contains(absent), "{absent} is in {run}");
    }
}
