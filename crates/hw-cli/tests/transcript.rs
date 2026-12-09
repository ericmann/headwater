// SPDX-License-Identifier: Apache-2.0

use hw_cli::demo::env::DemoEnv;
use hw_cli::demo::transcript::{EventKind, Transcript};
use hw_cli::demo::{Scenario, run_scenarios};
use hw_types::reject::{Outcome, Reject};
use serde_json::Value;

fn registered(
    id: &'static str,
    assertions: &'static [&'static str],
    run: fn(&mut dyn DemoEnv, &mut Transcript),
) -> Scenario {
    Scenario {
        id,
        title: "a test scenario",
        settings: "",
        assertions,
        topology: hw_cli::demo::Topology::Single,
        run: hw_cli::demo::Run::Single(run),
    }
}

fn last(t: &Transcript) -> String {
    t.lines().last().unwrap().clone()
}

#[test]
fn assertion_line_carries_its_id() {
    let mut t = Transcript::with_title("S3", "title");
    t.assert_that("S3-E1", true, "the lane expired");
    t.assert_that("S3-E2", false, "the lane did not expire");
    t.assert_outcome(
        "S3-E3",
        &Outcome::Accepted,
        &Outcome::Rejected(Reject::WrongDomain),
        "a late submission",
    );
    let lines = t.lines();
    assert_eq!(lines[0], "[S3] assert S3-E1 held: the lane expired");
    assert_eq!(
        lines[1],
        "[S3] assert S3-E2 did not hold: the lane did not expire"
    );
    assert_eq!(
        lines[2],
        format!(
            "[S3] assert S3-E3 did not hold: a late submission (expected {}, got {})",
            Outcome::Rejected(Reject::WrongDomain),
            Outcome::Accepted
        )
    );
    assert_eq!(t.assertions_seen(), vec!["S3-E1", "S3-E2", "S3-E3"]);
    assert_eq!(t.failed_assertions(), vec!["S3-E2", "S3-E3"]);
}

#[test]
fn verdict_names_the_first_failed_assertion() {
    let mut t = Transcript::with_title("S3", "title");
    t.assert_that("S3-E1", true, "one");
    t.assert_that("S3-E2", false, "two");
    t.assert_that("S3-E3", false, "three");
    assert!(!t.finish());
    assert_eq!(last(&t), "[S3] FAIL S3-E2 two");
}

#[test]
fn verdict_for_a_failed_unnumbered_check_has_no_id() {
    let mut t = Transcript::with_title("S3", "title");
    t.assert_that("S3-E1", true, "one");
    t.expect(false, "a plain check");
    assert!(!t.finish());
    assert_eq!(last(&t), "[S3] FAIL a plain check");

    let mut ok = Transcript::with_title("S3", "the title");
    ok.assert_that("S3-E1", true, "one");
    ok.expect(true, "two");
    assert!(ok.finish());
    assert_eq!(last(&ok), "[S3] PASS the title");
}

fn sample() -> Transcript {
    let mut t = Transcript::with_title("S3", "title");
    t.register_assertions(&["S3-E1", "S3-E2"]);
    t.event(10, "Iou.Create");
    t.outcome(10, &Outcome::Rejected(Reject::WrongDomain), 4);
    t.measured("elapsed_secs", "1.250");
    t.verdict_note("context");
    t.assert_outcome(
        "S3-E1",
        &Outcome::Rejected(Reject::WrongDomain),
        &Outcome::Rejected(Reject::WrongDomain),
        "a wrong domain",
    );
    t.assert_that("S3-E2", true, "plain");
    t.expect(true, "unnumbered");
    t.finish();
    t
}

#[test]
fn json_has_one_object_per_event_with_its_line() {
    let t = sample();
    let j = t.to_json();
    assert_eq!(j["scenario"], "S3");
    assert_eq!(j["title"], "title");
    assert_eq!(j["passed"], true);
    assert_eq!(j["assertions"], serde_json::json!(["S3-E1", "S3-E2"]));
    let events = j["events"].as_array().unwrap();
    assert_eq!(events.len(), t.events().len());
    assert_eq!(events.len(), 8);
    for (i, e) in events.iter().enumerate() {
        assert_eq!(e["seq"], i);
        assert_eq!(e["scenario"], "S3");
        assert_eq!(e["line"], t.events()[i].line.as_str());
    }
    let kinds: Vec<&str> = events.iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        [
            "event",
            "outcome",
            "measured",
            "note",
            "assertion",
            "assertion",
            "check",
            "verdict"
        ]
    );
    assert_eq!(events[0]["record_time"], 10);
    assert_eq!(events[2]["name"], "elapsed_secs");
    assert_eq!(events[2]["value"], "1.250");
    assert_eq!(events[4]["assertion"], "S3-E1");
    assert_eq!(events[4]["holds"], true);
    assert_eq!(t.events()[7].kind, EventKind::Verdict);
}

#[test]
fn json_outcome_fields_come_from_the_typed_value() {
    let t = sample();
    let j = t.to_json();
    let e = &j["events"][1];
    let typed = Outcome::Rejected(Reject::WrongDomain);
    assert_eq!(e["outcome"], typed.to_string().as_str());
    assert_eq!(e["outcome_index"], typed.to_u8());
    assert_eq!(e["batch"], 4);
    let a = &j["events"][4];
    assert_eq!(a["outcome"], typed.to_string().as_str());
    assert_eq!(a["expected"], typed.to_string().as_str());
    assert_eq!(a["outcome_index"], typed.to_u8());
    // An accepted outcome has index 0.
    let mut acc = Transcript::with_title("S3", "t");
    acc.outcome(1, &Outcome::Accepted, 2);
    assert_eq!(acc.to_json()["events"][0]["outcome_index"], 0);
}

#[test]
fn text_lines_equal_the_json_line_fields() {
    let t = sample();
    let dir = tempfile::tempdir().unwrap();
    t.write_to(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("S3.txt")).unwrap();
    let json: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("S3.json")).unwrap())
            .unwrap();
    let from_json: Vec<&str> = json["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["line"].as_str().unwrap())
        .collect();
    let from_text: Vec<&str> = text.lines().collect();
    assert_eq!(from_text, from_json);
}

#[test]
fn json_file_is_written_beside_the_text_file() {
    let dir = tempfile::tempdir().unwrap();
    run_scenarios(
        &[registered("T1", &[], |_, t| t.expect(true, "holds"))],
        Some(dir.path()),
    )
    .unwrap();
    assert!(dir.path().join("T1.txt").is_file());
    let j: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("T1.json")).unwrap())
            .unwrap();
    assert_eq!(j["scenario"], "T1");
    assert_eq!(j["passed"], true);
}

fn last_of(dir: &std::path::Path, id: &str) -> String {
    let text = std::fs::read_to_string(dir.join(format!("{id}.txt"))).unwrap();
    text.lines().last().unwrap().to_string()
}

#[test]
fn runner_fails_on_an_unregistered_assertion_id() {
    let dir = tempfile::tempdir().unwrap();
    let list = [registered("T1", &["T1-E1"], |_, t| {
        t.assert_that("T1-E1", true, "registered");
        t.assert_that("T1-E9", true, "not registered");
    })];
    let summary = run_scenarios(&list, Some(dir.path())).unwrap();
    assert!(!summary.all_passed());
    assert_eq!(
        last_of(dir.path(), "T1"),
        "[T1] FAIL assertion T1-E9 is not registered"
    );
}

#[test]
fn runner_fails_when_a_registered_assertion_never_ran() {
    let dir = tempfile::tempdir().unwrap();
    let list = [registered("T1", &["T1-E1", "T1-E2"], |_, t| {
        t.assert_that("T1-E1", true, "ran");
    })];
    let summary = run_scenarios(&list, Some(dir.path())).unwrap();
    assert!(!summary.all_passed());
    assert_eq!(
        last_of(dir.path(), "T1"),
        "[T1] FAIL registered assertion T1-E2 never ran"
    );
    // And with every id used the scenario passes.
    let ok = [registered("T2", &["T2-E1"], |_, t| {
        t.assert_that("T2-E1", true, "ran");
    })];
    assert!(run_scenarios(&ok, None).unwrap().all_passed());
}

fn blocks_fixture() -> Transcript {
    let mut t = Transcript::with_title("S3", "title");
    t.event(10, "A first thing happens");
    t.measured("height", 3);
    t.assert_that("S3-E1", true, "the first thing held");
    t.event(20, "A second thing happens");
    t.assert_that("S3-E2", true, "the second thing held, first line");
    t.measured("bytes", 99);
    t.assert_that("S3-E2", true, "the second thing held, second line");
    t.event(30, "A third thing happens");
    t.assert_that("S3-E3", false, "the third thing did not hold");
    t
}

#[test]
fn block_lines_spans_from_the_previous_assertion() {
    use hw_cli::demo::blocks::{assertion_held, block_lines, block_range};
    let t = blocks_fixture();
    let json = t.to_json();
    let lines = t.lines();
    // The first assertion's block starts at the start of the scenario.
    assert_eq!(block_lines(&json, "S3-E1"), lines[0..3].to_vec());
    assert_eq!(block_range(&json, "S3-E1"), Some((0, 2)));
    // The next starts at the first event after the previous assertion's last line, and an
    // assertion of two lines ends at its last one, with a measured line between them.
    assert_eq!(block_lines(&json, "S3-E2"), lines[3..7].to_vec());
    assert_eq!(block_range(&json, "S3-E2"), Some((3, 6)));
    assert_eq!(block_lines(&json, "S3-E3"), lines[7..9].to_vec());
    // The blocks tile the transcript up to the last assertion, with no line twice.
    let total: usize = ["S3-E1", "S3-E2", "S3-E3"]
        .iter()
        .map(|id| block_lines(&json, id).len())
        .sum();
    assert_eq!(total, 9);
    // An assertion the transcript does not have has no lines and did not hold.
    assert!(block_lines(&json, "S3-E9").is_empty());
    assert_eq!(block_range(&json, "S3-E9"), None);
    assert!(assertion_held(&json, "S3-E1"));
    assert!(assertion_held(&json, "S3-E2"));
    assert!(!assertion_held(&json, "S3-E3"));
    assert!(!assertion_held(&json, "S3-E9"));
}

#[test]
fn block_lines_are_whole_lines_of_the_text_transcript() {
    use hw_cli::demo::blocks::block_lines;
    let t = blocks_fixture();
    let dir = tempfile::tempdir().unwrap();
    t.write_to(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("S3.txt")).unwrap();
    let file_lines: Vec<&str> = text.lines().collect();
    let json: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("S3.json")).unwrap())
            .unwrap();
    for id in ["S3-E1", "S3-E2", "S3-E3"] {
        let block = block_lines(&json, id);
        assert!(!block.is_empty(), "{id}");
        // The block is a run of consecutive lines of the file, each one whole.
        let at = file_lines
            .iter()
            .position(|l| *l == block[0])
            .unwrap_or_else(|| panic!("{} is not a line of the file", block[0]));
        for (i, line) in block.iter().enumerate() {
            assert_eq!(file_lines[at + i], line, "{id} line {i}");
            assert!(line.starts_with("[S3] "), "{line}");
        }
    }
}
