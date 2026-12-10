// SPDX-License-Identifier: Apache-2.0

//! `scripts/evidence.sh` against stub sibling scripts and a fake `cargo` that plays
//! `hw-bench`: no scenario runs, no benchmark runs, nothing is measured.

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

/// A throwaway checkout with the script, stub `demo.sh` and `bench.sh`, a fake `cargo` and a
/// fake `docker` first on `PATH`.
struct Checkout {
    dir: tempfile::TempDir,
    bin: tempfile::TempDir,
    log: PathBuf,
}

fn checkout() -> Checkout {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::create_dir_all(root.join("docs/bench")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/evidence.sh"),
        root.join("scripts/evidence.sh"),
    )
    .unwrap();
    // The demo writes a transcript of each kind into out/transcripts, as demo.sh does.
    executable(
        &root.join("scripts/demo.sh"),
        "#!/usr/bin/env bash\n\
         echo \"demo $*\" >> \"$FAKE_STEP_LOG\"\n\
         [ \"${FAKE_FAIL:-}\" = demo ] && exit 1\n\
         mkdir -p out/transcripts\n\
         for id in S1 S2; do\n\
           echo \"[$id] line\" > out/transcripts/$id.txt\n\
           echo '{}' > out/transcripts/$id.json\n\
           echo \"[$id] normalised\" > out/transcripts/$id.norm.txt\n\
         done\n",
    );
    // Each full run writes a results file that says which run it is.
    executable(
        &root.join("scripts/bench.sh"),
        "#!/usr/bin/env bash\n\
         echo \"bench $*\" >> \"$FAKE_STEP_LOG\"\n\
         [ \"${FAKE_FAIL:-}\" = bench ] && exit 1\n\
         n=$(grep -c '^bench' \"$FAKE_STEP_LOG\")\n\
         mkdir -p out/bench\n\
         echo \"{\\\"run\\\": $n}\" > out/bench/results.json\n",
    );
    executable(
        &root.join("scripts/figures.sh"),
        "#!/usr/bin/env bash\n\
         echo \"figures $*\" >> \"$FAKE_STEP_LOG\"\n\
         [ \"${FAKE_FAIL:-}\" = figures ] && exit 1\n\
         mkdir -p out/figures\n\
         echo pdf > out/figures/one.pdf\n\
         echo png > out/figures/one.png\n",
    );
    let bin = tempfile::tempdir().unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-cargo.sh"),
        bin.path().join("cargo"),
    )
    .unwrap();
    executable(
        &bin.path().join("docker"),
        "#!/usr/bin/env bash\necho 27.3.1\n",
    );
    std::fs::set_permissions(
        bin.path().join("cargo"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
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
        cmd.arg(self.root().join("scripts/evidence.sh"))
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

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root().join(rel)).unwrap()
    }

    fn exists(&self, rel: &str) -> bool {
        self.root().join(rel).exists()
    }
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn stops_when_a_scenario_fails() {
    let c = checkout();
    let o = c.run(&[], &[("FAKE_FAIL", "demo")]);
    assert!(!o.status.success());
    // Nothing after the scenarios ran.
    assert!(
        c.calls().iter().all(|l| l.starts_with("demo")),
        "{:?}",
        c.calls()
    );
    assert!(!c.exists("out/evidence/bench/run-1.json"));
    assert!(!c.exists("docs/bench/RESULTS.md"));
}

#[test]
fn runs_the_full_benchmark_n_times_and_keeps_each_result() {
    let c = checkout();
    let o = c.run(&["--runs", "2"], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    let calls = c.calls();
    // The scenarios once, then the full benchmark twice (no --quick), in that order.
    assert_eq!(calls[0], "demo all");
    let benches: Vec<&String> = calls.iter().filter(|l| l.starts_with("bench")).collect();
    assert_eq!(benches.len(), 2);
    assert!(
        benches.iter().all(|l| l.trim_end() == "bench"),
        "{benches:?}"
    );
    // Each run's result is kept as the benchmark left it.
    assert_eq!(
        c.read("out/evidence/bench/run-1.json").trim(),
        r#"{"run": 1}"#
    );
    assert_eq!(
        c.read("out/evidence/bench/run-2.json").trim(),
        r#"{"run": 2}"#
    );
    assert!(!c.exists("out/evidence/bench/run-3.json"));
    // The transcripts are copied, unnormalised ones only.
    for f in ["S1.txt", "S1.json", "S2.txt", "S2.json"] {
        assert!(c.exists(&format!("out/evidence/transcripts/{f}")), "{f}");
    }
    assert!(!c.exists("out/evidence/transcripts/S1.norm.txt"));
    // The median, the report and the evidence come from those files.
    assert_eq!(
        c.read("out/evidence/bench/median.json").trim(),
        "fake median"
    );
    assert_eq!(c.read("docs/bench/RESULTS.md").trim(), "fake report");
    for f in ["machine.json", "slots.json", "EVIDENCE.md"] {
        assert!(c.exists(&format!("out/evidence/{f}")), "{f}");
    }
    // The default is three runs.
    let c = checkout();
    assert!(c.run(&[], &[]).status.success());
    assert_eq!(
        c.calls().iter().filter(|l| l.starts_with("bench")).count(),
        3
    );
}

#[test]
fn zero_runs_is_an_error() {
    for bad in ["0", "-1", "x", ""] {
        let c = checkout();
        let o = c.run(&["--runs", bad], &[]);
        assert_eq!(o.status.code(), Some(2), "{bad:?}");
        assert!(stderr(&o).contains("--runs"), "{}", stderr(&o));
        assert!(c.calls().is_empty(), "{bad:?}: nothing runs");
    }
    // A flag it does not know, and --runs without a value, are usage errors too.
    let c = checkout();
    assert_eq!(c.run(&["--frobnicate"], &[]).status.code(), Some(2));
    assert_eq!(c.run(&["--runs"], &[]).status.code(), Some(2));
    assert!(c.calls().is_empty());
}

#[test]
fn exits_nonzero_when_a_slot_is_empty() {
    let c = checkout();
    let o = c.run(&[], &[("FAKE_HW_BENCH_FAIL", "evidence")]);
    assert!(!o.status.success());
    // It got that far: the benchmarks ran and the median and report were made.
    assert_eq!(
        c.calls().iter().filter(|l| l.starts_with("bench")).count(),
        3
    );
    assert!(c.exists("out/evidence/bench/median.json"));
    // And no evidence was written, nor baselines.
    assert!(!c.exists("out/evidence/slots.json"));
    assert!(!c.exists("docs/bench/thresholds.toml"));
    // A failing benchmark stops it earlier.
    let c = checkout();
    assert!(!c.run(&[], &[("FAKE_FAIL", "bench")]).status.success());
    assert!(!c.exists("out/evidence/bench/median.json"));
    // So does a failing median.
    let c = checkout();
    assert!(
        !c.run(&[], &[("FAKE_HW_BENCH_FAIL", "median")])
            .status
            .success()
    );
    assert!(!c.exists("out/evidence/slots.json"));
}

#[test]
fn baselines_are_written_only_with_the_flag() {
    let c = checkout();
    std::fs::write(c.root().join("docs/bench/thresholds.toml"), "committed\n").unwrap();
    let o = c.run(&["--runs", "1"], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(c.read("docs/bench/thresholds.toml"), "committed\n");
    assert!(!c.calls().iter().any(|l| l.contains("thresholds")));

    let o = c.run(&["--runs", "1", "--write-baselines"], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(
        c.read("docs/bench/thresholds.toml").trim(),
        "fake thresholds"
    );
    // The baselines come from the median file.
    let t = checkout();
    assert!(
        t.run(&["--runs", "1", "--write-baselines"], &[])
            .status
            .success()
    );
    assert_eq!(
        t.read("docs/bench/thresholds.toml").trim(),
        "fake thresholds"
    );
    // A failing baseline step fails the run.
    let f = checkout();
    let o = f.run(
        &["--runs", "1", "--write-baselines"],
        &[("FAKE_HW_BENCH_FAIL", "thresholds")],
    );
    assert!(!o.status.success());
}

#[test]
fn starts_from_an_empty_output_directory() {
    let c = checkout();
    let stale = c.root().join("out/evidence");
    std::fs::create_dir_all(stale.join("bench")).unwrap();
    std::fs::write(stale.join("stale.txt"), "old").unwrap();
    std::fs::write(stale.join("bench/run-9.json"), "{}").unwrap();
    let o = c.run(&["--runs", "1"], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(!c.exists("out/evidence/stale.txt"));
    assert!(!c.exists("out/evidence/bench/run-9.json"));
    assert!(c.exists("out/evidence/bench/run-1.json"));
}

#[test]
fn evidence_copies_the_figures() {
    let c = checkout();
    let o = c.run(&["--runs", "1"], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(
        c.calls()
            .iter()
            .filter(|l| l.trim_end() == "figures")
            .count(),
        1
    );
    assert_eq!(c.read("out/evidence/figures/one.pdf").trim(), "pdf");
    assert_eq!(c.read("out/evidence/figures/one.png").trim(), "png");
    // A figure that does not render stops the run before any benchmark.
    let c = checkout();
    assert!(!c.run(&[], &[("FAKE_FAIL", "figures")]).status.success());
    assert!(!c.calls().iter().any(|l| l.starts_with("bench")));
    assert!(!c.exists("out/evidence/slots.json"));
}

#[test]
fn evidence_exports_both_tables_as_markdown_and_csv() {
    let c = checkout();
    let o = c.run(&["--runs", "2"], &[]);
    assert!(o.status.success(), "{}", stderr(&o));
    for name in [
        "profiles.md",
        "profiles.csv",
        "after-quantum-day.md",
        "after-quantum-day.csv",
    ] {
        assert_eq!(
            c.read(&format!("out/evidence/{name}")).trim(),
            format!("fake {name}")
        );
    }
    // The tables come from the median and the runs, after the median is made.
    let calls = c.calls();
    let median = calls.iter().position(|l| l.contains("-- median")).unwrap();
    let profiles = calls
        .iter()
        .position(|l| l.contains("-- profiles"))
        .expect("the profiles command ran");
    assert!(median < profiles, "{calls:?}");
    assert!(calls[profiles].contains("--median out/evidence/bench/median.json"));
    assert!(calls[profiles].contains("out/evidence/bench/run-1.json"));
    assert!(calls[profiles].contains("out/evidence/bench/run-2.json"));
    // A failing export fails the run and leaves no slots.
    let c = checkout();
    let o = c.run(&[], &[("FAKE_HW_BENCH_FAIL", "profiles")]);
    assert!(!o.status.success());
    assert!(!c.exists("out/evidence/slots.json"));
}

#[test]
fn script_starts_with_strict_mode() {
    let t = std::fs::read_to_string(repo_root().join("scripts/evidence.sh")).unwrap();
    assert_eq!(t.lines().next(), Some("#!/usr/bin/env bash"));
    let first = t
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
}
