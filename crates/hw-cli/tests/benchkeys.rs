// SPDX-License-Identifier: Apache-2.0

use hw_cli::benchkeys::{lookup, numeric_keys};
use serde_json::{Value, json};

/// A results file with one row in every section, and one two-row section.
fn results() -> Value {
    json!({
        "machine": {
            "cpu_model": "Fixture CPU", "cores": 8, "memory_bytes": 1024,
            "kernel": "6.1", "docker_server_version": "26.1.3", "commit": "abc"
        },
        "config": {"batch.interval_ms": "50"},
        "quick": false,
        "sizes": [
            {"mode": "headwater-p256", "authorization_bytes": 209, "core_bytes": 129,
             "envelope_bytes": 351, "not_wired_into_ledger": false},
            {"mode": "direct-mldsa44", "authorization_bytes": 2532, "core_bytes": 2452,
             "envelope_bytes": 2674, "not_wired_into_ledger": false}
        ],
        "schemes": [
            {"scheme": "p256", "pk_bytes": 33, "sig_bytes": 64},
            {"scheme": "falcon-512", "pk_bytes": 897, "sig_bytes": 666}
        ],
        "primitives": [
            {"scheme": "ml-dsa-65", "operation": "sign", "count": 10, "median_ns": 5, "p99_ns": 9},
            {"scheme": "ml-dsa-65", "operation": "verify", "count": 10, "median_ns": 3, "p99_ns": 4}
        ],
        "inprocess": [
            {"mode": "headwater-p256", "transactions": 100, "accepted": 100, "apply_per_second": 1234.5}
        ],
        "e2e": [
            {"mode": "headwater-p256", "parties": 3, "duration_secs": 30, "accepted": 900,
             "tps": 30.5, "p50_ms": 70.0, "p99_ms": 120.25}
        ],
        "lane_sweep": [
            {"mode": "headwater-p256", "lanes": 1, "tps_per_party": 10.5, "reanchors": 0},
            {"mode": "headwater-p256", "lanes": 4, "tps_per_party": 20.5, "reanchors": 2}
        ],
        "derivation": [
            {"alg": "p256", "count": 1000, "keys_per_second": 50000.0}
        ],
        "delegations": [
            {"root_alg": "ml-dsa-65", "delegation_bytes": 3500, "verify_count": 100,
             "verify_median_ns": 1000, "verify_p99_ns": 2000}
        ],
        "storage": [
            {"mode": "headwater-p256", "envelope_bytes": 351, "target_tps": 10000,
             "bytes_per_day": 303264000000u64, "kind": "arithmetic"}
        ],
        "merkle": [
            {"log2_n": 10, "n": 1024, "extra_bytes": 320, "kind": "arithmetic"}
        ]
    })
}

#[test]
fn lookup_resolves_every_key_shape() {
    let r = results();
    let cases: [(&str, Value); 20] = [
        ("machine.cores", json!(8)),
        ("machine.cpu_model", json!("Fixture CPU")),
        ("machine.docker_server_version", json!("26.1.3")),
        ("sizes.headwater-p256.authorization_bytes", json!(209)),
        ("sizes.direct-mldsa44.core_bytes", json!(2452)),
        ("sizes.direct-mldsa44.envelope_bytes", json!(2674)),
        ("schemes.falcon-512.pk_bytes", json!(897)),
        ("schemes.p256.sig_bytes", json!(64)),
        ("primitives.ml-dsa-65.sign.median_ns", json!(5)),
        ("primitives.ml-dsa-65.verify.p99_ns", json!(4)),
        ("inprocess.headwater-p256.apply_per_second", json!(1234.5)),
        ("e2e.headwater-p256.tps", json!(30.5)),
        ("e2e.headwater-p256.p99_ms", json!(120.25)),
        ("lane_sweep.headwater-p256.4.tps_per_party", json!(20.5)),
        ("lane_sweep.headwater-p256.4.reanchors", json!(2)),
        ("derivation.p256.keys_per_second", json!(50000.0)),
        ("delegations.ml-dsa-65.delegation_bytes", json!(3500)),
        ("delegations.ml-dsa-65.verify_p99_ns", json!(2000)),
        (
            "storage.headwater-p256.bytes_per_day",
            json!(303_264_000_000u64),
        ),
        ("merkle.10.extra_bytes", json!(320)),
    ];
    for (key, want) in cases {
        assert_eq!(lookup(&r, key), Some(want), "{key}");
    }
}

#[test]
fn unknown_key_is_none() {
    let r = results();
    for key in [
        "",
        "machine",
        "machine.nothing",
        "sizes",
        "sizes.headwater-p256",
        "sizes.headwater-p256.nothing",
        "sizes.no-such-mode.core_bytes",
        "sizes.headwater-p256.core_bytes.extra",
        "primitives.ml-dsa-65.sign",
        "primitives.ml-dsa-65.sign.count",
        "lane_sweep.headwater-p256.3.tps_per_party",
        "lane_sweep.headwater-p256.tps_per_party",
        "merkle.11.extra_bytes",
        "nothing.at.all",
        // A field that exists in the file but is not in the grammar.
        "e2e.headwater-p256.accepted",
        "sizes.headwater-p256.not_wired_into_ledger",
    ] {
        assert_eq!(lookup(&r, key), None, "{key:?}");
    }
    // A section the file does not hold.
    assert_eq!(lookup(&json!({"machine": {}}), "sizes.a.core_bytes"), None);
    assert_eq!(lookup(&json!({}), "machine.cores"), None);
}

#[test]
fn numeric_keys_lists_every_number_once() {
    let keys = numeric_keys(&results());
    // machine: 2 numbers; sizes 2 rows x 3; schemes 2 x 2; primitives 2 x 2;
    // inprocess 1; e2e 3; lane_sweep 2 x 2; derivation 1; delegations 3; storage 1; merkle 1.
    assert_eq!(
        keys.len(),
        2 + 6 + 4 + 4 + 1 + 3 + 4 + 1 + 3 + 1 + 1,
        "{keys:?}"
    );
    let mut unique = keys.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique, keys, "sorted, each once");
    assert!(keys.contains(&"machine.cores".to_string()));
    assert!(!keys.contains(&"machine.cpu_model".to_string()));
    assert!(keys.contains(&"lane_sweep.headwater-p256.1.reanchors".to_string()));
    // A duplicated row does not list its keys twice.
    let mut doubled = results();
    let row = doubled["schemes"][0].clone();
    doubled["schemes"].as_array_mut().unwrap().push(row);
    assert_eq!(numeric_keys(&doubled), keys);
    assert!(numeric_keys(&json!({})).is_empty());
}

#[test]
fn lookup_and_numeric_keys_agree() {
    let r = results();
    for key in numeric_keys(&r) {
        let v = lookup(&r, &key).unwrap_or_else(|| panic!("{key} does not resolve"));
        assert!(v.is_number(), "{key} is {v}");
    }
    // The committed fixture of the report tests is a real-shaped file: the same holds.
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../hw-bench/tests/fixtures/results.json"),
    )
    .unwrap();
    let fixture: Value = serde_json::from_str(&text).unwrap();
    let keys = numeric_keys(&fixture);
    assert!(keys.len() > 40, "{}", keys.len());
    for key in keys {
        assert!(lookup(&fixture, &key).unwrap().is_number(), "{key}");
    }
}
