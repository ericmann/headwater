// SPDX-License-Identifier: Apache-2.0

use hw_bench::model::Results;
use hw_bench::primitives::{measure_derivation, measure_kem, measure_primitives};
use hw_bench::sweeps::QUICK;
use hw_cli::benchkeys::{lookup, numeric_keys};

fn results() -> Results {
    Results {
        primitives: Some(measure_primitives(QUICK).unwrap()),
        kem: Some(measure_kem(QUICK).unwrap()),
        derivation: Some(measure_derivation(QUICK).unwrap()),
        ..Results::default()
    }
}

fn number(doc: &serde_json::Value, key: &str) -> f64 {
    lookup(doc, key)
        .and_then(|v| v.as_f64())
        .unwrap_or_else(|| panic!("{key} is not measured"))
}

#[test]
fn p384_and_ml_dsa_87_sign_and_verify_are_measured() {
    let doc = serde_json::to_value(results()).unwrap();
    let keys = numeric_keys(&doc);
    for scheme in ["p384", "ml-dsa-87"] {
        for op in ["sign", "verify"] {
            for field in ["median_ns", "p99_ns"] {
                let key = format!("primitives.{scheme}.{op}.{field}");
                assert!(number(&doc, &key) > 0.0, "{key}");
                assert!(keys.contains(&key), "{key} is not listed");
            }
            let median = number(&doc, &format!("primitives.{scheme}.{op}.median_ns"));
            let p99 = number(&doc, &format!("primitives.{scheme}.{op}.p99_ns"));
            assert!(p99 >= median, "{scheme} {op}");
        }
    }
}

#[test]
fn both_sealing_sets_are_measured() {
    let doc = serde_json::to_value(results()).unwrap();
    let keys = numeric_keys(&doc);
    for set in ["x25519-ml-kem-768", "p384-ml-kem-1024"] {
        for op in ["encapsulate_us", "decapsulate_us"] {
            let key = format!("primitives.kem.{set}.{op}");
            assert!(number(&doc, &key) > 0.0, "{key}");
            assert!(keys.contains(&key), "{key} is not listed");
        }
    }
}

#[test]
fn p384_derivation_is_measured() {
    let doc = serde_json::to_value(results()).unwrap();
    let key = "derivation.p384.keys_per_second";
    assert!(number(&doc, key) > 0.0);
    assert!(numeric_keys(&doc).iter().any(|k| k == key));
    // P-384 takes a 48-byte candidate and so more hashing and rejection than P-256.
    assert!(number(&doc, "derivation.p256.keys_per_second") > 0.0);
}
