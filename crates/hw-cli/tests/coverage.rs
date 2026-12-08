// SPDX-License-Identifier: Apache-2.0

//! Expectation coverage: every `Expect:` line of `docs/scenarios.md` has an assertion
//! id in its scenario's code, the id holds in a passing run, and a negative control
//! exists for it.

use hw_cli::demo::{Mode, registered, run_selected};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn repo_file(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

/// Scenarios `docs/scenarios.md` describes that no code runs yet. The task that registers
/// one removes it from this list.
const NOT_YET_BUILT: &[&str] = &[
    "S13", "S14", "S15", "S16", "S17", "S18", "S19", "S20", "S21",
];

/// `(scenario number, count of "- Expect:" lines)` in document order.
fn expect_counts() -> Vec<(usize, usize)> {
    let text = std::fs::read_to_string(repo_file("docs/scenarios.md")).unwrap();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## S")
            && let Some((n, _)) = rest.split_once(':')
            && let Ok(n) = n.parse::<usize>()
        {
            out.push((n, 0));
        } else if line.starts_with("- Expect:")
            && let Some(last) = out.last_mut()
        {
            last.1 += 1;
        }
    }
    out
}

/// The `expect_counts` rows of the scenarios that are built.
fn built_counts() -> Vec<(usize, usize)> {
    expect_counts()
        .into_iter()
        .filter(|(n, _)| !NOT_YET_BUILT.contains(&format!("S{n}").as_str()))
        .collect()
}

fn expected_ids() -> Vec<String> {
    built_counts()
        .into_iter()
        .flat_map(|(n, count)| (1..=count).map(move |k| format!("S{n}-E{k}")))
        .collect()
}

#[test]
fn every_expect_line_has_an_assertion_in_order() {
    let table = registered();
    let mut total = 0;
    for (n, count) in built_counts() {
        let id = format!("S{n}");
        let scenario = table
            .iter()
            .find(|s| s.id == id)
            .unwrap_or_else(|| panic!("{id} is not registered"));
        let want: Vec<String> = (1..=count).map(|k| format!("S{n}-E{k}")).collect();
        let have: Vec<&str> = scenario.assertions.to_vec();
        assert_eq!(have, want, "{id}");
        total += count;
    }
    assert!(total >= 44, "only {total} expectations were checked");
}

#[test]
fn not_yet_built_is_exactly_the_unregistered_scenarios() {
    let registered: Vec<String> = registered().iter().map(|s| s.id.to_string()).collect();
    let headings: Vec<String> = expect_counts()
        .into_iter()
        .map(|(n, _)| format!("S{n}"))
        .collect();
    assert!(!headings.is_empty());
    for id in NOT_YET_BUILT {
        assert!(
            headings.iter().any(|h| h == id),
            "{id} has no heading in docs/scenarios.md"
        );
        assert!(
            !registered.iter().any(|r| r == id),
            "{id} is registered and still listed as not built"
        );
    }
    for id in &headings {
        assert!(
            registered.contains(id) || NOT_YET_BUILT.contains(&id.as_str()),
            "{id} is neither registered nor listed as not built"
        );
    }
}

#[test]
fn every_assertion_holds_in_a_passing_structured_transcript() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_selected(&["all".to_string()], Mode::InProcess, Some(dir.path())).unwrap();
    assert!(summary.all_passed(), "{:?}", summary.results);
    let mut seen: Vec<String> = Vec::new();
    for scenario in registered() {
        let id = scenario.id;
        let text = std::fs::read_to_string(dir.path().join(format!("{id}.json"))).unwrap();
        let json: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["passed"], true, "{id}");
        for e in json["events"].as_array().unwrap() {
            if e["kind"] == "assertion" {
                assert_eq!(e["holds"], true, "{}", e["line"]);
                seen.push(e["assertion"].as_str().unwrap().to_string());
            }
        }
    }
    for id in expected_ids() {
        assert!(seen.contains(&id), "{id} never appears in a transcript");
    }
}

/// The text of every `negative_controls*.rs` beside this file.
fn negative_control_sources() -> String {
    let dir = repo_file("crates/hw-cli/tests");
    let mut text = String::new();
    let mut files = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("negative_controls") && name.ends_with(".rs") {
            text.push_str(&std::fs::read_to_string(&path).unwrap());
            files += 1;
        }
    }
    assert!(files > 0, "no negative_controls*.rs file was read");
    text
}

#[test]
fn every_assertion_has_a_negative_control() {
    let text = negative_control_sources();
    let ids = expected_ids();
    assert!(ids.len() >= 44);
    for id in ids {
        // `S10-E3` is the test `negative_s10_e3`.
        let name = format!("fn negative_{}(", id.to_lowercase().replace('-', "_"));
        assert!(text.contains(&name), "no negative control for {id}");
    }
}
