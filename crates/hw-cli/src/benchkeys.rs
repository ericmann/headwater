// SPDX-License-Identifier: Apache-2.0

//! Dotted keys into a benchmark results file. One key names one number (or, for
//! `machine`, one field), so a claim or a threshold can point at it. `hw-bench` imports
//! this module and not the reverse, which is why it lives here.
//!
//! The grammar, one key per number:
//!
//! ```text
//! machine.<field>
//! sizes.<mode>.authorization_bytes | core_bytes | envelope_bytes
//! sizes.cnsa.<mode>.authorization_bytes | core_bytes | envelope_bytes
//! sizes.cnsa.attestation_bytes | sealed2_overhead_bytes | evidence_bytes | genesis2_bytes
//! reassign_sizes.cnsa.<lane>.<record>_bytes | evidence_<entries>_bytes
//! reassign_sizes.<lane>.<record>_bytes | evidence_<entries>_bytes
//! reassign_sizes.<lane>.assign_attestation_share_ppm
//! reassign.<route>.round_trips_per_second | p50_ms | p99_ms
//! domains.<count>.tps
//! accumulating.<k>-of-<n>.create_bytes | envelope_bytes | wall_ms
//! schemes.<identifier>.pk_bytes | sig_bytes
//! primitives.<scheme>.<sign|verify>.median_ns | p99_ns
//! primitives.kem.<set>.encapsulate_us | decapsulate_us
//! inprocess.cnsa.<mode>.apply_per_second
//! e2e.cnsa.<mode>.tps | p50_ms | p99_ms
//! inprocess.<mode>.apply_per_second
//! e2e.<mode>.tps | p50_ms | p99_ms
//! lane_sweep.<mode>.<lanes>.tps_per_party | reanchors
//! derivation.<alg>.keys_per_second
//! delegations.<root alg>.delegation_bytes | verify_median_ns | verify_p99_ns
//! storage.<mode>.bytes_per_day
//! merkle.<log2 n>.extra_bytes
//! ```
//!
//! `<mode>`, `<scheme>`, `<alg>` and the like are the row's own identifier as it is in the
//! file. Counts such as the number of operations behind a median are not keys.

use serde_json::Value;

/// One section of the results: where its rows are, which fields of a row name it and
/// which fields are the numbers.
struct Section {
    /// The first segment of a key.
    name: &'static str,
    /// The field of the results file that holds the rows; a section of the same `name` may
    /// read another field, which is how a profile adds one more object level to a key.
    file: &'static str,
    ids: &'static [&'static str],
    values: &'static [&'static str],
}

const SECTIONS: [Section; 21] = [
    Section {
        name: "sizes",
        file: "sizes",
        ids: &["mode"],
        values: &["authorization_bytes", "core_bytes", "envelope_bytes"],
    },
    Section {
        name: "reassign_sizes",
        file: "reassign_sizes",
        ids: &["lane"],
        values: &[
            "domain_link_bytes",
            "unassign_bytes",
            "evidence_1_bytes",
            "evidence_16_bytes",
            "evidence_256_bytes",
            "assign_bytes",
            "reclaim_bytes",
            "assign_attestation_share_ppm",
        ],
    },
    Section {
        name: "sizes",
        file: "static_lane_sizes",
        ids: &["mode"],
        values: &["authorization_bytes", "core_bytes", "envelope_bytes"],
    },
    Section {
        name: "sizes",
        file: "cnsa_sizes",
        ids: &["profile", "mode"],
        values: &["authorization_bytes", "core_bytes", "envelope_bytes"],
    },
    Section {
        name: "sizes",
        file: "cnsa_totals",
        ids: &["profile"],
        values: &[
            "attestation_bytes",
            "sealed2_overhead_bytes",
            "evidence_bytes",
            "genesis2_bytes",
        ],
    },
    Section {
        name: "reassign_sizes",
        file: "cnsa_reassign_sizes",
        ids: &["profile", "lane"],
        values: &[
            "domain_link_bytes",
            "unassign_bytes",
            "evidence_1_bytes",
            "evidence_16_bytes",
            "evidence_256_bytes",
            "assign_bytes",
            "reclaim_bytes",
            "assign_attestation_share_ppm",
        ],
    },
    Section {
        name: "reassign",
        file: "reassign",
        ids: &["route"],
        values: &["round_trips_per_second", "p50_ms", "p99_ms"],
    },
    Section {
        name: "domains",
        file: "domains",
        ids: &["domains"],
        values: &["tps"],
    },
    Section {
        name: "accumulating",
        file: "accumulating",
        ids: &["round"],
        values: &["create_bytes", "envelope_bytes", "wall_ms"],
    },
    Section {
        name: "schemes",
        file: "schemes",
        ids: &["scheme"],
        values: &["pk_bytes", "sig_bytes"],
    },
    Section {
        name: "primitives",
        file: "primitives",
        ids: &["scheme", "operation"],
        values: &["median_ns", "p99_ns"],
    },
    Section {
        name: "primitives",
        file: "kem",
        ids: &["kind", "scheme"],
        values: &["encapsulate_us", "decapsulate_us"],
    },
    Section {
        name: "inprocess",
        file: "cnsa_inprocess",
        ids: &["profile", "mode"],
        values: &["apply_per_second"],
    },
    Section {
        name: "inprocess",
        file: "inprocess",
        ids: &["mode"],
        values: &["apply_per_second"],
    },
    Section {
        name: "e2e",
        file: "cnsa_e2e",
        ids: &["profile", "mode"],
        values: &["tps", "p50_ms", "p99_ms"],
    },
    Section {
        name: "e2e",
        file: "e2e",
        ids: &["mode"],
        values: &["tps", "p50_ms", "p99_ms"],
    },
    Section {
        name: "lane_sweep",
        file: "lane_sweep",
        ids: &["mode", "lanes"],
        values: &["tps_per_party", "reanchors"],
    },
    Section {
        name: "derivation",
        file: "derivation",
        ids: &["alg"],
        values: &["keys_per_second"],
    },
    Section {
        name: "delegations",
        file: "delegations",
        ids: &["root_alg"],
        values: &["delegation_bytes", "verify_median_ns", "verify_p99_ns"],
    },
    Section {
        name: "storage",
        file: "storage",
        ids: &["mode"],
        values: &["bytes_per_day"],
    },
    Section {
        name: "merkle",
        file: "merkle",
        ids: &["log2_n"],
        values: &["extra_bytes"],
    },
];

/// A row identifier as it appears in a key: a string as it is, a number in decimal.
fn id_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn rows<'a>(results: &'a Value, section: &Section) -> impl Iterator<Item = &'a Value> {
    results
        .get(section.file)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// The key of one value of one row, if the row carries every identifier.
fn row_key(section: &Section, row: &Value, value: &str) -> Option<String> {
    let mut parts = vec![section.name.to_string()];
    for id in section.ids {
        parts.push(id_text(row.get(*id)?)?);
    }
    parts.push(value.to_string());
    Some(parts.join("."))
}

/// What `key` names in `results`, or `None` when the key is not in the grammar or the
/// results hold no such row.
pub fn lookup(results: &Value, key: &str) -> Option<Value> {
    let (head, rest) = key.split_once('.')?;
    if head == "machine" {
        return results.get("machine")?.get(rest).cloned();
    }
    // `<ids...>.<value>`: the identifiers may not contain a dot, so split from the left.
    let parts: Vec<&str> = rest.split('.').collect();
    SECTIONS
        .iter()
        .filter(|s| s.name == head)
        .filter(|s| parts.len() == s.ids.len() + 1 && s.values.contains(&parts[s.ids.len()]))
        .find_map(|section| {
            let value = parts[section.ids.len()];
            rows(results, section)
                .find(|row| {
                    section.ids.iter().zip(&parts).all(|(id, want)| {
                        row.get(*id)
                            .and_then(id_text)
                            .is_some_and(|have| have == *want)
                    })
                })
                .and_then(|row| row.get(value))
                .cloned()
        })
}

/// Every key whose value in `results` is a number, sorted, each once.
pub fn numeric_keys(results: &Value) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(machine) = results.get("machine").and_then(Value::as_object) {
        for (field, v) in machine {
            if v.is_number() {
                keys.push(format!("machine.{field}"));
            }
        }
    }
    for section in &SECTIONS {
        for row in rows(results, section) {
            for value in section.values {
                if row.get(*value).is_some_and(Value::is_number)
                    && let Some(key) = row_key(section, row, value)
                {
                    keys.push(key);
                }
            }
        }
    }
    keys.sort();
    keys.dedup();
    keys
}
