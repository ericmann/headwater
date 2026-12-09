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
//! reassign_sizes.<lane>.<record>_bytes | evidence_<entries>_bytes
//! reassign_sizes.<lane>.assign_attestation_share_ppm
//! reassign.<route>.round_trips_per_second | p50_ms | p99_ms
//! domains.<count>.tps
//! accumulating.<k>-of-<n>.create_bytes | envelope_bytes | wall_ms
//! schemes.<identifier>.pk_bytes | sig_bytes
//! primitives.<scheme>.<sign|verify>.median_ns | p99_ns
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
    name: &'static str,
    ids: &'static [&'static str],
    values: &'static [&'static str],
}

const SECTIONS: [Section; 14] = [
    Section {
        name: "sizes",
        ids: &["mode"],
        values: &["authorization_bytes", "core_bytes", "envelope_bytes"],
    },
    Section {
        name: "reassign_sizes",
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
        name: "reassign",
        ids: &["route"],
        values: &["round_trips_per_second", "p50_ms", "p99_ms"],
    },
    Section {
        name: "domains",
        ids: &["domains"],
        values: &["tps"],
    },
    Section {
        name: "accumulating",
        ids: &["round"],
        values: &["create_bytes", "envelope_bytes", "wall_ms"],
    },
    Section {
        name: "schemes",
        ids: &["scheme"],
        values: &["pk_bytes", "sig_bytes"],
    },
    Section {
        name: "primitives",
        ids: &["scheme", "operation"],
        values: &["median_ns", "p99_ns"],
    },
    Section {
        name: "inprocess",
        ids: &["mode"],
        values: &["apply_per_second"],
    },
    Section {
        name: "e2e",
        ids: &["mode"],
        values: &["tps", "p50_ms", "p99_ms"],
    },
    Section {
        name: "lane_sweep",
        ids: &["mode", "lanes"],
        values: &["tps_per_party", "reanchors"],
    },
    Section {
        name: "derivation",
        ids: &["alg"],
        values: &["keys_per_second"],
    },
    Section {
        name: "delegations",
        ids: &["root_alg"],
        values: &["delegation_bytes", "verify_median_ns", "verify_p99_ns"],
    },
    Section {
        name: "storage",
        ids: &["mode"],
        values: &["bytes_per_day"],
    },
    Section {
        name: "merkle",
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
        .get(section.name)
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
    let section = SECTIONS.iter().find(|s| s.name == head)?;
    // `<ids...>.<value>`: the identifiers may not contain a dot, so split from the left.
    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() != section.ids.len() + 1 {
        return None;
    }
    let value = parts[section.ids.len()];
    if !section.values.contains(&value) {
        return None;
    }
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
