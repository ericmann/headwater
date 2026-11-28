// SPDX-License-Identifier: Apache-2.0

//! `scripts/tour.sh` against stub sibling scripts and a fake `cargo` that plays
//! `hw tour build`: no scenario runs, nothing is measured, no tour is really built.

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

struct Checkout {
    dir: tempfile::TempDir,
    bin: tempfile::TempDir,
    log: PathBuf,
}

/// A throwaway checkout with the script, stub `demo.sh` and `bench.sh`, and a fake `cargo`
/// first on `PATH`. The fake `cargo` logs its arguments and, for `tour build ... -o <file>`,
/// writes the file (unless FAKE_TOUR_FAIL is 1 or FAKE_TOUR_NO_FILE is 1).
fn checkout() -> Checkout {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/tour.sh"),
        root.join("scripts/tour.sh"),
    )
    .unwrap();
    executable(
        &root.join("scripts/demo.sh"),
        "#!/usr/bin/env bash\n\
         echo \"demo $*\" >> \"$FAKE_STEP_LOG\"\n\
         [ \"${FAKE_FAIL:-}\" = demo ] && exit 1\n\
         exit 0\n",
    );
    executable(
        &root.join("scripts/bench.sh"),
        "#!/usr/bin/env bash\n\
         echo \"bench $*\" >> \"$FAKE_STEP_LOG\"\n\
         [ \"${FAKE_FAIL:-}\" = bench ] && exit 1\n\
         mkdir -p out/bench/quick\n\
         echo '{\"quick\": true}' > out/bench/quick/results.json\n",
    );
    let bin = tempfile::tempdir().unwrap();
    executable(
        &bin.path().join("cargo"),
        "#!/usr/bin/env bash\n\
         echo \"cargo $*\" >> \"$FAKE_STEP_LOG\"\n\
         [ \"${FAKE_TOUR_FAIL:-}\" = 1 ] && exit 1\n\
         [ \"${FAKE_TOUR_NO_FILE:-}\" = 1 ] && exit 0\n\
         args=(\"$@\")\n\
         for ((i = 0; i < ${#args[@]}; i++)); do\n\
           if [ \"${args[$i]}\" = -o ]; then\n\
             mkdir -p \"$(dirname \"${args[$((i + 1))]}\")\"\n\
             echo '{\"scenes\": []}' > \"${args[$((i + 1))]}\"\n\
           fi\n\
         done\n",
    );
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
        cmd.arg(self.root().join("scripts/tour.sh"))
            .args(args)
            .env("PATH", path)
            .env("FAKE_STEP_LOG", &self.log)
            .env("HW_GIT_COMMIT", "abc1234");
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

    fn write(&self, rel: &str, text: &str) {
        let p = self.root().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn exists(&self, rel: &str) -> bool {
        self.root().join(rel).exists()
    }
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn build_call(c: &Checkout) -> String {
    c.calls()
        .into_iter()
        .find(|l| l.contains("tour build"))
        .unwrap_or_else(|| panic!("no tour build in {:?}", c.calls()))
}

#[test]
fn runs_the_tour_scenarios_in_order() {
    let c = checkout();
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    // SPEC 6.6's seven in its order, with S5 added after S2 for scene four.
    assert_eq!(c.calls()[0], "demo S1 S2 S5 S6 S10 S8 S11 S12");
    // The build runs last, on the storyboard, the transcripts and the claims.
    let build = build_call(&c);
    assert_eq!(c.calls().last(), Some(&build));
    for part in [
        "-p hw-cli --bin hw -- tour build",
        "--storyboard docs/video/storyboard.toml",
        "--transcripts out/transcripts",
        "--claims docs/CLAIMS.md",
        "-o out/tour/tour.json",
    ] {
        assert!(build.contains(part), "{part} missing from {build}");
    }
    assert!(c.exists("out/tour/tour.json"));
}

#[test]
fn reuses_a_full_result_of_the_current_commit() {
    let c = checkout();
    c.write(
        "out/bench/results.json",
        "{\n  \"machine\": {\n    \"commit\": \"abc1234\"\n  },\n  \"quick\": false\n}\n",
    );
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(
        !c.calls().iter().any(|l| l.starts_with("bench")),
        "{:?}",
        c.calls()
    );
    assert!(build_call(&c).contains("--bench out/bench/results.json"));
}

#[test]
fn runs_the_quick_benchmark_otherwise() {
    // No results at all.
    let c = checkout();
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    let calls = c.calls();
    assert!(calls.contains(&"bench --quick".to_string()), "{calls:?}");
    assert!(build_call(&c).contains("--bench out/bench/quick/results.json"));
    // The benchmark runs after the scenarios and before the build.
    let at = |needle: &str| calls.iter().position(|l| l.contains(needle)).unwrap();
    assert!(at("demo") < at("bench") && at("bench") < at("tour build"));
    // A full run of another commit, a quick run of this one, and an empty file do not count.
    for text in [
        "{\"machine\": {\"commit\": \"other99\"}, \"quick\": false}",
        "{\"machine\": {\"commit\": \"abc1234\"}, \"quick\": true}",
        "",
    ] {
        let c = checkout();
        c.write("out/bench/results.json", text);
        let o = c.run(&[], &[]);
        assert!(o.status.success(), "{}", stderr(&o));
        assert!(
            c.calls().contains(&"bench --quick".to_string()),
            "{text:?}: {:?}",
            c.calls()
        );
        assert!(build_call(&c).contains("--bench out/bench/quick/results.json"));
    }
}

#[test]
fn fails_when_the_build_fails() {
    let c = checkout();
    let o = c.run(&[], &[("FAKE_TOUR_FAIL", "1")]);
    assert!(!o.status.success());
    assert!(!c.exists("out/tour/tour.json"));
    // A failing scenario or benchmark stops it before the build.
    for failing in ["demo", "bench"] {
        let c = checkout();
        let o = c.run(&[], &[("FAKE_FAIL", failing)]);
        assert!(!o.status.success(), "{failing}");
        assert!(
            !c.calls().iter().any(|l| l.contains("tour build")),
            "{failing}: {:?}",
            c.calls()
        );
    }
}

#[test]
fn fails_when_no_tour_file_was_written() {
    let c = checkout();
    let o = c.run(&[], &[("FAKE_TOUR_NO_FILE", "1")]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("out/tour/tour.json"), "{}", stderr(&o));
    // A tour file left by an earlier run does not stand in for this one.
    let c = checkout();
    c.write("out/tour/tour.json", "{\"scenes\": []}");
    let o = c.run(&[], &[("FAKE_TOUR_NO_FILE", "1")]);
    assert!(!o.status.success());
    assert!(!c.exists("out/tour/tour.json"));
    // An empty file is as bad as none.
    let c = checkout();
    let o = c.run(&[], &[("FAKE_TOUR_NO_FILE", "1")]);
    assert!(!o.status.success());
}

#[test]
fn an_argument_is_a_usage_error() {
    let c = checkout();
    let o = c.run(&["--now"], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(c.calls().is_empty());
}

#[test]
fn script_starts_with_strict_mode() {
    let text = std::fs::read_to_string(repo_root().join("scripts/tour.sh")).unwrap();
    let first = text.lines().find(|l| !l.is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
    assert!(text.starts_with("#!/usr/bin/env bash\n"));
}
