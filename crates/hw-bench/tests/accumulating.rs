// SPDX-License-Identifier: Apache-2.0

use hw_bench::accumulating::measure;
use hw_bench::model::Results;
use hw_bench::report::render;
use hw_bench::thresholds::{is_size_key, is_timing_key};
use hw_bench::{config_from_env, run_static};
use hw_cli::benchkeys::lookup;
use hw_types::config::Config;

#[test]
fn two_of_three_and_five_of_seven_rounds_are_measured() {
    let ran = run_static(Results::default(), &config_from_env().unwrap(), true).unwrap();
    let rows = ran.accumulating.clone().unwrap();
    let rounds: Vec<&str> = rows.iter().map(|r| r.round.as_str()).collect();
    assert_eq!(rounds, ["2-of-3", "5-of-7"]);
    assert_eq!(rows[0].submissions, 4);
    assert_eq!(rows[1].submissions, 7);
    let doc = serde_json::to_value(&ran).unwrap();
    let report = render(&ran);
    for row in &rows {
        assert!(row.envelope_bytes > 0 && row.wall_ms > 0.0, "{row:?}");
        // The create is apart: every signatory authorizes it, which a round never needs.
        assert!(row.create_bytes > 0, "{row:?}");
        let bytes = format!("accumulating.{}.envelope_bytes", row.round);
        let wall = format!("accumulating.{}.wall_ms", row.round);
        assert_eq!(
            lookup(&doc, &bytes).and_then(|v| v.as_u64()),
            Some(row.envelope_bytes)
        );
        assert!(lookup(&doc, &wall).and_then(|v| v.as_f64()).is_some());
        assert!(is_size_key(&bytes) && !is_timing_key(&bytes));
        assert!(is_timing_key(&wall) && !is_size_key(&wall));
        assert!(
            report
                .lines()
                .any(|l| l.starts_with(&format!("| {} |", row.round))
                    && l.contains(&row.envelope_bytes.to_string()))
        );
    }
}

#[test]
fn round_bytes_are_identical_across_runs() {
    let sizes = || -> Vec<(u64, u64)> {
        measure(&Config::default())
            .unwrap()
            .iter()
            .map(|r| (r.envelope_bytes, r.create_bytes))
            .collect()
    };
    assert_eq!(sizes(), sizes());
}

#[test]
fn round_bytes_grow_with_k() {
    let rows = measure(&Config::default()).unwrap();
    let (two, five) = (&rows[0], &rows[1]);
    assert!(five.envelope_bytes > two.envelope_bytes);
    assert!(five.create_bytes > two.create_bytes);
    // Three more approvals, each an envelope of one authorization: the revealed P-256 key,
    // signature and next commitment alone are 129 bytes.
    let each = (five.envelope_bytes - two.envelope_bytes) / 3;
    assert!(each > 129 && each < 1000, "{each}");
    assert_eq!((five.envelope_bytes - two.envelope_bytes) % 3, 0);
}
