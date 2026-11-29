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

/// A fake `cargo` that behaves as `FAKE_BLESS` says: `ok` writes two normalised
/// transcripts into the directory after `--transcripts`, `none` writes nothing and
/// succeeds, `fail` exits 1.
const FAKE_CARGO: &str = r#"#!/usr/bin/env bash
dir=""
while [ "$#" -gt 0 ]; do
  if [ "$1" = "--transcripts" ]; then dir="$2"; fi
  shift
done
case "${FAKE_BLESS:-ok}" in
  fail) echo "fake cargo: the demo failed" >&2; exit 1 ;;
  none) exit 0 ;;
  ok)
    printf '[S1] new first line\n[S1] PASS one\n' > "$dir/S1.norm.txt"
    printf '[S2] PASS two\n' > "$dir/S2.norm.txt"
    printf 'raw\n' > "$dir/S1.txt"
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
    fn run(&self, mode: &str) -> Output {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Command::new("bash")
            .arg(repo_root().join("scripts/bless-transcripts.sh"))
            .arg(self.root.path())
            .env("PATH", path)
            .env("FAKE_BLESS", mode)
            .output()
            .unwrap()
    }

    fn golden_dir(&self) -> PathBuf {
        self.root.path().join("docs").join("transcripts")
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
fn fails_when_the_demo_run_fails() {
    let fx = fixture();
    let o = fx.run("fail");
    assert!(!o.status.success());
    assert!(text(&o).contains("the demo run failed"), "{}", text(&o));
    assert!(!fx.golden_dir().exists());
}

#[test]
fn fails_when_no_transcript_was_produced() {
    let fx = fixture();
    let o = fx.run("none");
    assert!(!o.status.success());
    assert!(
        text(&o).contains("no normalised transcript"),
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
    std::fs::write(dir.join("S1.txt"), "[S1] old first line\n[S1] PASS one\n").unwrap();
    let o = fx.run("ok");
    assert!(o.status.success(), "{}", text(&o));
    let out = text(&o);
    assert!(out.contains("-[S1] old first line"), "{out}");
    assert!(out.contains("+[S1] new first line"), "{out}");
    assert!(out.contains("S2 is new"), "{out}");
    assert_eq!(
        std::fs::read_to_string(dir.join("S1.txt")).unwrap(),
        "[S1] new first line\n[S1] PASS one\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("S2.txt")).unwrap(),
        "[S2] PASS two\n"
    );
    let written = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(
        written, 2,
        "one golden per normalised transcript, no others"
    );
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
