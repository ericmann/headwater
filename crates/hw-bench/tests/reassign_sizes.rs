// SPDX-License-Identifier: Apache-2.0

use hw_bench::model::Results;
use hw_bench::reassign_sizes::{LANES, measure};
use hw_bench::report::render;
use hw_bench::thresholds::is_size_key;
use hw_bench::{config_from_env, run_static};
use hw_cli::benchkeys::{lookup, numeric_keys};

const FIELDS: [&str; 8] = [
    "domain_link_bytes",
    "unassign_bytes",
    "evidence_1_bytes",
    "evidence_16_bytes",
    "evidence_256_bytes",
    "assign_bytes",
    "reclaim_bytes",
    "assign_attestation_share_ppm",
];

fn results() -> Results {
    Results {
        reassign_sizes: Some(measure().unwrap()),
        ..Results::default()
    }
}

#[test]
fn every_reassignment_size_is_measured_for_both_lanes() {
    let doc = serde_json::to_value(results()).unwrap();
    let keys = numeric_keys(&doc);
    for lane in LANES {
        for field in FIELDS {
            let key = format!("reassign_sizes.{}.{field}", lane.name());
            let value = lookup(&doc, &key).and_then(|v| v.as_u64());
            assert!(value.is_some_and(|v| v > 0), "{key}: {value:?}");
            assert!(keys.contains(&key), "{key} is not listed");
            assert!(is_size_key(&key), "{key} is not gated exactly");
        }
    }
    // The measurement is part of the static step.
    let ran = run_static(Results::default(), &config_from_env().unwrap(), true).unwrap();
    assert_eq!(ran.reassign_sizes, Some(measure().unwrap()));
}

#[test]
fn sizes_are_identical_across_runs() {
    assert_eq!(measure().unwrap(), measure().unwrap());
}

#[test]
fn evidence_grows_with_the_batch_size() {
    for row in measure().unwrap() {
        // One path node of 32 bytes per doubling.
        assert_eq!(row.evidence_16_bytes - row.evidence_1_bytes, 4 * 32);
        assert_eq!(row.evidence_256_bytes - row.evidence_16_bytes, 4 * 32);
        // The assign carries the bundle; the reclaim carries the assign's.
        assert!(row.assign_bytes > row.evidence_1_bytes, "{}", row.lane);
        assert!(row.reclaim_bytes > row.assign_bytes, "{}", row.lane);
    }
}

#[test]
fn attestation_share_is_printed() {
    let results = results();
    let report = render(&results);
    for row in results.reassign_sizes.unwrap() {
        let share = row.assign_attestation_share_ppm;
        // ML-DSA-65 signatures are 3309 bytes.
        assert_eq!(share, 3309 * 1_000_000 / row.assign_bytes);
        assert!(
            report
                .lines()
                .any(|l| l.starts_with(&format!("| {} |", row.lane))
                    && l.contains(&share.to_string())),
            "{}",
            row.lane
        );
    }
}
