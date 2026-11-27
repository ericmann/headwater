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

fn expected_ids() -> Vec<String> {
    expect_counts()
        .into_iter()
        .flat_map(|(n, count)| (1..=count).map(move |k| format!("S{n}-E{k}")))
        .collect()
}

#[test]
fn every_expect_line_has_an_assertion_in_order() {
    let counts = expect_counts();
    assert_eq!(counts.len(), 12);
    let table = registered();
    let mut total = 0;
    for (n, count) in counts {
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
    assert_eq!(total, 44);
}

#[test]
fn every_assertion_holds_in_a_passing_structured_transcript() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_selected(&["all".to_string()], Mode::InProcess, Some(dir.path())).unwrap();
    assert!(summary.all_passed(), "{:?}", summary.results);
    let mut seen: Vec<String> = Vec::new();
    for n in 1..=12 {
        let text = std::fs::read_to_string(dir.path().join(format!("S{n}.json"))).unwrap();
        let json: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["passed"], true, "S{n}");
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

#[test]
fn every_assertion_has_a_negative_control() {
    let text =
        std::fs::read_to_string(repo_file("crates/hw-cli/tests/negative_controls.rs")).unwrap();
    let ids = expected_ids();
    assert_eq!(ids.len(), 44);
    for id in ids {
        // `S10-E3` is the test `negative_s10_e3`.
        let name = format!("fn negative_{}(", id.to_lowercase().replace('-', "_"));
        assert!(text.contains(&name), "no negative control for {id}");
    }
}
