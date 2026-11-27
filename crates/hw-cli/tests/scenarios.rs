// SPDX-License-Identifier: Apache-2.0

//! Every scenario also runs here, in process, so `cargo test` covers the protocol
//! without Docker.

use hw_cli::demo::{Mode, run_selected};

fn run_one(id: &str) -> (bool, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_selected(&[id.to_string()], Mode::InProcess, Some(dir.path())).unwrap();
    let text = std::fs::read_to_string(dir.path().join(format!("{id}.txt"))).unwrap();
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    for l in &lines {
        println!("{l}");
    }
    assert_eq!(summary.run, 1);
    (summary.all_passed(), lines)
}

fn assert_passes(id: &str, title: &str) {
    let (passed, lines) = run_one(id);
    assert!(passed, "{lines:#?}");
    let last = lines.last().unwrap();
    assert_eq!(last, &format!("[{id}] PASS {title}"));
    assert!(lines.iter().all(|l| l.starts_with(&format!("[{id}] "))));
}

#[test]
fn scenario_s1_in_process() {
    assert_passes("S1", "register, delegate, transact");
}

#[test]
fn scenario_s2_in_process() {
    assert_passes("S2", "a key is good once");
}

#[test]
fn scenario_s3_in_process() {
    assert_passes("S3", "record time decides expiry");
}

#[test]
fn scenario_s4_in_process() {
    assert_passes("S4", "revocation and supersession");
}

#[test]
fn scenario_s5_in_process() {
    assert_passes("S5", "evidence without trusting classical signatures");
}

#[test]
fn scenario_s6_in_process() {
    assert_passes("S6", "authority follows the contract");
}

#[test]
fn scenario_s7_in_process() {
    assert_passes("S7", "lanes, pipelining and an abandoned submission");
}

#[test]
fn scenario_s8_in_process() {
    assert_passes("S8", "quantum day");
}

#[test]
fn scenario_s9_in_process() {
    assert_passes("S9", "moving the date");
}

#[test]
fn scenario_s10_in_process() {
    assert_passes("S10", "two-of-three without threshold signatures");
}

#[test]
fn scenario_s11_in_process() {
    assert_passes("S11", "an adversary who has the key");
}
