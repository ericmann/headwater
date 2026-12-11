// SPDX-License-Identifier: Apache-2.0

use hw_bench::model::Results;
use hw_bench::reassign_sizes::{CNSA_LANES, measure_cnsa};
use hw_bench::sizes::{
    measure_cnsa_sizes, measure_delegations, measure_schemes, measure_static_lane_sizes,
};
use hw_bench::sweeps::counts;
use hw_bench::thresholds::is_size_key;
use hw_cli::benchkeys::{lookup, numeric_keys};

fn results() -> Results {
    let (cnsa_sizes, cnsa_totals) = measure_cnsa_sizes().unwrap();
    Results {
        static_lane_sizes: Some(measure_static_lane_sizes().unwrap()),
        cnsa_sizes: Some(cnsa_sizes),
        cnsa_totals: Some(cnsa_totals),
        cnsa_reassign_sizes: Some(measure_cnsa().unwrap()),
        schemes: Some(measure_schemes().unwrap()),
        delegations: Some(measure_delegations(counts(true)).unwrap()),
        ..Results::default()
    }
}

fn value(doc: &serde_json::Value, key: &str) -> u64 {
    lookup(doc, key)
        .and_then(|v| v.as_u64())
        .unwrap_or_else(|| panic!("{key} is not measured"))
}

#[test]
fn every_cnsa_size_is_measured() {
    let doc = serde_json::to_value(results()).unwrap();
    let keys = numeric_keys(&doc);
    let mut wanted: Vec<String> = Vec::new();
    for mode in ["headwater-p384", "headwater-static-ml-dsa-87"] {
        for field in ["core_bytes", "authorization_bytes", "envelope_bytes"] {
            wanted.push(format!("sizes.cnsa.{mode}.{field}"));
        }
    }
    for mode in ["headwater-static-ml-dsa-44", "headwater-static-ml-dsa-65"] {
        for field in ["core_bytes", "authorization_bytes", "envelope_bytes"] {
            wanted.push(format!("sizes.{mode}.{field}"));
        }
    }
    wanted.push("delegations.ml-dsa-87.delegation_bytes".into());
    for scheme in ["p384", "ml-dsa-87"] {
        for field in ["pk_bytes", "sig_bytes"] {
            wanted.push(format!("schemes.{scheme}.{field}"));
        }
    }
    for field in [
        "attestation_bytes",
        "sealed2_overhead_bytes",
        "evidence_bytes",
        "genesis2_bytes",
    ] {
        wanted.push(format!("sizes.cnsa.{field}"));
    }
    for lane in CNSA_LANES {
        for field in [
            "unassign_bytes",
            "assign_bytes",
            "reclaim_bytes",
            "evidence_1_bytes",
        ] {
            wanted.push(format!("reassign_sizes.cnsa.{}.{field}", lane.name()));
        }
    }
    assert!(wanted.iter().any(|k| k.contains("p384")));
    for key in &wanted {
        assert!(value(&doc, key) > 0, "{key}");
        assert!(keys.contains(key), "{key} is not listed");
        assert!(is_size_key(key), "{key} is not gated exactly");
    }
}

#[test]
fn p384_core_is_177_bytes() {
    let doc = serde_json::to_value(results()).unwrap();
    // The revealed key (49), the signature (96) and the next commitment (32).
    assert_eq!(value(&doc, "sizes.cnsa.headwater-p384.core_bytes"), 177);
    assert_eq!(
        value(&doc, "sizes.cnsa.headwater-p384.core_bytes"),
        value(&doc, "schemes.p384.pk_bytes") + value(&doc, "schemes.p384.sig_bytes") + 32
    );
}

#[test]
fn sizes_are_identical_across_runs() {
    let a = serde_json::to_value(results()).unwrap();
    let b = serde_json::to_value(results()).unwrap();
    let keys = numeric_keys(&a);
    assert!(!keys.is_empty());
    for key in keys.iter().filter(|k| is_size_key(k)) {
        assert_eq!(lookup(&a, key), lookup(&b, key), "{key}");
    }
}

#[test]
fn after_quantum_day_lanes_are_measured() {
    let doc = serde_json::to_value(results()).unwrap();
    // A larger signature costs more on the wire, lane for lane.
    let envelope = |mode: &str| value(&doc, &format!("sizes.{mode}.envelope_bytes"));
    assert!(envelope("headwater-static-ml-dsa-65") > envelope("headwater-static-ml-dsa-44"));
    assert!(
        value(&doc, "sizes.cnsa.headwater-static-ml-dsa-87.envelope_bytes")
            > envelope("headwater-static-ml-dsa-65")
    );
    // A Static lane reveals no key: its authorization carries the signature and the
    // fixed-length next-commitment field, and the key sits in the delegation.
    assert_eq!(
        value(&doc, "sizes.cnsa.headwater-static-ml-dsa-87.core_bytes"),
        value(&doc, "schemes.ml-dsa-87.sig_bytes") + 32
    );
}
