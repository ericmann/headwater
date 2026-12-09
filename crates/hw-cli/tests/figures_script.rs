// SPDX-License-Identifier: Apache-2.0

//! `scripts/figures.sh` against a fake `docker`: nothing is pulled and nothing is rendered.
//! The fake writes a file of the asked kind; the environment makes it misbehave.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn executable(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// The fake renderer. A PNG gets a header whose width is `FAKE_WIDTH` (800 by default)
/// times the `-s` scale, capped by `FAKE_MAX_WIDTH`. `FAKE_SKIP` and `FAKE_SMALL` name an
/// output file that is not written, or written under one kilobyte.
const DOCKER: &str = r#"#!/usr/bin/env bash
echo "docker $*" >> "$FAKE_STEP_LOG"
args=("$@")
input="" output="" host="" scale=1
for ((i = 0; i < ${#args[@]}; i++)); do
  case "${args[$i]}" in
    -i) input="${args[$((i + 1))]}" ;;
    -o) output="${args[$((i + 1))]}" ;;
    -v) host="${args[$((i + 1))]%%:*}" ;;
    -s) scale="${args[$((i + 1))]}" ;;
  esac
done
input="$host/${input#/data/}"
output="$host/${output#/data/}"
name="${output##*/}"
if grep -q BROKEN "$input"; then
  echo "Parse error" >&2
  exit 1
fi
[ "${FAKE_SKIP:-}" = "$name" ] && exit 0
size=4096
[ "${FAKE_SMALL:-}" = "$name" ] && size=1000
byte() { printf "\\$(printf '%03o' "$1")"; }
if [[ "$name" == *.png ]]; then
  width=$((${FAKE_WIDTH:-800} * scale))
  max="${FAKE_MAX_WIDTH:-100000}"
  [ "$width" -gt "$max" ] && width="$max"
  {
    head -c 16 /dev/zero
    byte $((width >> 24 & 255))
    byte $((width >> 16 & 255))
    byte $((width >> 8 & 255))
    byte $((width & 255))
    head -c $((size - 20)) /dev/zero
  } >"$output"
else
  head -c "$size" /dev/zero >"$output"
fi
"#;

struct Checkout {
    dir: tempfile::TempDir,
    bin: tempfile::TempDir,
    log: PathBuf,
}

/// A throwaway checkout with the script, the file it reads the image pin from, two figure
/// sources and the fake `docker` first on `PATH`.
fn checkout() -> Checkout {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::create_dir_all(root.join("docs/figures")).unwrap();
    for script in ["figures.sh", "check-docs.sh"] {
        std::fs::copy(
            repo_root().join("scripts").join(script),
            root.join("scripts").join(script),
        )
        .unwrap();
    }
    for name in ["one", "two"] {
        std::fs::write(
            root.join(format!("docs/figures/{name}.mmd")),
            "flowchart LR\n  a --> b\n",
        )
        .unwrap();
    }
    let bin = tempfile::tempdir().unwrap();
    executable(&bin.path().join("docker"), DOCKER);
    let log = root.join("steps.log");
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
        cmd.arg(self.root().join("scripts/figures.sh"))
            .args(args)
            .current_dir(self.root())
            .env("PATH", path)
            .env("FAKE_STEP_LOG", &self.log);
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

    fn exists(&self, rel: &str) -> bool {
        self.root().join(rel).exists()
    }
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn renders_pdf_and_png_for_every_source() {
    let c = checkout();
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    for f in ["one.pdf", "one.png", "two.pdf", "two.png"] {
        assert!(c.exists(&format!("out/figures/{f}")), "{f}");
    }
    let calls = c.calls();
    // The image is the one check-docs.sh pins, on a white background.
    let pin = std::fs::read_to_string(repo_root().join("scripts/check-docs.sh")).unwrap();
    let image = pin
        .lines()
        .find_map(|l| l.strip_prefix("MERMAID_IMAGE=\""))
        .and_then(|l| l.strip_suffix('"'))
        .unwrap();
    assert!(
        calls
            .iter()
            .all(|l| l.contains(image) && l.contains("-b white")),
        "{calls:?}"
    );
    // 800 pixels is too narrow, so the PNG is rendered again at three times the size.
    assert!(
        calls
            .iter()
            .any(|l| l.contains("/data/one.png") && l.contains("-s 3")),
        "{calls:?}"
    );
    // A named source is the only one rendered.
    let c = checkout();
    let o = c.run(&["docs/figures/two.mmd"], &[("FAKE_WIDTH", "2400")]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(c.exists("out/figures/two.png") && !c.exists("out/figures/one.png"));
    // Already wide enough: no second PNG render.
    assert_eq!(c.calls().len(), 2, "{:?}", c.calls());
}

#[test]
fn fails_when_an_output_is_missing() {
    for missing in ["one.pdf", "one.png"] {
        let c = checkout();
        // A leftover from an earlier run does not count as output.
        std::fs::create_dir_all(c.root().join("out/figures")).unwrap();
        std::fs::write(c.root().join("out/figures").join(missing), vec![0u8; 4096]).unwrap();
        let o = c.run(&[], &[("FAKE_SKIP", missing)]);
        assert!(!o.status.success(), "{missing}");
        assert!(stderr(&o).contains(missing), "{}", stderr(&o));
        assert!(!c.exists(&format!("out/figures/{missing}")), "{missing}");
        // The other source is still rendered.
        assert!(c.exists("out/figures/two.pdf"));
    }
    // A source that does not parse yields no output.
    let c = checkout();
    std::fs::write(c.root().join("docs/figures/one.mmd"), "BROKEN\n").unwrap();
    let o = c.run(&[], &[]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("one.mmd"), "{}", stderr(&o));
}

#[test]
fn fails_when_an_output_is_under_one_kilobyte() {
    for small in ["two.pdf", "two.png"] {
        let c = checkout();
        let o = c.run(&[], &[("FAKE_SMALL", small)]);
        assert!(!o.status.success(), "{small}");
        assert!(
            stderr(&o).contains(small) && stderr(&o).contains("1024"),
            "{}",
            stderr(&o)
        );
    }
}

#[test]
fn fails_when_a_png_is_too_narrow() {
    let c = checkout();
    let o = c.run(&[], &[("FAKE_MAX_WIDTH", "1999")]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("1999 pixels"), "{}", stderr(&o));
}

#[test]
fn fails_when_no_source_is_found() {
    let c = checkout();
    for name in ["one", "two"] {
        std::fs::remove_file(c.root().join(format!("docs/figures/{name}.mmd"))).unwrap();
    }
    let o = c.run(&[], &[]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("no figure source"), "{}", stderr(&o));
    assert!(c.calls().is_empty(), "{:?}", c.calls());
    // A named file that does not exist is an error too.
    assert!(!c.run(&["docs/figures/none.mmd"], &[]).status.success());
}

#[test]
fn script_starts_with_strict_mode() {
    let t = std::fs::read_to_string(repo_root().join("scripts/figures.sh")).unwrap();
    assert_eq!(t.lines().next(), Some("#!/usr/bin/env bash"));
    let first = t
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
}
