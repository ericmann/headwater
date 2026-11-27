// SPDX-License-Identifier: Apache-2.0

use hw_cli::demo::env::DemoEnv;
use hw_cli::demo::inproc::InProcEnv;
use hw_cli::governance::{THRESHOLD_FILE, init, parse_at};
use hw_types::config::Config;
use hw_types::reject::{Outcome, Reject};
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

const SECOND: u64 = 1_000_000;

fn entropy(seed: u64) -> impl FnMut(&mut [u8]) {
    let mut state = seed;
    move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *b = ((z ^ (z >> 31)) >> 24) as u8;
        }
    }
}

fn run_init(
    dir: &std::path::Path,
    config: &Config,
    if_missing: bool,
    seed: u64,
) -> Result<Vec<u8>, hw_cli::commands::CliError> {
    let mut out = Vec::new();
    init(
        config,
        None,
        None,
        dir,
        if_missing,
        &mut entropy(seed),
        &mut out,
    )?;
    Ok(out)
}

#[test]
fn init_writes_n_key_pairs_with_private_mode_0600() {
    let dir = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    init(
        &Config::default(),
        Some(4),
        Some(3),
        dir.path(),
        false,
        &mut entropy(1),
        &mut out,
    )
    .unwrap();
    for i in 0..4 {
        let key = dir.path().join(format!("member-{i}.key"));
        let public = dir.path().join(format!("member-{i}.pub"));
        let mode = std::fs::metadata(&key).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(std::fs::read(&key).unwrap().len(), 32);
        assert!(!std::fs::read(&public).unwrap().is_empty());
    }
    assert!(!dir.path().join("member-4.key").exists());
    let t = std::fs::read_to_string(dir.path().join(THRESHOLD_FILE)).unwrap();
    assert_eq!(t.trim(), "3");
    // The published key is the one the seed makes.
    let seed = std::fs::read(dir.path().join("member-0.key")).unwrap();
    let keys = hw_cli::governance::member_keypair(&seed).unwrap();
    assert_eq!(
        keys.pk,
        std::fs::read(dir.path().join("member-0.pub")).unwrap()
    );
}

#[test]
fn init_if_missing_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let config = Config::default();
    run_init(dir.path(), &config, true, 1).unwrap();
    let first = std::fs::read(dir.path().join("member-0.key")).unwrap();
    let again = run_init(dir.path(), &config, true, 2).unwrap();
    assert!(again.is_empty(), "nothing is done and nothing printed");
    assert_eq!(
        std::fs::read(dir.path().join("member-0.key")).unwrap(),
        first
    );
    // Without the flag an existing key is never overwritten.
    assert!(run_init(dir.path(), &config, false, 3).is_err());
    assert_eq!(
        std::fs::read(dir.path().join("member-0.key")).unwrap(),
        first
    );
}

#[test]
fn init_defaults_come_from_config() {
    let dir = tempfile::tempdir().unwrap();
    run_init(dir.path(), &Config::default(), false, 1).unwrap();
    let defaults = Config::default();
    for i in 0..defaults.governance.members {
        assert!(dir.path().join(format!("member-{i}.pub")).exists());
    }
    assert!(
        !dir.path()
            .join(format!("member-{}.pub", defaults.governance.members))
            .exists()
    );
    let t = std::fs::read_to_string(dir.path().join(THRESHOLD_FILE)).unwrap();
    assert_eq!(t.trim(), defaults.governance.threshold.to_string());

    // The binary reads the same keys from its environment.
    let other = tempfile::tempdir().unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["governance", "init", "--out"])
        .arg(other.path())
        .env("HW_GOVERNANCE_MEMBERS", "5")
        .env("HW_GOVERNANCE_THRESHOLD", "4")
        .status()
        .unwrap();
    assert!(status.success());
    assert!(other.path().join("member-4.key").exists());
    assert!(!other.path().join("member-5.key").exists());
    let t = std::fs::read_to_string(other.path().join(THRESHOLD_FILE)).unwrap();
    assert_eq!(t.trim(), "4");
}

#[test]
fn schedule_parses_absolute_and_relative_times() {
    assert_eq!(
        parse_at("1764612000000000", 5).unwrap(),
        1_764_612_000_000_000
    );
    assert_eq!(parse_at("+3000", 10 * SECOND).unwrap(), 13 * SECOND);
    assert_eq!(parse_at("+0", 7).unwrap(), 7);
    assert!(parse_at("soon", 0).is_err());
    assert!(parse_at("+x", 0).is_err());
}

fn effective_for(env: &mut InProcEnv) -> u64 {
    let notice = env.config().quantum_day.min_notice_ms * 1000;
    env.now_micros() + notice + SECOND
}

#[test]
fn two_signers_schedule_accepted_in_process() {
    let mut env = InProcEnv::new(&[]).unwrap();
    let at = effective_for(&mut env);
    assert_eq!(env.schedule_quantum_day(at, &[0, 2]), Outcome::Accepted);
}

#[test]
fn one_signer_is_governance_failure_in_process() {
    let mut env = InProcEnv::new(&[]).unwrap();
    let at = effective_for(&mut env);
    assert_eq!(
        env.schedule_quantum_day(at, &[1]),
        Outcome::Rejected(Reject::Governance)
    );
}

#[test]
fn in_process_genesis_carries_governance_keys_and_threshold() {
    let mut env = InProcEnv::new(&[]).unwrap();
    let g = env.genesis();
    let defaults = Config::default();
    assert_eq!(g.governance.len() as u32, defaults.governance.members);
    assert_eq!(g.threshold, defaults.governance.threshold);
    assert!(g.governance.iter().all(|k| !k.is_empty()));
    let distinct: std::collections::BTreeSet<&Vec<u8>> = g.governance.iter().collect();
    assert_eq!(distinct.len(), g.governance.len());
    let mut env = InProcEnv::new(&[("HW_GOVERNANCE_MEMBERS".into(), "4".into())]).unwrap();
    assert_eq!(env.genesis().governance.len(), 4);
}
