// SPDX-License-Identifier: Apache-2.0

use hw_bench::inprocess::{
    CNSA_MODES, LEDGER_MODES, measure_exact, measure_falcon, measure_inprocess,
    measure_inprocess_cnsa, measure_mode,
};
use hw_bench::model::{
    KIND_ARITHMETIC, MODE_DIRECT_ECDSA, MODE_DIRECT_FALCON512, MODE_DIRECT_MLDSA44,
    MODE_DIRECT_MLDSA87, MODE_HEADWATER_P256, MODES, Results,
};
use hw_bench::{arithmetic, run_inprocess};
use hw_types::config::Config;
use std::collections::BTreeSet;
use std::process::Command;

/// A few submissions are enough to exercise the path.
const SMALL: usize = 30;

#[test]
fn throughput_reported_for_every_ledger_mode() {
    let rows = measure_inprocess(&Config::default(), SMALL).unwrap();
    let modes: BTreeSet<&str> = rows
        .iter()
        .filter(|r| !r.not_wired_into_ledger)
        .map(|r| r.mode.as_str())
        .collect();
    assert_eq!(modes, LEDGER_MODES.iter().copied().collect());
    assert_eq!(modes.len(), 5);
    for r in &rows {
        assert_eq!(r.transactions as usize, SMALL);
        assert!(r.apply_per_second > 0.0, "{}", r.mode);
    }
}

#[test]
fn every_benchmarked_submission_is_accepted() {
    // A batch size below the count forces several batches.
    let mut config = Config::default();
    config.batch.max_entries = 7;
    for mode in LEDGER_MODES {
        let row = measure_mode(mode, &config, SMALL).unwrap();
        assert_eq!(row.accepted, row.transactions, "{mode}");
    }
}

#[test]
fn direct_ecdsa_needs_the_allow_flag() {
    let config = Config::default();
    assert!(!config.bench.allow_classical_static);
    // The same workload under the default configuration is refused at the delegation.
    let refused = measure_exact(MODE_DIRECT_ECDSA, &config, SMALL).unwrap_err();
    assert!(refused.contains("rejected"), "{refused}");
    // The mode sets the flag for itself; no other mode needs it.
    assert!(measure_mode(MODE_DIRECT_ECDSA, &config, SMALL).is_ok());
    assert!(measure_exact(MODE_HEADWATER_P256, &config, SMALL).is_ok());
    assert!(measure_exact(MODE_DIRECT_MLDSA44, &config, SMALL).is_ok());
}

#[test]
fn storage_rows_are_labelled_arithmetic_and_use_target_tps_from_config() {
    let mut config = Config::default();
    config.bench.target_tps = 123;
    let results = run_inprocess_small(&config);
    let storage = results.storage.as_ref().unwrap();
    let sizes = results.sizes.as_ref().unwrap();
    assert_eq!(storage.len(), MODES.len());
    for row in storage {
        assert_eq!(row.kind, KIND_ARITHMETIC);
        assert_eq!(row.target_tps, 123);
        let size = sizes.iter().find(|s| s.mode == row.mode).unwrap();
        assert_eq!(row.envelope_bytes, size.envelope_bytes);
        assert_eq!(row.bytes_per_day, size.envelope_bytes * 123 * 86_400);
    }
    // The default target comes from the configuration too.
    let default_rows = arithmetic::storage_rows(sizes, Config::default().bench.target_tps);
    assert!(
        default_rows
            .iter()
            .all(|r| r.target_tps == Config::default().bench.target_tps)
    );
}

#[test]
fn merkle_rows_are_320_512_640_bytes_and_labelled_arithmetic() {
    let rows = arithmetic::merkle_rows();
    let extra: Vec<u64> = rows.iter().map(|r| r.extra_bytes).collect();
    assert_eq!(extra, vec![320, 512, 640]);
    let n: Vec<u64> = rows.iter().map(|r| r.n).collect();
    assert_eq!(n, vec![1 << 10, 1 << 16, 1 << 20]);
    assert!(rows.iter().all(|r| r.kind == KIND_ARITHMETIC));
}

#[test]
fn falcon_is_validated_without_the_ledger() {
    let rows = measure_inprocess(&Config::default(), SMALL).unwrap();
    let falcon: Vec<_> = rows
        .iter()
        .filter(|r| r.mode == MODE_DIRECT_FALCON512)
        .collect();
    assert_eq!(falcon.len(), 1);
    assert!(falcon[0].not_wired_into_ledger);
    // The ledger has no such lane.
    assert!(measure_mode(MODE_DIRECT_FALCON512, &Config::default(), SMALL).is_err());
}

#[test]
fn cnsa_lanes_are_validated_in_process() {
    let rows = measure_inprocess_cnsa(&Config::default(), SMALL).unwrap();
    let modes: BTreeSet<&str> = rows.iter().map(|r| r.mode.as_str()).collect();
    assert_eq!(modes, CNSA_MODES.iter().copied().collect());
    for r in &rows {
        assert_eq!(r.profile.as_deref(), Some("cnsa"));
        assert_eq!(r.accepted as usize, SMALL, "{}", r.mode);
        assert!(r.apply_per_second > 0.0, "{}", r.mode);
        assert!(!r.not_wired_into_ledger);
    }
    // A batch size below the count forces several batches, and every one is accepted.
    let mut config = Config::default();
    config.batch.max_entries = 7;
    for mode in CNSA_MODES {
        let row = measure_mode(mode, &config, SMALL).unwrap();
        assert_eq!(row.accepted, row.transactions, "{mode}");
    }
}

#[test]
fn direct_ml_dsa_87_and_falcon_are_validated_in_process() {
    let direct = measure_mode(MODE_DIRECT_MLDSA87, &Config::default(), SMALL).unwrap();
    assert_eq!(direct.accepted as usize, SMALL);
    assert!(direct.apply_per_second > 0.0);
    assert!(direct.profile.is_none());
    let falcon = measure_falcon(SMALL).unwrap();
    assert_eq!(falcon.accepted as usize, SMALL);
    assert!(falcon.apply_per_second > 0.0);
    // Checking a signature alone is cheaper than applying a transaction around one.
    assert!(falcon.not_wired_into_ledger);
}

fn run_inprocess_small(config: &Config) -> Results {
    // The quick counts, by the same code path the command uses.
    run_inprocess(Results::default(), config, true).unwrap()
}

#[test]
fn inprocess_command_merges_into_existing_results() {
    let dir = tempfile::tempdir().unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .args(["inprocess", "--quick", "--out"])
        .arg(dir.path())
        .status()
        .unwrap();
    assert!(status.success());
    let written =
        Results::from_json(&std::fs::read_to_string(dir.path().join("results.json")).unwrap())
            .unwrap();
    // Five ledger modes and the Falcon-512 check, and the two lanes of a `cnsa` domain.
    assert_eq!(written.inprocess.as_ref().unwrap().len(), 6);
    assert_eq!(written.cnsa_inprocess.as_ref().unwrap().len(), 2);
    assert_eq!(written.merkle.as_ref().unwrap().len(), 3);
    assert_eq!(written.storage.as_ref().unwrap().len(), 5);
    assert!(written.quick);
}

#[test]
fn digest_sweep_reports_a_row_per_contract_count() {
    use hw_bench::digest_sweep::{measure, render};
    use hw_bench::sweeps::{DIGEST_SWEEP_COUNTS, DIGEST_SWEEP_COUNTS_QUICK};
    // The lists are in increasing order, and the full one reaches far past the quick one.
    assert!(DIGEST_SWEEP_COUNTS_QUICK.windows(2).all(|w| w[0] < w[1]));
    assert!(DIGEST_SWEEP_COUNTS.windows(2).all(|w| w[0] < w[1]));
    assert!(DIGEST_SWEEP_COUNTS.last() > DIGEST_SWEEP_COUNTS_QUICK.last());

    let config = Config::default();
    let counts = [5u64, 40, 120];
    let rows = measure(&config, &counts, 3, 20).unwrap();
    assert_eq!(rows.len(), counts.len());
    for (row, want) in rows.iter().zip(counts) {
        assert_eq!(row.contracts, want);
        assert!(row.digest_ns > 0, "{row:?}");
        assert_eq!(row.applied, 20);
        assert!(row.apply_per_second > 0.0, "{row:?}");
    }
    // More contracts, more to hash: the digest of the largest state costs more than the
    // smallest's.
    assert!(rows[2].digest_ns > rows[0].digest_ns, "{rows:?}");
    let table = render(&rows);
    assert_eq!(table.lines().count(), 2 + counts.len());
    for want in counts {
        assert!(table.contains(&format!("| {want} |")), "{table}");
    }
    // The command prints the same table for its quick list.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .args(["digest-sweep", "--quick"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.lines().count(), 2 + DIGEST_SWEEP_COUNTS_QUICK.len());
}
