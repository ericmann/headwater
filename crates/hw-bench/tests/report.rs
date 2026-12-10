// SPDX-License-Identifier: Apache-2.0

use hw_bench::median::reduce;
use hw_bench::model::Results;
use hw_bench::report::{render, render_side_by_side};
use std::process::Command;

const FIXTURE: &str = include_str!("fixtures/results.json");

fn fixture() -> Results {
    Results::from_json(FIXTURE).expect("the fixture is a results file")
}

#[test]
fn report_has_nine_measurement_sections() {
    let report = render(&fixture());
    for n in 1..=9 {
        let heading = format!("## Measurement {n}:");
        assert_eq!(
            report.matches(&heading).count(),
            1,
            "measurement {n} appears once"
        );
    }
    assert_eq!(report.matches("\n## Measurement ").count(), 9);
}

#[test]
fn report_shows_scheme_sizes_and_docker_version() {
    let report = render(&fixture());
    assert!(report.contains("| Docker server version | 27.3.1 |"));
    let start = report
        .find("### Key and signature sizes per scheme")
        .unwrap();
    let body = &report[start..report.find("## Measurement 2:").unwrap()];
    for row in [
        "| slh-dsa-sha2-128s | 32 | 7856 |",
        "| ml-dsa-65 | 1952 | 3309 |",
        "| p256 | 33 | 64 |",
        "| ed25519 | 32 | 64 |",
        "| ml-dsa-44 | 1312 | 2420 |",
        "| falcon-512 | 897 | 666 |",
    ] {
        assert!(body.contains(row), "{row} is missing from {body}");
    }
    // The table sits under measurement 1 and adds no tenth numbered section.
    assert_eq!(report.matches("\n## Measurement ").count(), 9);
    // A results file without the table says so, and says nothing is measured.
    let mut r = fixture();
    r.schemes = None;
    let report = render(&r);
    assert!(report.contains("Scheme sizes were not taken in this run."));
    assert!(!report.contains("| falcon-512 | 897 |"));
    // The version of a file that predates the field reads as unknown.
    r.machine.docker_server_version = "unknown".into();
    assert!(render(&r).contains("| Docker server version | unknown |"));
}

#[test]
fn report_states_machine_and_commit() {
    let report = render(&fixture());
    assert!(report.contains("Fixture CPU 9000"));
    assert!(report.contains("6.1.0-fixture"));
    assert!(report.contains("17179869184"));
    assert!(report.contains("400000/100000 microseconds"));
    assert!(report.contains("abc1234"));
    // Every measured section carries the machine and the commit: the nine measurements
    // domain scaling, accumulating authorization and the two reassignment sections.
    assert_eq!(
        report
            .matches("*Machine: Fixture CPU 9000; 8 cores; commit abc1234.*")
            .count(),
        19
    );
}

#[test]
fn report_labels_arithmetic_rows() {
    let report = render(&fixture());
    for heading in ["Measurement 8:", "Measurement 9:"] {
        let start = report.find(heading).unwrap();
        let body = &report[start..];
        let end = body[1..].find("\n## ").map_or(body.len(), |i| i + 1);
        let body = &body[..end];
        assert!(body.contains("arithmetic"), "{heading}");
        // Each table row carries the label.
        let rows: Vec<&str> = body
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("---") && !l.contains("| kind"))
            .collect();
        assert!(!rows.is_empty());
        assert!(
            rows.iter().all(|r| r.contains("arithmetic")),
            "{heading}: {rows:?}"
        );
    }
}

#[test]
fn report_states_one_machine_one_node_reference_implementations() {
    let report = render(&fixture());
    assert!(report.contains("one machine"));
    assert!(report.contains("one ordering node"));
    assert!(report.contains("Rust reference implementations"));
    assert!(report.trim_end().ends_with("optimised implementations."));
}

#[test]
fn missing_measurement_is_marked_not_measured() {
    let mut r = fixture();
    r.e2e = None;
    r.merkle = Some(Vec::new());
    r.sizes = None;
    let report = render(&r);
    // All nine sections are still there, and the three absent ones say so, as do the
    // four later sections the fixture predates.
    assert_eq!(report.matches("\n## Measurement ").count(), 9);
    assert_eq!(report.matches("not measured in this run").count(), 7);
    // Nothing is invented for them.
    let end = report.find("## Measurement 5:").unwrap();
    let from = report.find("## Measurement 4:").unwrap();
    // Only the section itself: the `cnsa` table that follows has rows of its own.
    let four = &report[from..report[from + 1..]
        .find("\n## ")
        .map_or(end, |i| from + 1 + i)];
    assert!(!four.contains("| headwater"));
    // An entirely empty file renders every section as not measured.
    let empty = render(&Results::default());
    assert_eq!(empty.matches("not measured in this run").count(), 19);
}

/// The numeric tokens of a line: digit runs with an optional fraction.
fn numbers(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            out.push(chars[start..i].iter().collect());
        } else {
            i += 1;
        }
    }
    out
}

#[test]
fn every_number_in_report_appears_in_results_json() {
    let report = render(&fixture());
    let mut checked = 0;
    for l in report.lines().filter(|l| !l.starts_with('#')) {
        for n in numbers(l) {
            assert!(
                FIXTURE.contains(&n),
                "the number {n} in {l:?} is not in results.json"
            );
            checked += 1;
        }
    }
    assert!(checked > 100, "only {checked} numbers were checked");
}

#[test]
fn render_is_deterministic() {
    assert_eq!(render(&fixture()), render(&fixture()));
}

#[test]
fn report_command_writes_the_markdown() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("results.json");
    std::fs::write(&input, FIXTURE).unwrap();
    let out = dir.path().join("nested").join("RESULTS.md");
    let status = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .args(["report", "--in"])
        .arg(&input)
        .arg("--out")
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), render(&fixture()));
    let missing = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .args(["report", "--in"])
        .arg(dir.path().join("absent.json"))
        .arg("--out")
        .arg(&out)
        .status()
        .unwrap();
    assert!(!missing.success());
}

fn three_runs() -> Vec<Results> {
    let mut a = fixture();
    let mut b = fixture();
    let mut c = fixture();
    a.inprocess.as_mut().unwrap()[0].apply_per_second = 5400.5;
    b.inprocess.as_mut().unwrap()[0].apply_per_second = 6200.0;
    c.inprocess.as_mut().unwrap()[0].apply_per_second = 5000.0;
    a.e2e.as_mut().unwrap()[0].tps = 1366.5;
    b.e2e.as_mut().unwrap()[0].tps = 1400.25;
    c.e2e.as_mut().unwrap()[0].tps = 1300.0;
    vec![a, b, c]
}

#[test]
fn side_by_side_report_has_a_column_per_run() {
    let runs = three_runs();
    let median = reduce(&runs).unwrap();
    let report = render_side_by_side(&median, &runs);
    assert_eq!(report.matches("\n## Measurement ").count(), 9);
    // Every table has a column for each run, then the median, lowest and highest.
    let header = "| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |";
    // The fixture holds `reassign_sizes.` keys now, so that section has its table too.
    assert_eq!(report.matches(header).count(), 9, "{report}");
    // The end-to-end table has the driver beside each key (SPEC 6.8).
    let driven =
        "| key | driver | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |";
    assert_eq!(report.matches(driven).count(), 1, "{report}");
    assert!(!report.contains("run 4"));
    // A row of the e2e table carries all three runs and the median.
    let tps = report
        .lines()
        .find(|l| l.starts_with("| e2e.headwater-p256.tps |"))
        .expect("the throughput row");
    assert!(
        tps.ends_with("| 1366.5 | 1400.25 | 1300.0 | 1366.5 | 1300.0 | 1400.25 |  |"),
        "{tps}"
    );
    // The machine, the commit and the number of runs are stated.
    assert!(report.contains("| runs | 3 |"));
    assert!(report.contains("| commit | abc1234 |"));
    assert!(report.contains("| Docker server version | 27.3.1 |"));
    assert!(report.contains("*Machine: Fixture CPU 9000; 8 cores; commit abc1234.*"));
    // The closing statement is kept.
    assert!(report.trim_end().ends_with("optimised implementations."));
    // The single-file report still works.
    assert!(render(&fixture()).contains("## Measurement 1:"));
}

#[test]
fn side_by_side_report_marks_flagged_spreads() {
    let runs = three_runs();
    let median = reduce(&runs).unwrap();
    let report = render_side_by_side(&median, &runs);
    let row = |key: &str| {
        report
            .lines()
            .find(|l| l.starts_with(&format!("| {key} |")))
            .unwrap_or_else(|| panic!("no row for {key}"))
            .to_string()
    };
    // 5000 to 6200: flagged. 1300 to 1400.25: not.
    assert!(row("inprocess.headwater-p256.apply_per_second").ends_with("| yes |"));
    assert!(row("e2e.headwater-p256.tps").ends_with("|  |"));
    assert!(row("sizes.headwater-p256.envelope_bytes").ends_with("|  |"));
    assert_eq!(
        report
            .lines()
            .filter(|l| l.starts_with("| ") && l.ends_with("| yes |"))
            .count(),
        median.values.values().filter(|s| s.spread_flag).count()
    );
}

#[test]
fn every_number_in_the_side_by_side_report_is_in_its_inputs() {
    let runs = three_runs();
    let median = reduce(&runs).unwrap();
    let report = render_side_by_side(&median, &runs);
    let mut inputs = median.to_json().unwrap();
    for r in &runs {
        inputs.push_str(&r.to_json().unwrap());
    }
    let mut checked = 0;
    for l in report.lines().filter(|l| !l.starts_with('#')) {
        for n in numbers(l) {
            assert!(
                inputs.contains(&n),
                "the number {n} in {l:?} is in no input"
            );
            checked += 1;
        }
    }
    assert!(checked > 300, "only {checked} numbers were checked");
    // And the command renders the same report from files.
    let dir = tempfile::tempdir().unwrap();
    let mut args: Vec<std::path::PathBuf> = Vec::new();
    for (i, r) in runs.iter().enumerate() {
        let p = dir.path().join(format!("run{i}.json"));
        std::fs::write(&p, r.to_json().unwrap()).unwrap();
        args.push(p);
    }
    let m = dir.path().join("median.json");
    std::fs::write(&m, median.to_json().unwrap()).unwrap();
    let out = dir.path().join("RESULTS.md");
    let status = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .arg("report")
        .arg("--median")
        .arg(&m)
        .arg("--runs")
        .args(&args)
        .arg("--out")
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), report);
    // --median without --runs, and --in with --median, are usage errors.
    for bad in [
        vec![
            "report",
            "--median",
            m.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ],
        vec![
            "report",
            "--in",
            args[0].to_str().unwrap(),
            "--median",
            m.to_str().unwrap(),
            "--runs",
            args[0].to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ],
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
            .args(bad)
            .output()
            .unwrap();
        assert!(!o.status.success());
    }
}

#[test]
fn e2e_rows_print_their_driver_parameters() {
    let want = "3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop";
    let report = render(&fixture());
    let row = report
        .lines()
        .find(|l| l.starts_with("| headwater-p256 ") && l.contains("148.75"))
        .expect("the end-to-end row");
    assert!(row.contains(want), "{row}");
    // Every e2e key of the side-by-side table carries them too.
    let runs = three_runs();
    let side = render_side_by_side(&reduce(&runs).unwrap(), &runs);
    let rows: Vec<&str> = side.lines().filter(|l| l.starts_with("| e2e.")).collect();
    // Three keys for the fixture's one mode and for each of the two `cnsa` lanes.
    assert_eq!(rows.len(), 9, "{rows:?}");
    for l in rows {
        assert!(l.contains(want), "{l}");
    }
    // A file from before the driver was recorded says so.
    let mut old = fixture();
    old.e2e.as_mut().unwrap()[0].driver = None;
    assert!(render(&old).contains("not recorded"));
}
