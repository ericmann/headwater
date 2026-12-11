// SPDX-License-Identifier: Apache-2.0

//! `hw-bench evidence`: resolve the twenty slots of SPEC 6.12 from the transcripts of a
//! demo run and the medians of benchmark runs, and write `machine.json`, `slots.json` and
//! `EVIDENCE.md`. The Markdown is rendered from the two JSON files and never edited.

use crate::median::Median;
use crate::report::ProfileTables;
use crate::slots::{SLOTS, Slot, Source, selects, unit_of};
use hw_cli::demo::blocks::{assertion_held, block_lines};
use serde_json::{Map, Value, json};
use std::path::Path;

pub const MACHINE_FILE: &str = "machine.json";
pub const SLOTS_FILE: &str = "slots.json";
pub const EVIDENCE_FILE: &str = "EVIDENCE.md";
/// Where the median file lives in the evidence directory, as `slots.json` names it.
const MEDIAN_SOURCE: &str = "bench/median.json";

/// What the slots are resolved from.
pub struct Inputs<'a> {
    /// A directory holding `<scenario>.json` for each scenario, as the demo wrote them.
    pub transcripts: &'a Path,
    pub median: &'a Median,
    pub commit: &'a str,
    /// The output of `uname -srm`.
    pub uname: &'a str,
    pub docker_version: &'a str,
}

/// The two JSON documents.
#[derive(Clone, Debug, PartialEq)]
pub struct Evidence {
    pub machine: Value,
    pub slots: Value,
}

fn machine_json(inputs: &Inputs<'_>) -> Value {
    let m = &inputs.median.machine;
    json!({
        "commit": inputs.commit,
        "uname": inputs.uname,
        "cpu_model": m.cpu_model,
        "cores": m.cores,
        "memory_bytes": m.memory_bytes,
        "kernel": m.kernel,
        "docker_server_version": inputs.docker_version,
        "container_cpu_limit": m.container_cpu_limit,
        "container_memory_limit": m.container_memory_limit,
    })
}

fn base_entry(slot: &Slot, commit: &str) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("id".into(), json!(slot.id));
    o.insert("title".into(), json!(slot.title));
    o.insert("commit".into(), json!(commit));
    o
}

fn resolve(slot: &Slot, inputs: &Inputs<'_>, machine: &Value) -> Result<Value, String> {
    let mut o = base_entry(slot, inputs.commit);
    match slot.source {
        Source::Machine => {
            o.insert("kind".into(), json!("machine"));
            o.insert("source_file".into(), json!(MACHINE_FILE));
            o.insert("source_id".into(), json!("machine"));
            o.insert("arithmetic".into(), json!(false));
            let fields = machine.as_object().ok_or("machine.json is not an object")?;
            if fields.is_empty() {
                return Err("the machine description is empty".to_string());
            }
            let values: Vec<Value> = fields
                .iter()
                .map(
                    |(k, v)| json!({"key": format!("machine.{k}"), "value": v, "unit": unit_of(k)}),
                )
                .collect();
            o.insert("values".into(), Value::Array(values));
        }
        Source::Measurement {
            number,
            select,
            arithmetic,
        } => {
            o.insert("kind".into(), json!("measurement"));
            o.insert("source_file".into(), json!(MEDIAN_SOURCE));
            o.insert("source_id".into(), json!(format!("measurement {number}")));
            o.insert("arithmetic".into(), json!(arithmetic));
            let values: Vec<Value> = inputs
                .median
                .values
                .iter()
                .filter(|(k, _)| selects(select, k))
                .map(|(k, s)| {
                    json!({
                        "key": k,
                        "value": s.median,
                        "unit": unit_of(k),
                        "lowest": s.min,
                        "highest": s.max,
                        "spread_flag": s.spread_flag,
                    })
                })
                .collect();
            if values.is_empty() {
                return Err(format!("no benchmark value for measurement {number}"));
            }
            o.insert("values".into(), Value::Array(values));
        }
        Source::Transcript {
            scenario,
            assertions,
        } => {
            let file = inputs.transcripts.join(format!("{scenario}.json"));
            let text = std::fs::read_to_string(&file)
                .map_err(|e| format!("read {}: {e}", file.display()))?;
            let transcript: Value =
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
            let mut lines: Vec<String> = Vec::new();
            for id in assertions {
                if !assertion_held(&transcript, id) {
                    return Err(format!(
                        "assertion {id} did not hold or is not in {scenario}"
                    ));
                }
                let block = block_lines(&transcript, id);
                if block.is_empty() {
                    return Err(format!("assertion {id} has no lines in {scenario}"));
                }
                lines.extend(block);
            }
            o.insert("kind".into(), json!("transcript"));
            o.insert(
                "source_file".into(),
                json!(format!("transcripts/{scenario}.json")),
            );
            o.insert("source_id".into(), json!(scenario));
            o.insert("arithmetic".into(), json!(false));
            o.insert("assertions".into(), json!(assertions));
            o.insert("lines".into(), json!(lines));
        }
    }
    Ok(Value::Object(o))
}

/// Resolve every slot. If any is empty, or names an assertion that did not hold, the error
/// names every such slot and nothing is returned.
pub fn build(inputs: &Inputs<'_>) -> Result<Evidence, String> {
    let machine = machine_json(inputs);
    let mut slots = Vec::new();
    let mut problems = Vec::new();
    for slot in &SLOTS {
        match resolve(slot, inputs, &machine) {
            Ok(entry) => slots.push(entry),
            Err(e) => problems.push(format!("slot {} ({}): {e}", slot.id, slot.title)),
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    Ok(Evidence {
        machine,
        slots: Value::Array(slots),
    })
}

fn cell(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `EVIDENCE.md`, rendered from the contents of `machine.json` and `slots.json` only.
pub fn render_markdown(machine: &Value, slots: &Value) -> String {
    let mut out = String::new();
    out.push_str("# Evidence\n\n");
    out.push_str(
        "Generated from `machine.json` and `slots.json` by `hw-bench evidence`; never edited by hand. Transcript lines are verbatim; benchmark values are medians of the runs, with the lowest and highest.\n",
    );
    let commit = machine.get("commit").map_or(String::new(), cell);
    out.push_str(&format!("\nCommit: `{commit}`\n"));
    for slot in slots.as_array().into_iter().flatten() {
        let title = slot.get("title").map_or(String::new(), cell);
        out.push_str(&format!("\n## {title}\n\n"));
        let source = format!(
            "Source: `{}` ({}), commit `{}`.",
            slot.get("source_file").map_or(String::new(), cell),
            slot.get("source_id").map_or(String::new(), cell),
            slot.get("commit").map_or(String::new(), cell),
        );
        out.push_str(&source);
        out.push('\n');
        if slot.get("arithmetic").and_then(Value::as_bool) == Some(true) {
            out.push_str("\nArithmetic, computed from other measurements; not measured.\n");
        }
        if let Some(lines) = slot.get("lines").and_then(Value::as_array) {
            out.push_str("\n```text\n");
            for l in lines {
                out.push_str(&cell(l));
                out.push('\n');
            }
            out.push_str("```\n");
        }
        if let Some(values) = slot.get("values").and_then(Value::as_array) {
            let spread = values.iter().any(|v| v.get("lowest").is_some());
            out.push('\n');
            if spread {
                out.push_str("| key | value | unit | lowest | highest | runs disagree |\n| --- | --- | --- | --- | --- | --- |\n");
            } else {
                out.push_str("| key | value | unit |\n| --- | --- | --- |\n");
            }
            for v in values {
                let key = v.get("key").map_or(String::new(), cell);
                let value = v.get("value").map_or(String::new(), cell);
                let unit = v.get("unit").map_or(String::new(), cell);
                if spread {
                    let flag = v.get("spread_flag").and_then(Value::as_bool) == Some(true);
                    out.push_str(&format!(
                        "| {key} | {value} | {unit} | {} | {} | {} |\n",
                        v.get("lowest").map_or(String::new(), cell),
                        v.get("highest").map_or(String::new(), cell),
                        if flag { "yes" } else { "" }
                    ));
                } else {
                    out.push_str(&format!("| {key} | {value} | {unit} |\n"));
                }
            }
        }
    }
    out
}

/// The files of the two profile tables, in the evidence directory.
pub const PROFILES_MD: &str = "profiles.md";
pub const PROFILES_CSV: &str = "profiles.csv";
pub const AFTER_QUANTUM_DAY_MD: &str = "after-quantum-day.md";
pub const AFTER_QUANTUM_DAY_CSV: &str = "after-quantum-day.csv";

/// Write the comparison table and the after-quantum-day table into `dir`, each as Markdown
/// and as CSV.
pub fn write_profile_tables(dir: &Path, tables: &ProfileTables) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    for (name, text) in [
        (PROFILES_MD, &tables.comparison_md),
        (PROFILES_CSV, &tables.comparison_csv),
        (AFTER_QUANTUM_DAY_MD, &tables.after_quantum_day_md),
        (AFTER_QUANTUM_DAY_CSV, &tables.after_quantum_day_csv),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Write the three files into `dir`.
pub fn write(dir: &Path, evidence: &Evidence) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let put = |name: &str, text: String| {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|e| format!("write {}: {e}", path.display()))
    };
    let pretty = |v: &Value| serde_json::to_string_pretty(v).map_err(|e| e.to_string());
    put(MACHINE_FILE, pretty(&evidence.machine)? + "\n")?;
    put(SLOTS_FILE, pretty(&evidence.slots)? + "\n")?;
    put(
        EVIDENCE_FILE,
        render_markdown(&evidence.machine, &evidence.slots),
    )
}
