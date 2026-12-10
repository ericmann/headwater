// SPDX-License-Identifier: Apache-2.0

//! Every scenario also runs here, in process, so `cargo test` covers the protocol
//! without Docker.

use hw_cli::demo::env::DemoEnv;
use hw_cli::demo::inproc::InProcEnv;
use hw_cli::demo::transcript::{
    known_gap_title, known_gap_verdict, known_limitation_title, known_limitation_verdict,
    known_root_limitation_title, known_root_limitation_verdict,
};
use hw_cli::demo::{Mode, run_selected};
use hw_types::ids::{ContractId, PartyId};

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
fn scenario_s1_numbers_its_assertions() {
    let dir = tempfile::tempdir().unwrap();
    run_selected(&["S1".to_string()], Mode::InProcess, Some(dir.path())).unwrap();
    let text = std::fs::read_to_string(dir.path().join("S1.txt")).unwrap();
    for id in hw_cli::demo::s01::ASSERTIONS {
        assert!(
            text.lines()
                .any(|l| l.starts_with(&format!("[S1] assert {id} held:"))),
            "no passing line for {id}"
        );
    }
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

#[test]
fn scenario_s12_in_process() {
    assert_passes("S12", known_gap_title());
}

#[test]
fn s12_verdict_line_is_the_known_gap_sentence() {
    assert_eq!(
        known_gap_verdict(),
        "PASS known gap demonstrated: a dishonest ordering operator with a fast machine wins"
    );
    let (passed, lines) = run_one("S12");
    assert!(passed, "{lines:#?}");
    assert_eq!(
        lines.last().unwrap(),
        &format!("[S12] {}", known_gap_verdict())
    );
}

#[test]
fn in_process_queue_access_is_refused_without_the_debug_setting() {
    let settings = [("HW_ADVERSARY_ESCROW".to_string(), "true".to_string())];
    let mut env = InProcEnv::new(&settings).unwrap();
    let refused = env
        .adversary()
        .unwrap()
        .front_run(ContractId([1; 32]), PartyId([2; 32]), Some(0))
        .unwrap_err();
    assert!(refused.contains("not enabled"), "{refused}");
    // With the setting on, the queue is readable: the attempt only finds nothing.
    let mut settings = settings.to_vec();
    settings.push(("HW_DEBUG_QUEUE".to_string(), "1".to_string()));
    let mut env = InProcEnv::new(&settings).unwrap();
    let nothing = env
        .adversary()
        .unwrap()
        .front_run(ContractId([1; 32]), PartyId([2; 32]), Some(0))
        .unwrap_err();
    assert!(!nothing.contains("not enabled"), "{nothing}");
}

#[test]
fn scenario_s20_in_process() {
    assert_passes(
        "S20",
        "accumulating authorization, and a proposal that lapses",
    );
}

#[test]
fn scenario_s13_in_process() {
    assert_passes("S13", hw_cli::demo::s13::TITLE);
}

#[test]
fn scenario_s14_in_process() {
    assert_passes("S14", hw_cli::demo::s14::TITLE);
}

#[test]
fn scenario_s15_in_process() {
    assert_passes("S15", hw_cli::demo::s15::TITLE);
}

#[test]
fn scenario_s16_in_process() {
    assert_passes("S16", hw_cli::demo::s16::TITLE);
}

#[test]
fn scenario_s18_in_process() {
    assert_passes("S18", hw_cli::demo::s18::TITLE);
}

#[test]
fn scenario_s19_in_process() {
    assert_passes("S19", hw_cli::demo::s19::TITLE);
}

#[test]
fn scenario_s25_in_process() {
    assert_passes("S25", hw_cli::demo::s25::TITLE);
}

#[test]
fn scenario_s24_in_process() {
    assert_passes("S24", hw_cli::demo::s24::TITLE);
}

#[test]
fn scenario_s23_in_process() {
    assert_passes("S23", hw_cli::demo::s23::TITLE);
}

#[test]
fn scenario_s22_in_process() {
    assert_passes("S22", hw_cli::demo::s22::TITLE);
}

#[test]
fn scenario_s21_in_process() {
    assert_passes("S21", known_limitation_title());
}

#[test]
fn s21_verdict_line_is_the_known_limitation_sentence() {
    assert_eq!(
        known_limitation_verdict(),
        "PASS known limitation demonstrated: a contract waits in transit while its target \
         refuses the link"
    );
    let (passed, lines) = run_one("S21");
    assert!(passed, "{lines:#?}");
    assert_eq!(
        lines.last().unwrap(),
        &format!("[S21] {}", known_limitation_verdict())
    );
}

#[test]
fn scenario_s26_in_process() {
    assert_passes("S26", known_root_limitation_title());
}

#[test]
fn s26_verdict_line_is_the_known_limitation_sentence() {
    let (passed, lines) = run_one("S26");
    assert!(passed, "{lines:#?}");
    assert_eq!(
        lines.last().unwrap(),
        "[S26] PASS known limitation demonstrated: a root cannot follow its party to a domain \
         that does not accept its algorithm"
    );
    assert_eq!(
        lines.last().unwrap(),
        &format!("[S26] {}", known_root_limitation_verdict())
    );
}
