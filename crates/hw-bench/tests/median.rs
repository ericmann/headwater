// SPDX-License-Identifier: Apache-2.0

use hw_bench::median::{Median, reduce, spread_flag};
use hw_bench::model::Results;
use hw_cli::benchkeys::{lookup, numeric_keys};
use std::process::Command;

const FIXTURE: &str = include_str!("fixtures/results.json");

fn base() -> Results {
    Results::from_json(FIXTURE).unwrap()
}

/// Three runs of one commit: some numbers equal, some a little apart, some far apart.
fn three() -> Vec<Results> {
    let mut a = base();
    let mut b = base();
    let mut c = base();
    // Within ten percent: 1366.5, 1400.25, 1300.0.
    a.e2e.as_mut().unwrap()[0].tps = 1366.5;
    b.e2e.as_mut().unwrap()[0].tps = 1400.25;
    c.e2e.as_mut().unwrap()[0].tps = 1300.0;
    // Far apart: 5400.5, 6200.0, 5000.0.
    a.inprocess.as_mut().unwrap()[0].apply_per_second = 5400.5;
    b.inprocess.as_mut().unwrap()[0].apply_per_second = 6200.0;
    c.inprocess.as_mut().unwrap()[0].apply_per_second = 5000.0;
    // A zero lowest: 0, 0, 2.
    for r in [&mut a, &mut b] {
        r.lane_sweep.as_mut().unwrap()[0].reanchors = 0;
    }
    c.lane_sweep.as_mut().unwrap()[0].reanchors = 2;
    vec![a, b, c]
}

fn doc(r: &Results) -> serde_json::Value {
    serde_json::to_value(r).unwrap()
}

#[test]
fn median_of_three_runs_for_every_key() {
    let runs = three();
    let m = reduce(&runs).unwrap();
    assert_eq!(m.runs, 3);
    assert_eq!(m.commit, "abc1234");
    assert!(!m.quick);
    assert_eq!(m.machine, runs[0].machine);
    let docs: Vec<_> = runs.iter().map(doc).collect();
    let keys = numeric_keys(&docs[0]);
    assert!(keys.len() > 40);
    assert_eq!(m.values.keys().cloned().collect::<Vec<_>>(), keys);
    for key in &keys {
        let mut xs: Vec<f64> = docs
            .iter()
            .map(|d| lookup(d, key).unwrap().as_f64().unwrap())
            .collect();
        xs.sort_by(f64::total_cmp);
        let stat = &m.values[key];
        assert_eq!(stat.median.as_f64().unwrap(), xs[1], "{key}");
        assert_eq!(stat.min.as_f64().unwrap(), xs[0], "{key}");
        assert_eq!(stat.max.as_f64().unwrap(), xs[2], "{key}");
    }
    // The values that were varied.
    assert_eq!(
        m.values["e2e.headwater-p256.tps"].median.as_f64(),
        Some(1366.5)
    );
    assert_eq!(
        m.values["inprocess.headwater-p256.apply_per_second"]
            .median
            .as_f64(),
        Some(5400.5)
    );
    // A whole number stays an integer in the file.
    assert!(m.to_json().unwrap().contains("\"median\": 303264000000"));
    // Four runs: the mean of the middle two.
    let mut four = three();
    let mut extra = base();
    extra.e2e.as_mut().unwrap()[0].tps = 1000.0;
    four.push(extra);
    let m4 = reduce(&four).unwrap();
    // 1000, 1300, 1366.5, 1400.25: (1300 + 1366.5) / 2.
    assert_eq!(
        m4.values["e2e.headwater-p256.tps"].median.as_f64(),
        Some(1333.25)
    );
}

#[test]
fn spread_flag_is_set_above_ten_percent() {
    let m = reduce(&three()).unwrap();
    // 1300 to 1400.25 is under ten percent of the lowest.
    assert!(!m.values["e2e.headwater-p256.tps"].spread_flag);
    // 5000 to 6200 is over it.
    assert!(m.values["inprocess.headwater-p256.apply_per_second"].spread_flag);
    // Runs that agree are not flagged.
    assert!(!m.values["sizes.headwater-p256.envelope_bytes"].spread_flag);
    // The boundary: exactly ten percent is not above it.
    assert!(!spread_flag(100.0, 110.0));
    assert!(spread_flag(100.0, 110.5));
    assert!(!spread_flag(100.0, 100.0));
    assert!(spread_flag(1000.0, 1101.0));
}

#[test]
fn spread_flag_with_a_zero_lowest() {
    let m = reduce(&three()).unwrap();
    // 0, 0, 2: the highest is not zero.
    assert!(m.values["lane_sweep.headwater-p256.1.reanchors"].spread_flag);
    // 0, 0, 0 is not a spread.
    assert!(!spread_flag(0.0, 0.0));
    assert!(spread_flag(0.0, 0.5));
    let all_zero = vec![base(), base()];
    assert!(
        !reduce(&all_zero).unwrap().values["lane_sweep.headwater-p256.1.reanchors"].spread_flag
    );
}

#[test]
fn refuses_zero_runs() {
    let err = reduce(&[]).unwrap_err();
    assert!(err.contains("no run"), "{err}");
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("median.json");
    let o = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .arg("median")
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("no run"));
    assert!(!out.exists());
}

#[test]
fn refuses_mixed_quick_and_full_runs() {
    let mut quick = base();
    quick.quick = true;
    let err = reduce(&[base(), quick]).unwrap_err();
    assert!(err.contains("quick and full"), "{err}");
}

#[test]
fn refuses_runs_from_different_commits() {
    let mut other = base();
    other.machine.commit = "def5678".into();
    let err = reduce(&[base(), other]).unwrap_err();
    assert!(err.contains("different commits"), "{err}");
    assert!(err.contains("abc1234") && err.contains("def5678"), "{err}");
}

#[test]
fn refuses_a_key_missing_from_one_run() {
    let mut short = base();
    short.e2e = None;
    let err = reduce(&[base(), short]).unwrap_err();
    assert!(err.contains("e2e.headwater-p256."), "{err}");
    assert!(err.contains("run 2"), "{err}");
    // A key only a later run has is not asked for.
    let mut short = base();
    short.e2e = None;
    assert!(reduce(&[short, base()]).is_ok());
}

#[test]
fn median_json_roundtrips() {
    let m = reduce(&three()).unwrap();
    let text = m.to_json().unwrap();
    assert_eq!(Median::from_json(&text).unwrap(), m);
    // The command writes the same file.
    let dir = tempfile::tempdir().unwrap();
    let mut paths = Vec::new();
    for (i, r) in three().iter().enumerate() {
        let p = dir.path().join(format!("run{i}.json"));
        std::fs::write(&p, r.to_json().unwrap()).unwrap();
        paths.push(p);
    }
    let out = dir.path().join("sub").join("median.json");
    let o = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .arg("median")
        .arg("--runs")
        .args(&paths)
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), text);
    // Mixed runs fail with a message and a non-zero exit, writing nothing.
    let mut quick = three()[0].clone();
    quick.quick = true;
    let q = dir.path().join("quick.json");
    std::fs::write(&q, quick.to_json().unwrap()).unwrap();
    let bad = dir.path().join("bad.json");
    let o = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .arg("median")
        .arg("--runs")
        .arg(&paths[0])
        .arg(&q)
        .arg("-o")
        .arg(&bad)
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("quick and full"));
    assert!(!bad.exists());
}

#[test]
fn median_keeps_the_profile_level() {
    let m = reduce(&three()).unwrap();
    for key in [
        "sizes.cnsa.headwater-p384.core_bytes",
        "sizes.cnsa.attestation_bytes",
        "reassign_sizes.cnsa.p384.reclaim_bytes",
        "inprocess.cnsa.headwater-p384.apply_per_second",
        "e2e.cnsa.headwater-static-ml-dsa-87.tps",
        "primitives.kem.p384-ml-kem-1024.encapsulate_us",
    ] {
        assert!(m.values.contains_key(key), "{key}");
    }
    // The default profile's keys have no profile segment, and neither profile's rows are
    // folded into the other's.
    assert!(m.values.contains_key("e2e.headwater-p256.tps"));
    assert!(!m.values.keys().any(|k| k.starts_with("e2e.default.")));
    assert_ne!(
        m.values["e2e.headwater-p256.tps"].median.as_f64(),
        m.values["e2e.cnsa.headwater-p384.tps"].median.as_f64()
    );
}
