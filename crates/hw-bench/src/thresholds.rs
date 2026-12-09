// SPDX-License-Identifier: Apache-2.0

//! `docs/bench/thresholds.toml`: what `hw-bench check` compares a results file with.
//!
//! Five tables, each mapping a quoted benchmark key (the grammar of
//! `hw_cli::benchkeys`) to a value:
//!
//! - `[sizes]`: every size-class key, exact.
//! - `[full]` and `[quick]`: every throughput-class key of a full and of a quick run, the
//!   baseline a later run must reach a share of.
//! - `[timings]`: the primitive and delegation-verify medians, recorded and not gated.
//! - `[machine]`: the machine description of the runs the baselines come from.

use crate::median::Median;
use serde_json::Number;
use std::collections::BTreeMap;

pub const TABLE_SIZES: &str = "sizes";
pub const TABLE_FULL: &str = "full";
pub const TABLE_QUICK: &str = "quick";
pub const TABLE_TIMINGS: &str = "timings";
pub const TABLE_MACHINE: &str = "machine";

const HEADER: &str = "# Benchmark thresholds, written by `hw-bench thresholds` and read by `hw-bench check`.\n\
# [sizes] are exact; [quick] and [full] are baselines a run must reach a share of\n\
# (`bench.floor_ratio_ppm`); [timings] and [machine] are recorded, not gated.\n\n";

/// Bytes: the key sizes and signature sizes of every scheme, the bytes of every mode's
/// transaction, and the bytes of a delegation.
pub fn is_size_key(key: &str) -> bool {
    key.starts_with("sizes.")
        || key.starts_with("reassign_sizes.")
        || (key.starts_with("accumulating.") && key.ends_with("_bytes"))
        || key.starts_with("schemes.")
        || (key.starts_with("delegations.") && key.ends_with(".delegation_bytes"))
}

/// A rate: transactions, applies, derivations or reassignments per second.
pub fn is_throughput_key(key: &str) -> bool {
    let tail = |name: &str| key.ends_with(&format!(".{name}"));
    (key.starts_with("inprocess.") && tail("apply_per_second"))
        || (key.starts_with("e2e.") && tail("tps"))
        || (key.starts_with("lane_sweep.") && tail("tps_per_party"))
        || (key.starts_with("derivation.") && tail("keys_per_second"))
        || (key.starts_with("reassign.") && tail("round_trips_per_second"))
        || (key.starts_with("domains.") && tail("tps"))
}

/// A time of one operation: recorded, never gated.
pub fn is_timing_key(key: &str) -> bool {
    key.starts_with("primitives.")
        || (key.starts_with("accumulating.") && key.ends_with(".wall_ms"))
        || (key.starts_with("reassign.") && key.ends_with("_ms"))
        || (key.starts_with("delegations.")
            && key
                .rsplit('.')
                .next()
                .is_some_and(|f| f.starts_with("verify_")))
}

/// The tables of one thresholds file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thresholds {
    pub sizes: BTreeMap<String, Number>,
    pub full: BTreeMap<String, Number>,
    pub quick: BTreeMap<String, Number>,
    pub timings: BTreeMap<String, Number>,
    /// Field of `Machine` to its value as TOML holds it.
    pub machine: BTreeMap<String, toml::Value>,
}

fn number_to_toml(n: &Number) -> toml::Value {
    if let Some(i) = n.as_i64() {
        toml::Value::Integer(i)
    } else if let Some(u) = n.as_u64() {
        // TOML integers are signed 64-bit; the baselines never come near the limit.
        i64::try_from(u).map_or(toml::Value::Float(u as f64), toml::Value::Integer)
    } else {
        toml::Value::Float(n.as_f64().unwrap_or(0.0))
    }
}

fn toml_to_number(v: &toml::Value) -> Option<Number> {
    match v {
        toml::Value::Integer(i) => Some(Number::from(*i)),
        toml::Value::Float(f) => Number::from_f64(*f),
        _ => None,
    }
}

fn read_table(
    root: &toml::Table,
    name: &str,
    class: fn(&str) -> bool,
) -> Result<BTreeMap<String, Number>, String> {
    let mut out = BTreeMap::new();
    let Some(value) = root.get(name) else {
        return Ok(out);
    };
    let table = value
        .as_table()
        .ok_or_else(|| format!("[{name}] is not a table"))?;
    for (key, v) in table {
        if !class(key) {
            return Err(format!(
                "[{name}] holds the key {key}, which is not one of its class"
            ));
        }
        let n = toml_to_number(v).ok_or_else(|| format!("[{name}] {key} is not a number"))?;
        out.insert(key.clone(), n);
    }
    Ok(out)
}

impl Thresholds {
    pub fn parse(text: &str) -> Result<Thresholds, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        for name in root.keys() {
            if ![
                TABLE_SIZES,
                TABLE_FULL,
                TABLE_QUICK,
                TABLE_TIMINGS,
                TABLE_MACHINE,
            ]
            .contains(&name.as_str())
            {
                return Err(format!("unknown table [{name}]"));
            }
        }
        let machine = match root.get(TABLE_MACHINE) {
            Some(v) => v
                .as_table()
                .ok_or("[machine] is not a table")?
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            None => BTreeMap::new(),
        };
        Ok(Thresholds {
            sizes: read_table(&root, TABLE_SIZES, is_size_key)?,
            full: read_table(&root, TABLE_FULL, is_throughput_key)?,
            quick: read_table(&root, TABLE_QUICK, is_throughput_key)?,
            timings: read_table(&root, TABLE_TIMINGS, is_timing_key)?,
            machine,
        })
    }

    pub fn to_toml(&self) -> Result<String, String> {
        let mut root = toml::Table::new();
        let numbers = |m: &BTreeMap<String, Number>| {
            toml::Value::Table(
                m.iter()
                    .map(|(k, n)| (k.clone(), number_to_toml(n)))
                    .collect(),
            )
        };
        root.insert(TABLE_SIZES.into(), numbers(&self.sizes));
        root.insert(TABLE_FULL.into(), numbers(&self.full));
        root.insert(TABLE_QUICK.into(), numbers(&self.quick));
        root.insert(TABLE_TIMINGS.into(), numbers(&self.timings));
        root.insert(
            TABLE_MACHINE.into(),
            toml::Value::Table(self.machine.clone().into_iter().collect()),
        );
        let body = toml::to_string(&root).map_err(|e| e.to_string())?;
        Ok(format!("{HEADER}{body}"))
    }

    /// The throughput baseline table for a run of this mode.
    pub fn baseline(&self, quick: bool) -> (&'static str, &BTreeMap<String, Number>) {
        if quick {
            (TABLE_QUICK, &self.quick)
        } else {
            (TABLE_FULL, &self.full)
        }
    }

    /// Take `[sizes]` and the table of the median's mode from the median, and for a full
    /// median also `[timings]` and `[machine]`; the other tables stay as they are.
    pub fn from_median(mut self, median: &Median) -> Thresholds {
        self.sizes = median
            .values
            .iter()
            .filter(|(k, _)| is_size_key(k))
            .map(|(k, s)| (k.clone(), s.median.clone()))
            .collect();
        let throughput: BTreeMap<String, Number> = median
            .values
            .iter()
            .filter(|(k, _)| is_throughput_key(k))
            .map(|(k, s)| (k.clone(), s.median.clone()))
            .collect();
        if median.quick {
            self.quick = throughput;
        } else {
            self.full = throughput;
            self.timings = median
                .values
                .iter()
                .filter(|(k, _)| is_timing_key(k))
                .map(|(k, s)| (k.clone(), s.median.clone()))
                .collect();
            let m = &median.machine;
            self.machine = [
                ("cpu_model", toml::Value::String(m.cpu_model.clone())),
                ("cores", toml::Value::Integer(m.cores as i64)),
                ("memory_bytes", toml::Value::Integer(m.memory_bytes as i64)),
                ("kernel", toml::Value::String(m.kernel.clone())),
                (
                    "container_cpu_limit",
                    toml::Value::String(m.container_cpu_limit.clone()),
                ),
                (
                    "container_memory_limit",
                    toml::Value::String(m.container_memory_limit.clone()),
                ),
                (
                    "docker_server_version",
                    toml::Value::String(m.docker_server_version.clone()),
                ),
                ("commit", toml::Value::String(median.commit.clone())),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        }
        self
    }
}

/// The quoted key a table line starts with, if it is one.
fn line_key(line: &str) -> Option<&str> {
    line.strip_prefix('"')?.split_once("\" = ").map(|(k, _)| k)
}

/// Rewrite, in the text of a thresholds file, only the keys starting with `prefix` in the
/// tables `median` supplies (`[sizes]`, its mode's baseline table and, for a full median,
/// `[timings]`). Every other line stays byte for byte. A key of the prefix the file lacks
/// is added at the end of its table, and one the median lacks is dropped. A prefix the
/// median has nothing for is an error.
pub fn rewrite_only(text: &str, median: &Median, prefix: &str) -> Result<String, String> {
    Thresholds::parse(text)?;
    let fresh = Thresholds::default().from_median(median);
    let (baseline_name, baseline) = fresh.baseline(median.quick);
    let mut tables: Vec<(&str, &BTreeMap<String, Number>)> =
        vec![(TABLE_SIZES, &fresh.sizes), (baseline_name, baseline)];
    if !median.quick {
        tables.push((TABLE_TIMINGS, &fresh.timings));
    }
    let mut wanted: BTreeMap<&str, BTreeMap<&str, &Number>> = BTreeMap::new();
    for (name, table) in tables {
        wanted.insert(
            name,
            table
                .iter()
                .filter(|(k, _)| k.starts_with(prefix))
                .map(|(k, n)| (k.as_str(), n))
                .collect(),
        );
    }
    if wanted.values().all(BTreeMap::is_empty) {
        return Err(format!(
            "the median has no gated key starting with {prefix}"
        ));
    }

    let line_for = |k: &str, n: &Number| format!("\"{k}\" = {}\n", number_to_toml(n));
    let mut out = String::new();
    let mut current: Option<&str> = None;
    // Blank lines are held back so that added keys join their table, above the gap.
    let mut blank = String::new();
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end();
        if bare.is_empty() {
            blank.push_str(line);
            continue;
        }
        if let Some(name) = bare.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if let Some(left) = current.and_then(|c| wanted.remove(c)) {
                for (k, n) in left {
                    out.push_str(&line_for(k, n));
                }
            }
            current = Some(name);
        }
        out.push_str(&std::mem::take(&mut blank));
        let table = current.and_then(|c| wanted.get_mut(c));
        match (line_key(bare), table) {
            (Some(key), Some(table)) if key.starts_with(prefix) => {
                if let Some(n) = table.remove(key) {
                    out.push_str(&line_for(key, n));
                }
            }
            _ => out.push_str(line),
        }
    }
    if let Some(left) = current.and_then(|c| wanted.remove(c)) {
        for (k, n) in left {
            out.push_str(&line_for(k, n));
        }
    }
    out.push_str(&blank);
    if let Some((name, _)) = wanted.iter().find(|(_, left)| !left.is_empty()) {
        return Err(format!("the file has no [{name}] table"));
    }
    Thresholds::parse(&out)?;
    Ok(out)
}
