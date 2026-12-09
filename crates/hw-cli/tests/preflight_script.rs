// SPDX-License-Identifier: Apache-2.0

//! `scripts/preflight.sh` against a fake `cargo` and stub sibling scripts: nothing
//! real is built, started or downloaded.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A throwaway checkout holding the script under test, stub sibling scripts that log
/// their arguments, and a fake `cargo` first on `PATH`.
struct Checkout {
    dir: tempfile::TempDir,
    bin: tempfile::TempDir,
    log: PathBuf,
}

fn executable(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn checkout() -> Checkout {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::copy(
        repo_root().join("scripts/preflight.sh"),
        root.join("scripts/preflight.sh"),
    )
    .unwrap();
    // Stubs: log "<name> <args>" and fail when FAKE_FAIL names them.
    for name in [
        "check-headers",
        "check-deps",
        "check-vectors",
        "check-docs",
        "figures",
        "demo",
        "smoke",
        "recovery",
        "soak",
        "bench",
        "mutants",
    ] {
        executable(
            &root.join(format!("scripts/{name}.sh")),
            &format!(
                "#!/usr/bin/env bash\necho \"{name} $*\" >> \"$FAKE_STEP_LOG\"\n\
                 [ \"${{FAKE_FAIL:-}}\" = \"{name}\" ] && exit 1\nexit 0\n"
            ),
        );
    }
    let bin = tempfile::tempdir().unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-cargo.sh"),
        bin.path().join("cargo-base"),
    )
    .unwrap();
    std::fs::set_permissions(
        bin.path().join("cargo-base"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    // `cargo`: `tour build` fails when FAKE_TOUR_FAIL is 1; everything else is the fixture.
    executable(
        &bin.path().join("cargo"),
        "#!/usr/bin/env bash\n\
         if [ \"${FAKE_TOUR_FAIL:-}\" = 1 ] && [[ \" $* \" == *\" tour build \"* ]]; then\n\
           echo \"cargo $*\" >> \"$FAKE_STEP_LOG\"\n\
           echo \"fake hw: tour build failed\" >&2\n\
           exit 1\n\
         fi\n\
         exec \"$(dirname \"$0\")/cargo-base\" \"$@\"\n",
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
        cmd.arg(self.root().join("scripts/preflight.sh"))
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

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

/// The summary lines: `preflight: <step> <verdict...>` for the seventeen steps.
fn summary(out: &str) -> Vec<String> {
    const NAMES: [&str; 17] = [
        "typecheck",
        "fmt",
        "clippy",
        "headers",
        "deps",
        "test",
        "vectors",
        "docs",
        "figures",
        "demo",
        "smoke",
        "recovery",
        "soak",
        "bench",
        "bench-check",
        "tour",
        "mutants",
    ];
    NAMES
        .iter()
        .map(|n| {
            out.lines()
                .rev()
                .find(|l| {
                    l.strip_prefix(&format!("preflight: {n} "))
                        .is_some_and(|rest| {
                            rest.starts_with("PASS")
                                || rest.starts_with("FAIL")
                                || rest.starts_with("SKIPPED")
                        })
                })
                .unwrap_or_else(|| panic!("no summary line for {n} in:\n{out}"))
                .to_string()
        })
        .collect()
}

#[test]
fn last_line_is_pass_when_every_step_passes() {
    let c = checkout();
    let o = c.run(&["--bench", "--full"], &[]);
    let out = stdout(&o);
    assert!(o.status.success(), "{out}");
    assert_eq!(out.lines().last(), Some("preflight: PASS"));
    assert!(summary(&out).iter().all(|l| l.contains(" PASS ")));
}

#[test]
fn stops_at_the_first_failure_and_names_the_step() {
    let c = checkout();
    let o = c.run(&[], &[("FAKE_CARGO_FAIL", "clippy")]);
    let out = stdout(&o);
    assert_eq!(o.status.code(), Some(1), "{out}");
    assert_eq!(out.lines().last(), Some("preflight: FAIL clippy"));
    // Nothing after clippy ran.
    assert!(!c.calls().iter().any(|l| l.starts_with("check-headers")));
    assert!(
        !c.calls()
            .iter()
            .any(|l| l == "cargo test --workspace --locked")
    );
}

#[test]
fn steps_after_a_failure_are_printed_as_skipped() {
    let c = checkout();
    let o = c.run(&[], &[("FAKE_CARGO_FAIL", "fmt")]);
    let s = summary(&stdout(&o));
    assert!(s[0].contains(" PASS "));
    assert!(s[1].contains(" FAIL "));
    for line in &s[2..8] {
        assert!(line.ends_with("SKIPPED (after failure)"), "{line}");
    }
}

#[test]
fn quick_runs_nothing_after_test() {
    let c = checkout();
    let o = c.run(&["--quick", "--bench"], &[]);
    let out = stdout(&o);
    assert!(o.status.success(), "{out}");
    let s = summary(&out);
    assert!(s[5].contains(" PASS "));
    assert!(s[6].contains(" PASS "), "{}", s[6]);
    assert!(s[9].ends_with("SKIPPED (--quick)"), "{}", s[9]);
    assert!(s[10].ends_with("SKIPPED (--quick)"), "{}", s[10]);
    assert!(s[11].ends_with("SKIPPED (--quick)"), "{}", s[11]);
    assert!(s[12].ends_with("SKIPPED (--quick)"), "{}", s[12]);
    assert!(s[13].ends_with("SKIPPED (--quick)"), "{}", s[13]);
    assert!(!c.calls().iter().any(|l| l.starts_with("demo")));
    assert!(!c.calls().iter().any(|l| l.starts_with("smoke")));
    assert!(!c.calls().iter().any(|l| l.starts_with("recovery")));
    assert!(!c.calls().iter().any(|l| l.starts_with("soak")));
    assert!(!c.calls().iter().any(|l| l.starts_with("bench")));
    assert_eq!(out.lines().last(), Some("preflight: PASS"));
}

#[test]
fn no_docker_skips_compose_steps_and_says_so() {
    let c = checkout();
    let o = c.run(&["--no-docker", "--bench"], &[]);
    let out = stdout(&o);
    assert!(o.status.success(), "{out}");
    let s = summary(&out);
    assert!(s[9].ends_with("SKIPPED (--no-docker)"), "{}", s[9]);
    assert!(s[13].ends_with("SKIPPED (--no-docker)"), "{}", s[13]);
    assert!(!c.calls().iter().any(|l| l.starts_with("demo")));
}

#[test]
fn recovery_step_follows_smoke_and_is_skipped_without_docker() {
    let c = checkout();
    let o = c.run(&["--no-docker"], &[]);
    let out = stdout(&o);
    assert!(o.status.success(), "{out}");
    let s = summary(&out);
    assert!(s[11].ends_with("SKIPPED (--no-docker)"), "{}", s[11]);
    assert!(!c.calls().iter().any(|l| l.starts_with("recovery")));

    // With docker it runs after smoke and before soak, with no arguments, and its failure
    // names it.
    let c = checkout();
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let s = summary(&stdout(&o));
    assert!(
        s[10].contains(" PASS ") && s[11].contains(" PASS "),
        "{s:?}"
    );
    let calls = c.calls();
    let at = |name: &str| calls.iter().position(|l| l.starts_with(name)).unwrap();
    assert!(
        at("smoke") < at("recovery") && at("recovery") < at("soak"),
        "{calls:?}"
    );
    assert!(calls.iter().any(|l| l.trim_end() == "recovery"));
    let c = checkout();
    let o = c.run(&[], &[("FAKE_FAIL", "recovery")]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(stdout(&o).lines().last(), Some("preflight: FAIL recovery"));
    // --quick leaves it out, and a smoke failure stops the run before it.
    let c = checkout();
    let o = c.run(&["--quick"], &[]);
    assert!(summary(&stdout(&o))[11].ends_with("SKIPPED (--quick)"));
    let c = checkout();
    let o = c.run(&[], &[("FAKE_FAIL", "smoke")]);
    assert!(summary(&stdout(&o))[11].ends_with("SKIPPED (after failure)"));
    assert!(!c.calls().iter().any(|l| l.starts_with("recovery")));
}

#[test]
fn smoke_step_is_skipped_without_docker() {
    let c = checkout();
    let o = c.run(&["--no-docker"], &[]);
    let out = stdout(&o);
    assert!(o.status.success(), "{out}");
    let s = summary(&out);
    assert!(s[10].ends_with("SKIPPED (--no-docker)"), "{}", s[10]);
    assert!(!c.calls().iter().any(|l| l.starts_with("smoke")));

    // With docker it runs after demo, with no arguments, and its failure names it.
    let c = checkout();
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    assert!(summary(&stdout(&o))[10].contains(" PASS "));
    let calls = c.calls();
    let at = |name: &str| calls.iter().position(|l| l.starts_with(name)).unwrap();
    assert!(
        at("demo") < at("smoke") && at("smoke") < at("soak"),
        "{calls:?}"
    );
    assert!(calls.iter().any(|l| l.trim_end() == "smoke"));
    let c = checkout();
    let o = c.run(&[], &[("FAKE_FAIL", "smoke")]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(stdout(&o).lines().last(), Some("preflight: FAIL smoke"));
    // --quick leaves it out.
    let c = checkout();
    let o = c.run(&["--quick"], &[]);
    assert!(summary(&stdout(&o))[10].ends_with("SKIPPED (--quick)"));
}

#[test]
fn soak_step_runs_without_docker() {
    let c = checkout();
    let o = c.run(&["--no-docker"], &[]);
    let out = stdout(&o);
    assert!(o.status.success(), "{out}");
    let s = summary(&out);
    assert!(s[9].ends_with("SKIPPED (--no-docker)"), "{}", s[9]);
    assert!(s[12].contains(" PASS "), "{}", s[12]);
    // It comes after demo and runs the script with no arguments: the seed count is the
    // binary's configuration, not the script's.
    let calls = c.calls();
    assert!(calls.iter().any(|l| l.trim_end() == "soak"), "{calls:?}");

    // A failing soak fails the run and names the step.
    let c = checkout();
    let o = c.run(&["--no-docker"], &[("FAKE_FAIL", "soak")]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(stdout(&o).lines().last(), Some("preflight: FAIL soak"));
    // --quick leaves it out.
    let c = checkout();
    let o = c.run(&["--quick"], &[]);
    assert!(summary(&stdout(&o))[12].ends_with("SKIPPED (--quick)"));
    assert!(!c.calls().iter().any(|l| l.starts_with("soak")));
}

#[test]
fn bench_step_runs_only_with_the_bench_flag() {
    let c = checkout();
    let o = c.run(&[], &[]);
    let s = summary(&stdout(&o));
    assert!(s[9].contains(" PASS "), "{}", s[9]);
    assert!(s[13].ends_with("SKIPPED (no --bench)"), "{}", s[13]);
    assert!(!c.calls().iter().any(|l| l.starts_with("bench")));

    let c = checkout();
    let o = c.run(&["--bench"], &[]);
    assert!(o.status.success());
    assert!(c.calls().iter().any(|l| l == "bench --quick"));
}

#[test]
fn scenarios_flag_reaches_demo_sh() {
    let c = checkout();
    let o = c.run(&["--scenarios", "S1 S4"], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    assert!(
        c.calls().iter().any(|l| l == "demo S1 S4"),
        "{:?}",
        c.calls()
    );

    let c = checkout();
    c.run(&[], &[]);
    assert!(c.calls().iter().any(|l| l == "demo all"), "{:?}", c.calls());
}

#[test]
fn a_skipped_step_is_never_printed_as_passed() {
    let c = checkout();
    let o = c.run(&["--quick", "--no-docker"], &[]);
    let out = stdout(&o);
    for line in out.lines() {
        if line.contains("SKIPPED") {
            assert!(!line.contains("PASS"), "{line}");
        }
    }
    let s = summary(&out);
    assert!(s[9].contains("SKIPPED") && !s[9].contains("PASS"));
    assert!(s[13].contains("SKIPPED") && !s[13].contains("PASS"));
}

#[test]
fn unknown_flag_is_a_usage_error() {
    let c = checkout();
    let o = c.run(&["--frobnicate"], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("usage:"));
    assert!(c.calls().is_empty());
}

#[test]
fn prints_one_line_per_step_with_a_duration() {
    let c = checkout();
    let o = c.run(&["--bench", "--full"], &[]);
    let out = stdout(&o);
    let s = summary(&out);
    assert_eq!(s.len(), 17);
    for line in &s {
        let last = line.split_whitespace().last().unwrap();
        assert!(
            last.ends_with('s') && last[..last.len() - 1].parse::<u64>().is_ok(),
            "{line}"
        );
    }
}

#[test]
fn vectors_step_runs_offline_under_quick() {
    let c = checkout();
    let o = c.run(&["--quick"], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    assert!(
        c.calls().iter().any(|l| l == "check-vectors --offline"),
        "{:?}",
        c.calls()
    );
    assert!(!c.calls().iter().any(|l| l == "check-vectors "));
    let s = summary(&stdout(&o));
    assert!(s[6].contains(" PASS "), "{}", s[6]);
}

#[test]
fn vectors_step_runs_online_in_a_full_run() {
    let c = checkout();
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    // The stub logs "check-vectors " followed by its (empty) arguments.
    assert!(
        c.calls().iter().any(|l| l.trim_end() == "check-vectors"),
        "{:?}",
        c.calls()
    );
    assert!(!c.calls().iter().any(|l| l.contains("--offline")));
}

#[test]
fn mutants_step_runs_only_under_full() {
    let c = checkout();
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let s = summary(&stdout(&o));
    assert!(s[16].ends_with("SKIPPED (no --full)"), "{}", s[16]);
    assert!(!c.calls().iter().any(|l| l.starts_with("mutants")));

    let c = checkout();
    let o = c.run(&["--full"], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let s = summary(&stdout(&o));
    assert!(s[16].contains(" PASS "), "{}", s[16]);
    assert!(
        c.calls().iter().any(|l| l == "mutants --check"),
        "{:?}",
        c.calls()
    );

    // A failing re-check fails the run and names the step.
    let c = checkout();
    let o = c.run(&["--full"], &[("FAKE_FAIL", "mutants")]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(stdout(&o).lines().last(), Some("preflight: FAIL mutants"));
}

#[test]
fn mutants_step_is_skipped_under_quick_even_with_full() {
    let c = checkout();
    let o = c.run(&["--quick", "--full"], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let s = summary(&stdout(&o));
    assert!(s[16].ends_with("SKIPPED (--quick)"), "{}", s[16]);
    assert!(!c.calls().iter().any(|l| l.starts_with("mutants")));
}

#[test]
fn bench_check_follows_bench_and_shares_its_skips() {
    // With --bench and docker it runs right after bench, on the quick results and the
    // committed thresholds.
    let c = checkout();
    let o = c.run(&["--bench"], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let s = summary(&stdout(&o));
    assert!(
        s[13].contains(" PASS ") && s[14].contains(" PASS "),
        "{s:?}"
    );
    let calls = c.calls();
    let at = |needle: &str| calls.iter().position(|l| l.contains(needle)).unwrap();
    assert!(at("bench --quick") < at("hw-bench -- check"), "{calls:?}");
    let check = calls
        .iter()
        .find(|l| l.contains("hw-bench -- check"))
        .unwrap();
    assert_eq!(
        check,
        "cargo run --locked -q -p hw-bench --bin hw-bench -- check --results out/bench/quick/results.json --thresholds docs/bench/thresholds.toml"
    );

    // It is skipped for every reason bench is, and under the same wording.
    for (args, reason) in [
        (vec![], "SKIPPED (no --bench)"),
        (vec!["--bench", "--quick"], "SKIPPED (--quick)"),
        (vec!["--bench", "--no-docker"], "SKIPPED (--no-docker)"),
    ] {
        let c = checkout();
        let o = c.run(&args, &[]);
        let s = summary(&stdout(&o));
        assert!(s[13].ends_with(reason), "{args:?}: {}", s[13]);
        assert!(s[14].ends_with(reason), "{args:?}: {}", s[14]);
        assert!(!c.calls().iter().any(|l| l.contains("hw-bench -- check")));
    }

    // A failing check fails the run and names the step; a failing bench stops it first.
    let c = checkout();
    let o = c.run(&["--bench"], &[("FAKE_CARGO_FAIL", "run")]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        stdout(&o).lines().last(),
        Some("preflight: FAIL bench-check")
    );
    let c = checkout();
    let o = c.run(&["--bench"], &[("FAKE_FAIL", "bench")]);
    assert_eq!(stdout(&o).lines().last(), Some("preflight: FAIL bench"));
    assert!(summary(&stdout(&o))[14].ends_with("SKIPPED (after failure)"));
}

#[test]
fn tour_step_follows_bench_check() {
    let c = checkout();
    let o = c.run(&["--bench"], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let s = summary(&stdout(&o));
    assert!(s[14].contains(" PASS "), "{}", s[14]);
    assert!(s[15].contains(" PASS "), "{}", s[15]);
    assert!(s[15].starts_with("preflight: tour "));
    let calls = c.calls();
    let at = |needle: &str| calls.iter().position(|l| l.contains(needle)).unwrap();
    assert!(
        at("hw-bench -- check") < at("hw-cli --bin hw -- tour build"),
        "{calls:?}"
    );
    let tour = calls.iter().find(|l| l.contains("tour build")).unwrap();
    // It builds from the transcripts and the quick results this run produced.
    assert_eq!(
        tour,
        "cargo run --locked -q -p hw-cli --bin hw -- tour build --storyboard docs/video/storyboard.toml --transcripts out/transcripts --bench out/bench/quick/results.json --claims docs/CLAIMS.md -o out/tour/tour.json"
    );
    // A failing tour build fails the run and names the step; mutants is skipped after it.
    let c = checkout();
    let o = c.run(&["--bench", "--full"], &[("FAKE_TOUR_FAIL", "1")]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert_eq!(stdout(&o).lines().last(), Some("preflight: FAIL tour"));
    assert!(summary(&stdout(&o))[16].ends_with("SKIPPED (after failure)"));
}

#[test]
fn tour_step_is_skipped_with_a_reason_without_bench() {
    for (args, reason) in [
        (vec![], "SKIPPED (no --bench)"),
        (vec!["--bench", "--quick"], "SKIPPED (--quick)"),
        (vec!["--bench", "--no-docker"], "SKIPPED (--no-docker)"),
        (
            vec!["--bench", "--scenarios", "S1 S2 S5 S6 S8 S10 S11"],
            "SKIPPED (--scenarios lacks S12)",
        ),
        (
            vec!["--bench", "--scenarios", "S1"],
            "SKIPPED (--scenarios lacks S2)",
        ),
    ] {
        let c = checkout();
        let o = c.run(&args, &[]);
        let s = summary(&stdout(&o));
        assert!(s[15].ends_with(reason), "{args:?}: {}", s[15]);
        assert!(
            !c.calls().iter().any(|l| l.contains("tour build")),
            "{args:?}"
        );
    }
    // Naming every tour scenario, in any order and with others, keeps the step.
    let c = checkout();
    let o = c.run(
        &["--bench", "--scenarios", "S12 S11 S10 S8 S6 S5 S2 S1 S3"],
        &[],
    );
    let s = summary(&stdout(&o));
    assert!(s[15].contains(" PASS "), "{}", s[15]);
}

#[test]
fn docs_step_follows_vectors() {
    let c = checkout();
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let s = summary(&stdout(&o));
    assert!(s[6].starts_with("preflight: vectors "), "{}", s[6]);
    assert!(s[7].starts_with("preflight: docs "), "{}", s[7]);
    assert!(s[7].contains(" PASS "), "{}", s[7]);
    let calls = c.calls();
    let at = |needle: &str| calls.iter().position(|l| l.starts_with(needle)).unwrap();
    assert!(at("check-vectors") < at("check-docs"), "{calls:?}");
    assert!(at("check-docs") < at("demo"), "{calls:?}");
    // With compose it runs the default runner, with no arguments.
    assert_eq!(calls[at("check-docs")].trim_end(), "check-docs");
    // It is a late step: --quick skips it. A failure fails the run and names the step.
    let c = checkout();
    let o = c.run(&["--quick"], &[]);
    assert!(summary(&stdout(&o))[7].ends_with("SKIPPED (--quick)"));
    assert!(!c.calls().iter().any(|l| l.starts_with("check-docs")));
    let c = checkout();
    let o = c.run(&[], &[("FAKE_FAIL", "check-docs")]);
    assert_eq!(stdout(&o).lines().last(), Some("preflight: FAIL docs"));
    assert!(summary(&stdout(&o))[9].ends_with("SKIPPED (after failure)"));
}

#[test]
fn docs_step_uses_npx_without_docker() {
    let c = checkout();
    let o = c.run(&["--no-docker"], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let s = summary(&stdout(&o));
    // The docs step still runs, but through npx; the compose steps are skipped.
    assert!(s[7].contains(" PASS "), "{}", s[7]);
    assert!(s[9].ends_with("SKIPPED (--no-docker)"), "{}", s[9]);
    let docs = c
        .calls()
        .into_iter()
        .find(|l| l.starts_with("check-docs"))
        .unwrap();
    assert_eq!(docs.trim_end(), "check-docs --runner npx");
}

#[test]
fn figures_step_follows_docs() {
    let c = checkout();
    let o = c.run(&[], &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let s = summary(&stdout(&o));
    assert!(s[7].starts_with("preflight: docs "), "{}", s[7]);
    assert!(s[8].starts_with("preflight: figures "), "{}", s[8]);
    assert!(s[8].contains(" PASS "), "{}", s[8]);
    let calls = c.calls();
    let at = |needle: &str| calls.iter().position(|l| l.starts_with(needle)).unwrap();
    assert!(at("check-docs") < at("figures"), "{calls:?}");
    assert!(at("figures") < at("demo"), "{calls:?}");
    // It renders every source, so it takes no argument.
    assert_eq!(calls[at("figures")].trim_end(), "figures");
    // A late step that needs the container: --quick and --no-docker skip it.
    for flag in ["--quick", "--no-docker"] {
        let c = checkout();
        let o = c.run(&[flag], &[]);
        assert!(summary(&stdout(&o))[8].ends_with(&format!("SKIPPED ({flag})")));
        assert!(!c.calls().iter().any(|l| l.starts_with("figures")));
    }
    let c = checkout();
    let o = c.run(&[], &[("FAKE_FAIL", "figures")]);
    assert_eq!(stdout(&o).lines().last(), Some("preflight: FAIL figures"));
    assert!(summary(&stdout(&o))[9].ends_with("SKIPPED (after failure)"));
}
