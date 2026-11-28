// SPDX-License-Identifier: Apache-2.0

//! The lines of an assertion: the part of a scenario's transcript that leads to one
//! numbered expectation. It is what an excerpt of a transcript means in `hw tour` and in
//! the evidence export. Read from the structured transcript (`<id>.json`), the lines are
//! the text lines of `<id>.txt`, whole and verbatim.

use serde_json::Value;

/// The index range, in the transcript's events, of the lines of `assertion_id`: from the
/// first event after the last line of the assertion before it (or from the start of the
/// scenario) up to and including the last line that carries `assertion_id`. `None` when no
/// event carries it.
pub fn block_range(transcript_json: &Value, assertion_id: &str) -> Option<(usize, usize)> {
    let events = transcript_json.get("events")?.as_array()?;
    fn carries(e: &Value) -> Option<&str> {
        e.get("assertion").and_then(Value::as_str)
    }
    let first = events
        .iter()
        .position(|e| carries(e) == Some(assertion_id))?;
    let last = events
        .iter()
        .rposition(|e| carries(e) == Some(assertion_id))?;
    let start = events[..first]
        .iter()
        .rposition(|e| carries(e).is_some())
        .map_or(0, |i| i + 1);
    Some((start, last))
}

/// The whole text lines of the block of `assertion_id`, or none if the transcript has no
/// such assertion.
pub fn block_lines(transcript_json: &Value, assertion_id: &str) -> Vec<String> {
    let Some((start, last)) = block_range(transcript_json, assertion_id) else {
        return Vec::new();
    };
    transcript_json["events"]
        .as_array()
        .map(|events| {
            events[start..=last]
                .iter()
                .filter_map(|e| e.get("line").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Whether every event that carries `assertion_id` holds.
pub fn assertion_held(transcript_json: &Value, assertion_id: &str) -> bool {
    let Some(events) = transcript_json.get("events").and_then(Value::as_array) else {
        return false;
    };
    let mut seen = false;
    for e in events {
        if e.get("assertion").and_then(Value::as_str) == Some(assertion_id) {
            seen = true;
            if e.get("holds").and_then(Value::as_bool) != Some(true) {
                return false;
            }
        }
    }
    seen
}
