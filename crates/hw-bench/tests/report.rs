// SPDX-License-Identifier: Apache-2.0

use hw_bench::model::Results;
use hw_bench::report::render;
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
    // Every measurement section carries the machine and the commit.
    assert_eq!(
        report
            .matches("*Machine: Fixture CPU 9000; 8 cores; commit abc1234.*")
            .count(),
        9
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
    // All nine sections are still there, and the three absent ones say so.
    assert_eq!(report.matches("\n## Measurement ").count(), 9);
    assert_eq!(report.matches("not measured in this run").count(), 3);
    // Nothing is invented for them.
    let end = report.find("## Measurement 5:").unwrap();
    let four = &report[report.find("## Measurement 4:").unwrap()..end];
    assert!(!four.contains("| headwater"));
    // An entirely empty file renders every section as not measured.
    let empty = render(&Results::default());
    assert_eq!(empty.matches("not measured in this run").count(), 9);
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
