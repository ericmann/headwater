// SPDX-License-Identifier: Apache-2.0

//! `scripts/soak.sh` against a fake `cargo` that plays the simulation binary: nothing is
//! built and no seed runs.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A throwaway checkout holding a copy of the script, and a fake `cargo` first on `PATH`
/// that logs its arguments, prints `FAKE_SOAK_OUTPUT` and exits with `FAKE_SOAK_STATUS`.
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
        repo_root().join("scripts/soak.sh"),
        root.join("scripts/soak.sh"),
    )
    .unwrap();
    let bin = tempfile::tempdir().unwrap();
    let cargo = bin.path().join("cargo");
    std::fs::write(
        &cargo,
        "#!/usr/bin/env bash\n\
         echo \"cargo $*\" >> \"${FAKE_STEP_LOG:?}\"\n\
         if [ -n \"${FAKE_SOAK_OUTPUT:-}\" ]; then printf '%b\\n' \"$FAKE_SOAK_OUTPUT\"; fi\n\
         exit \"${FAKE_SOAK_STATUS:-0}\"\n",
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
        cmd.arg(self.root().join("scripts/soak.sh"))
            .args(args)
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
}

#[test]
fn exits_with_the_status_of_the_simulation() {
    let c = checkout();
    let o = c.run(
        &[],
        &[
            ("FAKE_SOAK_OUTPUT", "soak: 4 seeds, 0 failed"),
            ("FAKE_SOAK_STATUS", "0"),
        ],
    );
    assert_eq!(o.status.code(), Some(0));
    // The binary's output reaches the caller.
    assert!(String::from_utf8_lossy(&o.stdout).contains("soak: 4 seeds, 0 failed"));

    let o = c.run(
        &[],
        &[
            (
                "FAKE_SOAK_OUTPUT",
                "seed=3 invariant=I1 step=- height=2: x\\nsoak: 4 seeds, 1 failed",
            ),
            ("FAKE_SOAK_STATUS", "1"),
        ],
    );
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stdout).contains("seed=3"));

    let o = c.run(
        &[],
        &[
            ("FAKE_SOAK_OUTPUT", "soak: 4 seeds, 2 failed"),
            ("FAKE_SOAK_STATUS", "7"),
        ],
    );
    assert_eq!(o.status.code(), Some(7));
}

#[test]
fn fails_when_no_seed_ran() {
    let c = checkout();
    // The binary reports zero seeds and still exits zero.
    let o = c.run(
        &[],
        &[
            ("FAKE_SOAK_OUTPUT", "soak: 0 seeds, 0 failed"),
            ("FAKE_SOAK_STATUS", "0"),
        ],
    );
    assert_ne!(o.status.code(), Some(0));
    // No report at all.
    let o = c.run(&[], &[("FAKE_SOAK_STATUS", "0")]);
    assert_ne!(o.status.code(), Some(0));
    // A last line that is not the report.
    let o = c.run(
        &[],
        &[
            ("FAKE_SOAK_OUTPUT", "soak: 4 seeds, 0 failed\\ndone"),
            ("FAKE_SOAK_STATUS", "0"),
        ],
    );
    assert_ne!(o.status.code(), Some(0));
    // A failing binary keeps its own status even without a report.
    let o = c.run(&[], &[("FAKE_SOAK_STATUS", "3")]);
    assert_eq!(o.status.code(), Some(3));
}

#[test]
fn passes_seeds_and_from_through() {
    let c = checkout();
    let ok = [("FAKE_SOAK_OUTPUT", "soak: 5 seeds, 0 failed")];
    let o = c.run(&["--seeds", "5", "--from", "9"], &ok);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        c.calls(),
        vec!["cargo run --release --locked -q -p hw-sim --bin hw-sim -- soak --seeds 5 --from 9"]
    );
    // Without flags it passes none: the count comes from the binary's configuration.
    let c = checkout();
    let o = c.run(&[], &ok);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        c.calls(),
        vec!["cargo run --release --locked -q -p hw-sim --bin hw-sim -- soak"]
    );
    // Anything else is a usage error and runs nothing.
    let c = checkout();
    let o = c.run(&["--frobnicate"], &ok);
    assert_eq!(o.status.code(), Some(2));
    assert!(c.calls().is_empty());
}

#[test]
fn script_starts_with_strict_mode() {
    let t = std::fs::read_to_string(repo_root().join("scripts/soak.sh")).unwrap();
    assert_eq!(t.lines().next(), Some("#!/usr/bin/env bash"));
    let first = t
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
}
