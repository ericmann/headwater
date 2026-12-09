// SPDX-License-Identifier: Apache-2.0

//! `scripts/bless-transcripts.sh` against a fake `cargo` and a fixture root.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A fake `cargo`. `demo --list` prints three legacy ids, two ids after S21 and one
/// compose-only id. A demo run behaves as `FAKE_BLESS` says: `ok` writes a normalised
/// transcript for every id it was given, `none` writes nothing and succeeds, `fail`
/// exits 1.
const FAKE_CARGO: &str = r#"#!/usr/bin/env bash
while [ "$#" -gt 0 ] && [ "$1" != "demo" ]; do shift; done
shift
if [ "${1:-}" = "--list" ]; then
  printf 'S1\tone\nS2\ttwo\nS13\tthirteen\nS17\tseventeen\tcompose-only\nS21\ttwentyone\tin-process\nS22\ttwentytwo\nS23\ttwentythree\tin-process\nS24\ttwentyfour\tcompose-only\n'
  exit 0
fi
dir=""
ids=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --transcripts) dir="$2"; shift ;;
    --*) ;;
    *) ids+=("$1") ;;
  esac
  shift
done
case "${FAKE_BLESS:-ok}" in
  fail) echo "fake cargo: the demo failed" >&2; exit 1 ;;
  none) exit 0 ;;
  ok)
    for id in "${ids[@]}"; do
      printf '[%s] new first line\n[%s] PASS\n' "$id" "$id" > "$dir/$id.norm.txt"
      printf 'raw\n' > "$dir/$id.txt"
    done
    ;;
esac
"#;

struct Fixture {
    root: tempfile::TempDir,
    bin: tempfile::TempDir,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cargo = bin.path().join("cargo");
    std::fs::write(&cargo, FAKE_CARGO).unwrap();
    std::fs::set_permissions(&cargo, std::fs::Permissions::from_mode(0o755)).unwrap();
    Fixture { root, bin }
}

impl Fixture {
    fn run(&self, mode: &str, args: &[&str]) -> Output {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Command::new("bash")
            .arg(repo_root().join("scripts/bless-transcripts.sh"))
            .arg("--root")
            .arg(self.root.path())
            .args(args)
            .env("PATH", path)
            .env("FAKE_BLESS", mode)
            .output()
            .unwrap()
    }

    fn golden_dir(&self) -> PathBuf {
        self.root.path().join("docs").join("transcripts")
    }

    /// The golden file names written, sorted.
    fn written(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.golden_dir()) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn refuses_a_legacy_id_without_the_flag() {
    let fx = fixture();
    for id in ["S1", "s12", "S13", "s21"] {
        let o = fx.run("ok", &["S22", id]);
        assert_eq!(o.status.code(), Some(2), "{}", text(&o));
        let want = format!(
            "bless-transcripts: refusing legacy id {} (S1 to S21 are the regression test)",
            id.to_uppercase()
        );
        assert!(text(&o).contains(&want), "{}", text(&o));
        assert!(fx.written().is_empty());
    }
}

#[test]
fn refuses_s13_to_s21_without_the_flag() {
    let fx = fixture();
    for n in 13..=21 {
        let id = format!("S{n}");
        let o = fx.run("ok", &[&id]);
        assert_eq!(o.status.code(), Some(2), "{id}: {}", text(&o));
        let want = format!(
            "bless-transcripts: refusing legacy id {id} (S1 to S21 are the regression test)"
        );
        assert!(text(&o).contains(&want), "{}", text(&o));
        assert!(fx.written().is_empty());
    }
    // S22 is not legacy.
    let o = fx.run("ok", &["S22"]);
    assert!(o.status.success(), "{}", text(&o));
}

#[test]
fn allow_legacy_blesses_a_legacy_id() {
    let fx = fixture();
    let o = fx.run("ok", &["--allow-legacy", "S1"]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(fx.written(), ["S1.txt"]);
}

#[test]
fn without_ids_blesses_only_ids_after_s21() {
    let fx = fixture();
    let o = fx.run("ok", &[]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(fx.written(), ["S22.txt", "S23.txt"]);
}

#[test]
fn without_ids_skips_compose_only_ids() {
    let fx = fixture();
    let o = fx.run("ok", &["--allow-legacy"]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(
        fx.written(),
        [
            "S1.txt", "S13.txt", "S2.txt", "S21.txt", "S22.txt", "S23.txt"
        ]
    );
}

#[test]
fn from_copies_named_ids_from_a_directory() {
    let fx = fixture();
    let run = tempfile::tempdir().unwrap();
    std::fs::write(run.path().join("S24.norm.txt"), "[S24] from compose\n").unwrap();
    // `fail` proves nothing is run.
    let from = run.path().to_str().unwrap();
    let o = fx.run("fail", &["--from", from, "S24"]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(fx.written(), ["S24.txt"]);
    assert_eq!(
        std::fs::read_to_string(fx.golden_dir().join("S24.txt")).unwrap(),
        "[S24] from compose\n"
    );
    let o = fx.run("fail", &["--from", from, "S24", "S25"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
}

#[test]
fn from_without_ids_is_a_usage_error() {
    let fx = fixture();
    let run = tempfile::tempdir().unwrap();
    let o = fx.run("ok", &["--from", run.path().to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(fx.written().is_empty());
}

#[test]
fn fails_when_the_demo_run_fails() {
    let fx = fixture();
    let o = fx.run("fail", &["S22"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o).contains("the demo run failed"), "{}", text(&o));
    assert!(!fx.golden_dir().exists());
}

#[test]
fn fails_when_a_named_id_produced_no_transcript() {
    let fx = fixture();
    let o = fx.run("none", &["S22"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        text(&o).contains("S22 produced no normalised transcript"),
        "{}",
        text(&o)
    );
    assert!(!fx.golden_dir().exists());
}

#[test]
fn writes_one_golden_per_scenario_under_the_given_root() {
    let fx = fixture();
    // An existing golden with a different first line: the script prints the diff.
    let dir = fx.golden_dir();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("S22.txt"), "[S22] old first line\n[S22] PASS\n").unwrap();
    let o = fx.run("ok", &["S22", "S23"]);
    assert!(o.status.success(), "{}", text(&o));
    let out = text(&o);
    assert!(out.contains("-[S22] old first line"), "{out}");
    assert!(out.contains("+[S22] new first line"), "{out}");
    assert!(out.contains("S23 is new"), "{out}");
    assert!(out.contains("wrote 2 files, 2 changed"), "{out}");
    assert_eq!(
        std::fs::read_to_string(dir.join("S22.txt")).unwrap(),
        "[S22] new first line\n[S22] PASS\n"
    );
    assert_eq!(fx.written(), ["S22.txt", "S23.txt"]);
}

#[test]
fn script_starts_with_strict_mode() {
    let t = std::fs::read_to_string(repo_root().join("scripts/bless-transcripts.sh")).unwrap();
    assert_eq!(t.lines().next(), Some("#!/usr/bin/env bash"));
    let first = t
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
}
