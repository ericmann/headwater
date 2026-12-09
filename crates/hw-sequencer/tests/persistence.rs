// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::root_scheme;
use hw_ledger::build::new_registration;
use hw_sequencer::boot::{load_config_from, open_or_init, read_governance_dir};
use hw_sequencer::log::BatchLog;
use hw_sequencer::{Sequencer, TestClock};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::records::Envelope;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;

const START: u64 = 5_000_000;

/// Deterministic entropy: a counter byte pattern.
fn entropy() -> impl FnMut(&mut [u8]) {
    let mut n = 0u8;
    move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            n = n.wrapping_add(1);
            *b = n;
        }
    }
}

fn reg(n: u8) -> Envelope {
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let keys = scheme.keygen(&vec![n; scheme.seed_len()]).unwrap();
    Envelope::PartyRegistration(new_registration(scheme, &keys, "p"))
}

fn start(dir: &Path, clock: &Arc<TestClock>) -> Sequencer {
    let c: Arc<dyn hw_sequencer::Clock> = clock.clone();
    open_or_init(dir, &Config::default(), c, &mut entropy(), vec![vec![9; 4]]).unwrap()
}

/// Order one envelope and append the batch to the log.
fn order(seq: &mut Sequencer, dir: &Path, e: &Envelope) {
    seq.submit_bytes(&to_bytes(e), false).unwrap();
    let b = seq.tick().unwrap();
    BatchLog::open(&dir.join("batches.log"))
        .unwrap()
        .append(&b)
        .unwrap();
}

#[test]
fn first_start_writes_genesis_and_keys_with_mode_0600() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(TestClock::new(START));
    let seq = start(dir.path(), &clock);
    for name in ["ordering.key", "seal.key"] {
        let meta = std::fs::metadata(dir.path().join(name)).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o600, "{name}");
    }
    assert_eq!(
        std::fs::metadata(dir.path().join("ordering.key"))
            .unwrap()
            .len(),
        32
    );
    assert_eq!(
        std::fs::metadata(dir.path().join("seal.key"))
            .unwrap()
            .len(),
        96
    );
    assert!(dir.path().join("genesis.bin").exists());
    assert_eq!(seq.domain_genesis().v1().unwrap().created_at, START);
    assert_eq!(
        seq.domain_genesis().v1().unwrap().governance,
        vec![vec![9; 4]]
    );
}

#[test]
fn restart_reloads_same_domain_and_continues_height() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(TestClock::new(START));
    let mut seq = start(dir.path(), &clock);
    let domain = seq.state().domain;
    order(&mut seq, dir.path(), &reg(1));
    order(&mut seq, dir.path(), &reg(2));
    assert_eq!(seq.height(), 2);
    let state_before = seq.state().clone();
    drop(seq);

    let mut again = start(dir.path(), &clock);
    assert_eq!(again.state().domain, domain);
    assert_eq!(again.height(), 2);
    assert_eq!(again.state(), &state_before);
    order(&mut again, dir.path(), &reg(3));
    assert_eq!(again.height(), 3);
    let batches = again.batches_from(1);
    assert_eq!(batches[2].header.height, 3);
    // A third start replays all three batches, proving the new one chains on.
    drop(again);
    assert_eq!(start(dir.path(), &clock).height(), 3);
}

#[test]
fn restart_record_time_stays_above_last_logged() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(TestClock::new(START));
    let mut seq = start(dir.path(), &clock);
    order(&mut seq, dir.path(), &reg(1));
    let last = seq.batches_from(1)[0].header.last_time;
    drop(seq);
    // The clock restarts far behind the log.
    clock.set(1);
    let mut again = start(dir.path(), &clock);
    order(&mut again, dir.path(), &reg(2));
    assert_eq!(again.batches_from(2)[0].header.first_time, last + 1);
}

#[test]
fn log_append_then_read_all_roundtrips() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(TestClock::new(START));
    let mut seq = start(dir.path(), &clock);
    order(&mut seq, dir.path(), &reg(1));
    order(&mut seq, dir.path(), &reg(2));
    let log = BatchLog::open(&dir.path().join("batches.log")).unwrap();
    assert_eq!(log.read_all().unwrap(), seq.batches_from(1));
}

#[test]
fn truncated_log_frame_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(TestClock::new(START));
    let mut seq = start(dir.path(), &clock);
    order(&mut seq, dir.path(), &reg(1));
    order(&mut seq, dir.path(), &reg(2));
    let path = dir.path().join("batches.log");
    let full = std::fs::read(&path).unwrap();
    let first_len = u32::from_be_bytes([full[0], full[1], full[2], full[3]]) as usize + 4;
    std::fs::write(&path, &full[..full.len() - 3]).unwrap();
    let err = BatchLog::open(&path).unwrap().read_all().unwrap_err();
    assert!(err.contains(&format!("offset {first_len}")), "{err}");
    // A partial header is reported too.
    std::fs::write(&path, &full[..first_len + 2]).unwrap();
    let err = BatchLog::open(&path).unwrap().read_all().unwrap_err();
    assert!(err.contains("offset"), "{err}");
    // And a restart refuses it rather than silently dropping a batch.
    let c: Arc<dyn hw_sequencer::Clock> = clock.clone();
    assert!(open_or_init(dir.path(), &Config::default(), c, &mut entropy(), vec![]).is_err());
}

fn pairs(kv: &[(&str, &str)]) -> Vec<(String, String)> {
    kv.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn load_config_applies_file_then_environment() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("c.toml");
    std::fs::write(&file, "[batch]\nmax_entries = 11\ninterval_ms = 77\n").unwrap();
    let path = file.to_str().unwrap();
    let c = load_config_from(&pairs(&[
        ("HW_CONFIG", path),
        ("HW_BATCH_MAX_ENTRIES", "13"),
        ("HW_BATCH_INTERVAL_MS", ""),
        ("HW_DATA_DIR", "/elsewhere"),
    ]))
    .unwrap();
    // The environment wins over the file, an empty value changes nothing.
    assert_eq!(c.batch.max_entries, 13);
    assert_eq!(c.batch.interval_ms, 77);
    assert_eq!(c.limits, Config::default().limits);
    // No file at the default path is fine.
    let c = load_config_from(&[]).unwrap();
    assert_eq!(c, Config::default());
}

/// The same loader over the real process environment, in a child process so no
/// test mutates its own environment.
#[test]
fn load_config_reads_the_process_environment() {
    if std::env::var("HW_TEST_CHILD").is_ok() {
        let c = hw_sequencer::boot::load_config().unwrap();
        assert_eq!(c.batch.max_entries, 21);
        assert_eq!(c.governance.threshold, 3);
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("c.toml");
    std::fs::write(
        &file,
        "[batch]\nmax_entries = 5\n[governance]\nthreshold = 3\n",
    )
    .unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "load_config_reads_the_process_environment",
            "--nocapture",
        ])
        .env("HW_TEST_CHILD", "1")
        .env("HW_CONFIG", &file)
        .env("HW_BATCH_MAX_ENTRIES", "21")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"));
}

#[test]
fn explicit_missing_config_file_is_an_error() {
    let err =
        load_config_from(&pairs(&[("HW_CONFIG", "/nonexistent/headwater.toml")])).unwrap_err();
    assert!(err.contains("/nonexistent/headwater.toml"), "{err}");
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.toml");
    std::fs::write(&bad, "nonsense = 1\n").unwrap();
    assert!(load_config_from(&pairs(&[("HW_CONFIG", bad.to_str().unwrap())])).is_err());
}

#[test]
fn governance_dir_is_read_in_member_order() {
    let dir = tempfile::tempdir().unwrap();
    // Written out of order; index 10 sorts after 2 numerically.
    for (i, byte) in [(10u8, 0xCC), (0, 0xAA), (2, 0xBB)] {
        std::fs::write(dir.path().join(format!("member-{i}.pub")), [byte; 3]).unwrap();
    }
    std::fs::write(dir.path().join("README"), b"ignored").unwrap();
    assert_eq!(
        read_governance_dir(dir.path()),
        vec![vec![0xAA; 3], vec![0xBB; 3], vec![0xCC; 3]]
    );
    assert!(read_governance_dir(&dir.path().join("absent")).is_empty());
}
