// SPDX-License-Identifier: Apache-2.0

//! `hw tour build`: resolve the storyboard against one real run into `tour.json`.
//! Nothing here decides a number: values come from the run's results file, the
//! structured transcripts and the protocol text.

use super::check::{Context, check, claim_values};
use super::storyboard::{Placeholder, Scene, Show, Storyboard, parse};
use crate::benchkeys;
use crate::demo::{blocks, registered};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The working title of the tour.
pub const TITLE: &str =
    "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed";

/// Significant figures a measured number is stated to.
const FIGURES: i32 = 3;

/// What a build reads.
pub struct Inputs<'a> {
    pub storyboard: &'a str,
    pub claims_md: &'a str,
    pub protocol_md: &'a str,
    /// Scenario id to its structured transcript (`<id>.json`).
    pub transcripts: &'a BTreeMap<String, Value>,
    /// A benchmark `results.json`.
    pub results: &'a Value,
}

struct ClaimRow {
    sentence: String,
    kind: String,
    evidence: String,
}

fn claim_rows(md: &str) -> BTreeMap<String, ClaimRow> {
    md.lines()
        .filter(|l| l.starts_with("| C-"))
        .filter_map(|l| {
            let cells: Vec<&str> = l
                .trim()
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            (cells.len() >= 5).then(|| {
                (
                    cells[0].to_string(),
                    ClaimRow {
                        sentence: cells[1].to_string(),
                        kind: cells[2].to_string(),
                        evidence: cells[4].trim_matches('`').to_string(),
                    },
                )
            })
        })
        .collect()
}

/// `x` to `FIGURES` significant figures, written without an exponent.
fn format_figures(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return "0".to_string();
    }
    let magnitude = x.abs().log10().floor() as i32;
    let scale = 10f64.powi(FIGURES - 1 - magnitude);
    let rounded = (x * scale).round() / scale;
    let decimals = (FIGURES - 1 - magnitude).max(0) as usize;
    format!("{rounded:.decimals$}")
}

fn number(results: &Value, key: &str) -> Option<f64> {
    benchkeys::lookup(results, key)?.as_f64()
}

/// The value a claim states in this run: its evidence's key (or ratio of keys) in the
/// results, exact for a size and to three figures otherwise.
fn claim_value(row: &ClaimRow, results: &Value) -> Result<String, String> {
    if let Some(key) = row.evidence.strip_prefix("bench: ") {
        let key = key.trim();
        let v = number(results, key).ok_or_else(|| format!("the results have no {key}"))?;
        return Ok(if row.kind == "size" {
            format!("{v:.0}")
        } else {
            format_figures(v)
        });
    }
    if let Some(pair) = row.evidence.strip_prefix("ratio: ") {
        let keys: Vec<&str> = pair.split(" / ").map(str::trim).collect();
        if let [a, b] = keys[..] {
            let top = number(results, a).ok_or_else(|| format!("the results have no {a}"))?;
            let bottom = number(results, b).ok_or_else(|| format!("the results have no {b}"))?;
            if bottom == 0.0 {
                return Err(format!("{b} is zero"));
            }
            return Ok(format_figures(top / bottom));
        }
    }
    Err("the claim's evidence is not a benchmark key or a ratio".to_string())
}

fn measured_value(transcript: &Value, name: &str) -> Option<String> {
    transcript
        .get("events")?
        .as_array()?
        .iter()
        .find(|e| {
            e.get("kind").and_then(Value::as_str) == Some("measured")
                && e.get("name").and_then(Value::as_str) == Some(name)
        })?
        .get("value")?
        .as_str()
        .map(str::to_string)
}

/// The unit of a benchmark value, from the field its key ends with.
fn unit_of(key: &str) -> &'static str {
    let field = key.rsplit('.').next().unwrap_or(key);
    match field {
        "bytes_per_day" => "bytes per day",
        "tps" | "tps_per_party" => "transactions per second",
        "apply_per_second" => "apply calls per second",
        "keys_per_second" => "keys per second",
        "p50_ms" | "p99_ms" => "milliseconds",
        "reanchors" => "re-anchors",
        f if f.ends_with("_ns") => "nanoseconds",
        f if f.ends_with("_bytes") => "bytes",
        _ => "",
    }
}

/// The heading and the text of a numbered section of the protocol, up to the next
/// heading of the same or a higher level.
fn protocol_section(text: &str, section: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let level = |l: &str| l.chars().take_while(|c| *c == '#').count();
    let start = lines.iter().position(|l| {
        l.starts_with('#')
            && l.trim_start_matches('#')
                .split_whitespace()
                .next()
                .is_some_and(|n| n.trim_end_matches('.') == section)
    })?;
    let depth = level(lines[start]);
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.starts_with('#') && level(l) <= depth)
        .map_or(lines.len(), |i| start + 1 + i);
    Some((
        lines[start].trim_start_matches('#').trim().to_string(),
        lines[start + 1..end].join("\n").trim().to_string(),
    ))
}

fn resolve_narration(
    scene: &Scene,
    board: &Storyboard,
    rows: &BTreeMap<String, ClaimRow>,
    inputs: &Inputs,
    errors: &mut Vec<String>,
) -> String {
    let mut out = String::new();
    let mut rest = scene.narration.as_str();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            errors.push(format!(
                "scene {}: an unclosed brace in the narration",
                scene.id
            ));
            return out;
        };
        let name = &after[..close];
        rest = &after[close + 1..];
        let resolved = match board.placeholders.get(name) {
            None => Err("it is not declared".to_string()),
            Some(Placeholder::Claim(id)) => rows
                .get(id)
                .ok_or_else(|| format!("unknown claim {id}"))
                .and_then(|row| {
                    claim_value(row, inputs.results).map_err(|e| format!("claim {id}: {e}"))
                }),
            Some(Placeholder::Measured { scenario, measured }) => inputs
                .transcripts
                .get(scenario)
                .ok_or_else(|| format!("no transcript for {scenario}"))
                .and_then(|t| {
                    measured_value(t, measured)
                        .ok_or_else(|| format!("{scenario} has no measured value {measured}"))
                }),
        };
        match resolved {
            Ok(v) => out.push_str(&v),
            Err(e) => {
                errors.push(format!("scene {}: placeholder {{{name}}}: {e}", scene.id));
                out.push_str(&format!("{{{name}}}"));
            }
        }
    }
    out.push_str(rest);
    out
}

fn resolve_show(scene: &str, show: &Show, inputs: &Inputs, errors: &mut Vec<String>) -> Value {
    match show {
        Show::Transcript(assertion) => {
            let scenario = assertion.split('-').next().unwrap_or("");
            let Some(t) = inputs.transcripts.get(scenario) else {
                errors.push(format!(
                    "scene {scene}: no transcript for {scenario} ({assertion})"
                ));
                return Value::Null;
            };
            let lines = blocks::block_lines(t, assertion);
            if lines.is_empty() {
                errors.push(format!(
                    "scene {scene}: the {scenario} transcript has no {assertion}"
                ));
            } else if !blocks::assertion_held(t, assertion) {
                errors.push(format!("scene {scene}: assertion {assertion} did not hold"));
            }
            json!({
                "kind": "transcript",
                "source": assertion,
                "holds": blocks::assertion_held(t, assertion),
                "lines": lines,
            })
        }
        Show::Bench(key) => match benchkeys::lookup(inputs.results, key) {
            Some(value) => json!({
                "kind": "bench",
                "source": key,
                "value": value,
                "unit": unit_of(key),
            }),
            None => {
                errors.push(format!("scene {scene}: the results have no {key}"));
                Value::Null
            }
        },
        Show::File { file, section } => match protocol_section(inputs.protocol_md, section) {
            Some((heading, text)) => json!({
                "kind": "file",
                "source": format!("{file} section {section}"),
                "heading": heading,
                "text": text,
            }),
            None => {
                errors.push(format!("scene {scene}: {file} has no section {section}"));
                Value::Null
            }
        },
    }
}

/// Every problem of a failed build, one line each, or the tour.
pub fn build(inputs: &Inputs) -> Result<Value, Vec<String>> {
    let registered = registered();
    let scenarios: Vec<&str> = registered.iter().map(|s| s.id).collect();
    let assertions: Vec<&str> = registered
        .iter()
        .flat_map(|s| s.assertions.iter().copied())
        .collect();
    let problems = check(
        inputs.storyboard,
        &Context {
            claims_md: inputs.claims_md,
            protocol_md: inputs.protocol_md,
            assertions: &assertions,
            scenarios: &scenarios,
        },
    );
    if !problems.is_empty() {
        return Err(problems.iter().map(ToString::to_string).collect());
    }
    let board = parse(inputs.storyboard).map_err(|e| vec![e])?;
    let rows = claim_rows(inputs.claims_md);
    let known = claim_values(inputs.claims_md);
    debug_assert!(known.keys().all(|k| rows.contains_key(k)));
    let mut errors = Vec::new();
    let mut scenes = Vec::new();
    for scene in &board.scenes {
        let narration = resolve_narration(scene, &board, &rows, inputs, &mut errors);
        let claims: Vec<Value> = scene
            .claims
            .iter()
            .filter_map(|id| {
                rows.get(id)
                    .map(|r| json!({ "id": id, "sentence": r.sentence }))
            })
            .collect();
        let shows: Vec<Value> = scene
            .shows
            .iter()
            .map(|s| resolve_show(&scene.id, s, inputs, &mut errors))
            .collect();
        let mut o = Map::new();
        o.insert("id".into(), json!(scene.id));
        o.insert("title".into(), json!(scene.title));
        o.insert("narration".into(), json!(narration));
        o.insert("claims".into(), Value::Array(claims));
        o.insert("shows".into(), Value::Array(shows));
        scenes.push(Value::Object(o));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let machine = inputs
        .results
        .get("machine")
        .cloned()
        .unwrap_or(Value::Null);
    let commit = machine.get("commit").cloned().unwrap_or(Value::Null);
    Ok(json!({
        "title": TITLE,
        "commit": commit,
        "machine": machine,
        "scenes": scenes,
    }))
}
