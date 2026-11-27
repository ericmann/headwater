// SPDX-License-Identifier: Apache-2.0

use hw_cli::demo::transcript::{IdKind, Transcript};
use hw_types::reject::{Outcome, Reject};

fn t() -> Transcript {
    Transcript::with_title("S3", "title")
}

#[test]
fn record_times_become_numbered_tokens_by_first_appearance() {
    let mut t = t();
    t.event(1_700_000_000_500, "first");
    t.outcome(1_700_000_000_900, &Outcome::Accepted, 7);
    t.measured_time("clock", 1_700_000_005_000);
    let n = t.normalized();
    assert_eq!(n[0], "[S3] t=<t0> first");
    assert_eq!(
        n[1],
        format!("[S3] t=<t1> outcome={} batch=<batch>", Outcome::Accepted)
    );
    assert_eq!(n[2], "[S3] measured clock=<t2>");
}

#[test]
fn equal_record_times_share_a_token() {
    let mut t = t();
    t.event(42, "a");
    t.event(99, "b");
    t.outcome(42, &Outcome::Rejected(Reject::WrongDomain), 1);
    t.measured_time("same", 99);
    let n = t.normalized();
    assert_eq!(n[0], "[S3] t=<t0> a");
    assert_eq!(n[1], "[S3] t=<t1> b");
    assert!(n[2].contains("t=<t0>"), "{}", n[2]);
    assert_eq!(n[3], "[S3] measured same=<t1>");
}

#[test]
fn batch_heights_become_one_token() {
    let mut t = t();
    t.outcome(1, &Outcome::Accepted, 3);
    t.outcome(2, &Outcome::Accepted, 12);
    let n = t.normalized();
    assert!(n[0].ends_with("batch=<batch>"));
    assert!(n[1].ends_with("batch=<batch>"));
    assert!(!n.join("\n").contains("batch=3"));
}

#[test]
fn durations_become_one_token() {
    let mut t = t();
    t.measured_duration("elapsed_secs", "2.958", "");
    t.measured_duration("latency", 250, "ms");
    let n = t.normalized();
    assert_eq!(n[0], "[S3] measured elapsed_secs=<dur>");
    assert_eq!(n[1], "[S3] measured latency=<dur>");
    // The printed line still shows what was measured.
    assert_eq!(t.lines()[1], "[S3] measured latency=250ms");
}

#[test]
fn ids_are_numbered_per_kind_from_one() {
    let mut t = t();
    t.measured_id("first_lane", IdKind::Lane, &[1; 4]);
    t.measured_id("a_party", IdKind::Party, &[9; 4]);
    t.measured_id("second_lane", IdKind::Lane, &[2; 4]);
    t.measured_id("first_lane_again", IdKind::Lane, &[1; 4]);
    t.measured_id("n", IdKind::Nonce, &[5; 4]);
    let n = t.normalized();
    assert_eq!(n[0], "[S3] measured first_lane=<lane-1>");
    assert_eq!(n[1], "[S3] measured a_party=<party-1>");
    assert_eq!(n[2], "[S3] measured second_lane=<lane-2>");
    assert_eq!(n[3], "[S3] measured first_lane_again=<lane-1>");
    assert_eq!(n[4], "[S3] measured n=<nonce-1>");
    assert_eq!(t.lines()[0], "[S3] measured first_lane=01010101");
}

#[test]
fn environment_dependent_events_are_dropped() {
    let mut t = t();
    t.event(1, "kept");
    t.env_dependent(|t| {
        t.event(2, "dropped");
        t.measured_count("also_dropped", 5);
        t.expect(true, "a check inside still counts");
    });
    t.event(3, "kept too");
    assert_eq!(t.expectation_count(), 1);
    let n = t.normalized();
    assert_eq!(n, vec!["[S3] t=<t0> kept", "[S3] t=<t1> kept too"]);
    // The text transcript keeps every line.
    assert_eq!(t.lines().len(), 5);
}

#[test]
fn stable_lines_are_unchanged() {
    let mut t = t();
    t.measured("canonical_bytes", 123);
    t.measured_count("root_signatures", 2);
    t.measured_text("reason", "the entry is not a member");
    t.verdict_note("a note");
    t.expect(true, "a check");
    t.assert_that("S3-E1", true, "an assertion");
    t.finish();
    let n = t.normalized();
    assert_eq!(n, t.lines());
}

#[test]
fn norm_file_is_written_beside_the_text_and_json() {
    let mut t = t();
    t.event(77, "hello");
    t.expect(true, "ok");
    t.finish();
    let dir = tempfile::tempdir().unwrap();
    t.write_to(dir.path()).unwrap();
    for ext in ["txt", "json", "norm.txt"] {
        assert!(dir.path().join(format!("S3.{ext}")).is_file(), "{ext}");
    }
    let norm = std::fs::read_to_string(dir.path().join("S3.norm.txt")).unwrap();
    assert_eq!(norm.lines().next(), Some("[S3] t=<t0> hello"));
    assert!(!norm.contains("77"));
}

#[test]
fn json_marks_environment_dependent_events() {
    let mut t = t();
    t.event(1, "plain");
    t.env_dependent(|t| t.measured_count("x", 1));
    let j = t.to_json();
    let events = j["events"].as_array().unwrap();
    assert!(events[0].get("env_dependent").is_none());
    assert_eq!(events[1]["env_dependent"], true);
    assert_eq!(events[1]["value_kind"], "count");
    let mut ids = Transcript::with_title("S3", "t");
    ids.measured_id("l", IdKind::Lane, &[0xab]);
    let e = &ids.to_json()["events"][0];
    assert_eq!(e["value_kind"], "id");
    assert_eq!(e["id_kind"], "lane");
    assert_eq!(e["value"], "ab");
}
