// SPDX-License-Identifier: Apache-2.0

use hw_bench::check::{Class, check};
use hw_bench::median::reduce;
use hw_bench::model::Results;
use hw_bench::thresholds::{
    TABLE_FULL, TABLE_MACHINE, TABLE_QUICK, TABLE_SIZES, TABLE_TIMINGS, Thresholds, is_size_key,
    is_throughput_key, is_timing_key, rewrite_only,
};
use std::path::Path;
use std::process::Command;

const FIXTURE: &str = include_str!("fixtures/results.json");
/// The share of a baseline a run must reach by default, as `Config` has it.
fn default_floor_ppm() -> u32 {
    hw_types::config::Config::default().bench.floor_ratio_ppm
}

fn results() -> Results {
    Results::from_json(FIXTURE).unwrap()
}

/// Thresholds taken from the fixture itself (a full run).
fn thresholds() -> Thresholds {
    Thresholds::default().from_median(&reduce(&[results()]).unwrap())
}

#[test]
fn sizes_must_equal_exactly() {
    let t = thresholds();
    assert!(t.sizes.len() > 20);
    let ok = check(&results(), &t, default_floor_ppm());
    assert_eq!(ok.verdict(), ("hw-bench check: PASS".to_string(), true));
    // One byte more, one byte fewer: both fail.
    for delta in [1i64, -1] {
        let mut r = results();
        let row = &mut r.sizes.as_mut().unwrap()[0];
        row.authorization_bytes = (row.authorization_bytes as i64 + delta) as u64;
        let out = check(&r, &t, default_floor_ppm());
        assert_eq!(out.verdict().0, "hw-bench check: FAIL sizes", "{delta}");
        assert!(
            out.comparisons.iter().any(|c| c.class == Class::Sizes
                && !c.ok
                && c.key.ends_with("authorization_bytes"))
        );
    }
    // A scheme size and a delegation size are exact too.
    let mut r = results();
    r.schemes.as_mut().unwrap()[0].sig_bytes += 1;
    assert_eq!(
        check(&r, &t, default_floor_ppm()).verdict().0,
        "hw-bench check: FAIL sizes"
    );
    let mut r = results();
    r.delegations.as_mut().unwrap()[0].delegation_bytes += 1;
    assert_eq!(
        check(&r, &t, default_floor_ppm()).verdict().0,
        "hw-bench check: FAIL sizes"
    );
}

#[test]
fn a_size_key_missing_from_the_thresholds_fails() {
    let mut t = thresholds();
    let key = "sizes.headwater-p256.core_bytes".to_string();
    assert!(t.sizes.remove(&key).is_some());
    let out = check(&results(), &t, default_floor_ppm());
    assert_eq!(out.verdict().0, "hw-bench check: FAIL sizes");
    let line = out
        .comparisons
        .iter()
        .find(|c| c.key == key)
        .expect("the uncommitted key is reported");
    assert!(!line.ok);
    assert_eq!(line.expected, "not in the thresholds");
    // And a committed key missing from the results fails the other way round.
    let mut r = results();
    r.schemes = None;
    let out = check(&r, &thresholds(), default_floor_ppm());
    assert_eq!(out.verdict().0, "hw-bench check: FAIL sizes");
    assert!(out.comparisons.iter().any(|c| c.measured == "missing"));
}

fn tps_floor() -> f64 {
    // The baseline is the fixture's 1366.5 and the floor half of it.
    1366.5 * f64::from(default_floor_ppm()) / 1_000_000.0
}

#[test]
fn throughput_below_the_floor_fails() {
    let mut r = results();
    r.e2e.as_mut().unwrap()[0].tps = tps_floor() - 0.01;
    let out = check(&r, &thresholds(), default_floor_ppm());
    assert_eq!(out.verdict().0, "hw-bench check: FAIL throughput");
    let c = out
        .comparisons
        .iter()
        .find(|c| c.key == "e2e.headwater-p256.tps")
        .unwrap();
    assert!(!c.ok);
    // Every other comparison still passes.
    assert_eq!(out.comparisons.iter().filter(|c| !c.ok).count(), 1);
}

#[test]
fn throughput_at_the_floor_passes() {
    let mut r = results();
    r.e2e.as_mut().unwrap()[0].tps = tps_floor();
    let out = check(&r, &thresholds(), default_floor_ppm());
    assert_eq!(out.verdict().0, "hw-bench check: PASS", "{}", out.render());
    // Faster than the baseline is fine.
    r.e2e.as_mut().unwrap()[0].tps = 99_999.0;
    assert!(check(&r, &thresholds(), default_floor_ppm()).verdict().1);
}

#[test]
fn the_floor_comes_from_config() {
    // 60 percent of the baseline: above the default floor, below a stricter one.
    let mut r = results();
    r.e2e.as_mut().unwrap()[0].tps = 1366.5 * 0.6;
    assert!(check(&r, &thresholds(), default_floor_ppm()).verdict().1);
    assert!(!check(&r, &thresholds(), 700_000).verdict().1);
    // The command reads the key from its environment, as every `Config` key is.
    let dir = tempfile::tempdir().unwrap();
    let results_path = dir.path().join("results.json");
    std::fs::write(&results_path, r.to_json().unwrap()).unwrap();
    let thresholds_path = dir.path().join("thresholds.toml");
    std::fs::write(&thresholds_path, thresholds().to_toml().unwrap()).unwrap();
    let run = |ppm: Option<&str>| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hw-bench"));
        cmd.arg("check")
            .arg("--results")
            .arg(&results_path)
            .arg("--thresholds")
            .arg(&thresholds_path)
            .env_remove("HW_BENCH_FLOOR_RATIO_PPM");
        if let Some(p) = ppm {
            cmd.env("HW_BENCH_FLOOR_RATIO_PPM", p);
        }
        cmd.output().unwrap()
    };
    assert_eq!(run(None).status.code(), Some(0));
    assert_eq!(run(Some("700000")).status.code(), Some(1));
    assert_eq!(run(Some("0")).status.code(), Some(0));
}

#[test]
fn every_comparison_is_printed_before_the_exit() {
    let t = thresholds();
    let mut r = results();
    // Two failures, one of each class.
    r.sizes.as_mut().unwrap()[0].core_bytes += 1;
    r.e2e.as_mut().unwrap()[0].tps = 1.0;
    let out = check(&r, &t, default_floor_ppm());
    let text = out.render();
    let lines: Vec<&str> = text.lines().collect();
    // One line per committed key of both classes, and the verdict last.
    let (_, baseline) = t.baseline(false);
    assert_eq!(lines.len(), t.sizes.len() + baseline.len() + 1, "{text}");
    for key in t.sizes.keys().chain(baseline.keys()) {
        assert!(
            lines.iter().any(|l| l.contains(key)),
            "{key} is not printed"
        );
    }
    assert_eq!(lines.iter().filter(|l| l.ends_with(" FAIL")).count(), 2);
    assert_eq!(*lines.last().unwrap(), "hw-bench check: FAIL sizes");
    // The command prints the same, and exits 1.
    let dir = tempfile::tempdir().unwrap();
    let rp = dir.path().join("r.json");
    let tp = dir.path().join("t.toml");
    std::fs::write(&rp, r.to_json().unwrap()).unwrap();
    std::fs::write(&tp, t.to_toml().unwrap()).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .args(["check", "--results"])
        .arg(&rp)
        .arg("--thresholds")
        .arg(&tp)
        .env_remove("HW_BENCH_FLOOR_RATIO_PPM")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&o.stdout), text);
}

#[test]
fn last_line_names_the_first_failing_class() {
    let t = thresholds();
    let mut both = results();
    both.sizes.as_mut().unwrap()[0].core_bytes += 1;
    both.e2e.as_mut().unwrap()[0].tps = 1.0;
    assert_eq!(
        check(&both, &t, default_floor_ppm()).verdict().0,
        "hw-bench check: FAIL sizes"
    );
    let mut slow = results();
    slow.e2e.as_mut().unwrap()[0].tps = 1.0;
    assert_eq!(
        check(&slow, &t, default_floor_ppm()).verdict().0,
        "hw-bench check: FAIL throughput"
    );
    assert_eq!(
        check(&results(), &t, default_floor_ppm())
            .render()
            .lines()
            .last(),
        Some("hw-bench check: PASS")
    );
}

#[test]
fn a_missing_baseline_table_fails() {
    let mut t = thresholds();
    // The results are a full run; only [quick] is left.
    t.quick = t.full.clone();
    t.full.clear();
    let out = check(&results(), &t, default_floor_ppm());
    assert_eq!(out.verdict().0, "hw-bench check: FAIL throughput");
    assert!(
        out.render().contains("no baseline [full]"),
        "{}",
        out.render()
    );
    // The same thresholds are fine for a quick run.
    let mut quick = results();
    quick.quick = true;
    assert!(check(&quick, &t, default_floor_ppm()).verdict().1);
}

#[test]
fn zero_comparisons_is_a_failure() {
    // No thresholds at all.
    let out = check(&results(), &Thresholds::default(), default_floor_ppm());
    assert!(!out.verdict().1);
    assert!(out.render().contains("FAIL"), "{}", out.render());
    // Thresholds, but a results file with nothing in it.
    let out = check(&Results::default(), &thresholds(), default_floor_ppm());
    assert!(!out.verdict().1);
    assert!(
        out.comparisons
            .iter()
            .all(|c| !c.ok && c.measured == "missing")
    );
    // Nothing on either side.
    assert!(
        !check(
            &Results::default(),
            &Thresholds::default(),
            default_floor_ppm()
        )
        .verdict()
        .1
    );
}

#[test]
fn thresholds_command_keeps_the_other_tables() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("thresholds.toml");
    let run = |median: &hw_bench::median::Median| {
        let m = dir.path().join("median.json");
        std::fs::write(&m, median.to_json().unwrap()).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
            .args(["thresholds", "--median"])
            .arg(&m)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        Thresholds::parse(&std::fs::read_to_string(&out).unwrap()).unwrap()
    };
    // A full median fills [sizes], [full], [timings] and [machine].
    let full = run(&reduce(&[results()]).unwrap());
    assert!(!full.sizes.is_empty() && !full.full.is_empty() && !full.timings.is_empty());
    assert!(full.quick.is_empty());
    assert_eq!(full.machine["cpu_model"].as_str(), Some("Fixture CPU 9000"));
    assert_eq!(full.machine["commit"].as_str(), Some("abc1234"));
    assert!(full.timings.keys().all(|k| is_timing_key(k)));
    // A quick median replaces [sizes] and [quick] and leaves the rest.
    let mut quick_run = results();
    quick_run.quick = true;
    quick_run.e2e.as_mut().unwrap()[0].tps = 7.5;
    quick_run.sizes.as_mut().unwrap()[0].core_bytes = 1;
    let after = run(&reduce(&[quick_run]).unwrap());
    assert_eq!(after.full, full.full);
    assert_eq!(after.timings, full.timings);
    assert_eq!(after.machine, full.machine);
    assert_eq!(after.quick["e2e.headwater-p256.tps"].as_f64(), Some(7.5));
    assert_eq!(
        after.sizes["sizes.headwater-p256.core_bytes"].as_u64(),
        Some(1)
    );
    // And the file the command wrote is what `parse` and `to_toml` agree on.
    assert_eq!(Thresholds::parse(&after.to_toml().unwrap()).unwrap(), after);
}

#[test]
fn committed_thresholds_parse_and_use_known_keys() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/bench/thresholds.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    let t = Thresholds::parse(&text).unwrap();
    assert!(!t.sizes.is_empty(), "[{TABLE_SIZES}] is empty");
    assert!(!t.quick.is_empty(), "[{TABLE_QUICK}] is empty");
    assert!(t.sizes.keys().all(|k| is_size_key(k)));
    for table in [&t.full, &t.quick] {
        assert!(table.keys().all(|k| is_throughput_key(k)));
        assert!(table.values().all(|n| n.as_f64().is_some_and(|x| x > 0.0)));
    }
    assert!(t.timings.keys().all(|k| is_timing_key(k)));
    // The tables are the ones the file documents, and no other.
    let root: toml::Table = text.parse().unwrap();
    for name in root.keys() {
        assert!(
            [
                TABLE_SIZES,
                TABLE_FULL,
                TABLE_QUICK,
                TABLE_TIMINGS,
                TABLE_MACHINE
            ]
            .contains(&name.as_str()),
            "{name}"
        );
    }
    // Every size key is one a results file has: the grammar of `hw_cli::benchkeys`.
    let doc = serde_json::to_value(results()).unwrap();
    let known = hw_cli::benchkeys::numeric_keys(&doc);
    for key in t
        .sizes
        .keys()
        .filter(|k| k.starts_with("sizes.") || k.starts_with("schemes."))
    {
        assert!(known.contains(key), "{key} is not a key a results file has");
    }
}

#[test]
fn committed_thresholds_have_all_five_tables() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/bench/thresholds.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    let root: toml::Table = text.parse().unwrap();
    for name in [
        TABLE_SIZES,
        TABLE_FULL,
        TABLE_QUICK,
        TABLE_TIMINGS,
        TABLE_MACHINE,
    ] {
        let table = root
            .get(name)
            .and_then(toml::Value::as_table)
            .unwrap_or_else(|| panic!("the thresholds have no [{name}]"));
        assert!(!table.is_empty(), "[{name}] is empty");
    }
    let t = Thresholds::parse(&text).unwrap();
    // A full run's baselines cover every kind of rate a quick run's do.
    let kinds = |table: &std::collections::BTreeMap<String, serde_json::Number>| {
        table
            .keys()
            .map(|k| k.split('.').next().unwrap().to_string())
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(kinds(&t.full), kinds(&t.quick));
    // The machine table describes the machine the baselines were taken on.
    for field in [
        "cpu_model",
        "cores",
        "memory_bytes",
        "kernel",
        "docker_server_version",
        "commit",
    ] {
        assert!(t.machine.contains_key(field), "[machine] has no {field}");
    }
    assert!(t.machine["cores"].as_integer().is_some_and(|c| c >= 1));
    // Timings are recorded for every primitive and every delegation verification.
    assert!(t.timings.keys().any(|k| k.starts_with("primitives.")));
    assert!(t.timings.keys().any(|k| k.starts_with("delegations.")));
}

/// A thresholds file as written by hand, so that any reformatting would show.
fn hand_written() -> String {
    let t = thresholds();
    let mut text = t.to_toml().unwrap();
    // A quick table with one e2e key, one stale e2e key and one other key.
    text = text.replace(
        "[quick]\n",
        "[quick]\n\"derivation.p256.keys_per_second\" =   17.0\n\
         \"e2e.headwater-p256.tps\" = 1.5\n\"e2e.gone.tps\" = 2.5\n",
    );
    text.replace("\n[machine]", "\n# a comment that must survive\n[machine]")
}

fn quick_median(tps: f64) -> hw_bench::median::Median {
    let mut r = results();
    r.quick = true;
    r.e2e.as_mut().unwrap()[0].tps = tps;
    reduce(&[r]).unwrap()
}

#[test]
fn thresholds_only_rewrites_keys_under_the_prefix() {
    let before = hand_written();
    let after = rewrite_only(&before, &quick_median(4242.5), "e2e.").unwrap();
    let t = Thresholds::parse(&after).unwrap();
    assert_eq!(t.quick["e2e.headwater-p256.tps"].as_f64(), Some(4242.5));
    assert!(!t.quick.contains_key("e2e.gone.tps"));
    assert_eq!(
        t.quick["derivation.p256.keys_per_second"].as_f64(),
        Some(17.0)
    );
    // Only [quick] has the key: the full table keeps its own value.
    let was = Thresholds::parse(&before).unwrap();
    assert_eq!(t.full, was.full);
    assert_eq!(t.sizes, was.sizes);
    assert_eq!(t.timings, was.timings);
    assert_eq!(t.machine, was.machine);
    // A key the file lacks is added to its table.
    let bare = thresholds().to_toml().unwrap();
    let added = rewrite_only(&bare, &quick_median(7.5), "e2e.").unwrap();
    let t = Thresholds::parse(&added).unwrap();
    assert_eq!(t.quick["e2e.headwater-p256.tps"].as_f64(), Some(7.5));
    // A prefix with nothing under it is a failure, not a quiet success.
    assert!(rewrite_only(&before, &quick_median(1.0), "nothing.").is_err());
}

#[test]
fn thresholds_only_leaves_other_lines_byte_for_byte() {
    let before = hand_written();
    let after = rewrite_only(&before, &quick_median(4242.5), "e2e.").unwrap();
    let keep = |text: &str| -> Vec<String> {
        let mut quick = false;
        text.split_inclusive('\n')
            .filter(|l| {
                if l.starts_with('[') {
                    quick = l.starts_with("[quick]");
                }
                !(quick && l.starts_with("\"e2e."))
            })
            .map(str::to_string)
            .collect()
    };
    assert_eq!(keep(&after), keep(&before));
    // The command does the same to a file.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("thresholds.toml");
    let median = dir.path().join("median.json");
    std::fs::write(&file, &before).unwrap();
    std::fs::write(&median, quick_median(4242.5).to_json().unwrap()).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .args(["thresholds", "--only", "e2e.", "--median"])
        .arg(&median)
        .arg("--out")
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), after);
}

#[test]
fn the_0_3_rates_are_gated_and_their_latencies_only_recorded() {
    use hw_bench::thresholds::{is_size_key, is_throughput_key, is_timing_key};
    for rate in [
        "reassign.coop-main.round_trips_per_second",
        "domains.1.tps",
        "domains.3.tps",
    ] {
        assert!(is_throughput_key(rate) && !is_timing_key(rate) && !is_size_key(rate));
    }
    for time in [
        "reassign.coop-main.p50_ms",
        "reassign.coop-main.p99_ms",
        "accumulating.2-of-3.wall_ms",
    ] {
        assert!(is_timing_key(time) && !is_throughput_key(time) && !is_size_key(time));
    }
    // A reassignment size is neither.
    assert!(is_size_key("reassign_sizes.p256.assign_bytes"));
    assert!(!is_timing_key("reassign_sizes.p256.assign_bytes"));
}

/// The results with every measurement of the `cnsa` profile taken out.
fn without_cnsa() -> Results {
    let mut r = results();
    r.cnsa_sizes = None;
    r.cnsa_totals = None;
    r.cnsa_reassign_sizes = None;
    r.cnsa_inprocess = None;
    r.cnsa_e2e = None;
    r
}

#[test]
fn check_fails_on_a_missing_profile() {
    let t = thresholds();
    // Both classes hold cnsa keys, and the results never ran the profile.
    assert!(t.sizes.keys().any(|k| k.starts_with("sizes.cnsa.")));
    assert!(t.full.keys().any(|k| k.starts_with("e2e.cnsa.")));
    let out = check(&without_cnsa(), &t, default_floor_ppm());
    assert!(!out.verdict().1, "{}", out.render());
    assert!(out.failed(Class::Sizes));
    assert!(out.failed(Class::Throughput));
    // With the profile present the same thresholds pass.
    let ok = check(&results(), &t, default_floor_ppm());
    assert_eq!(ok.verdict().0, "hw-bench check: PASS", "{}", ok.render());
}

#[test]
fn check_names_the_missing_profile() {
    let t = thresholds();
    let out = check(&without_cnsa(), &t, default_floor_ppm());
    let text = out.render();
    assert!(
        text.contains("the results hold no measurement of the cnsa profile"),
        "{text}"
    );
    // A results file that has the default profile only never reads as a pass for lack of
    // a comparison: the profile's own keys are listed as missing too.
    assert!(
        text.contains("sizes.cnsa.headwater-p384.core_bytes measured missing"),
        "{text}"
    );
}
