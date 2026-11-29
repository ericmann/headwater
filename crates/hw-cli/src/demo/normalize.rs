// SPDX-License-Identifier: Apache-2.0

//! The normaliser: turns a transcript's events into a stable text. It reads typed
//! events, never raw text, so a value can only be replaced because it is typed as
//! something that varies. It holds no verdict word.

use super::transcript::{Event, EventKind};
use std::collections::BTreeMap;

struct Tokens {
    times: BTreeMap<u64, usize>,
    ids: BTreeMap<&'static str, BTreeMap<String, usize>>,
}

impl Tokens {
    fn time(&mut self, micros: u64) -> String {
        let next = self.times.len();
        let n = *self.times.entry(micros).or_insert(next);
        format!("<t{n}>")
    }

    fn id(&mut self, kind: &'static str, value: &str) -> String {
        let map = self.ids.entry(kind).or_default();
        let next = map.len() + 1;
        let n = *map.entry(value.to_string()).or_insert(next);
        format!("<{kind}-{n}>")
    }
}

/// The normalised lines of scenario `id`.
pub fn normalize(id: &str, events: &[Event]) -> Vec<String> {
    let mut tokens = Tokens {
        times: BTreeMap::new(),
        ids: BTreeMap::new(),
    };
    let mut out = Vec::new();
    for e in events {
        if e.env_dependent {
            continue;
        }
        let line = match e.kind {
            EventKind::Event => match (e.record_time, &e.text) {
                (Some(t), Some(text)) => format!("[{id}] t={} {text}", tokens.time(t)),
                _ => e.line.clone(),
            },
            EventKind::Outcome => match (e.record_time, &e.outcome, e.batch) {
                (Some(t), Some(outcome), Some(_)) => {
                    format!(
                        "[{id}] t={} outcome={outcome} batch=<batch>",
                        tokens.time(t)
                    )
                }
                _ => e.line.clone(),
            },
            EventKind::Measured => measured_line(id, e, &mut tokens),
            _ => e.line.clone(),
        };
        out.push(line);
    }
    out
}

fn measured_line(id: &str, e: &Event, tokens: &mut Tokens) -> String {
    let (Some(name), Some(value)) = (&e.name, &e.value) else {
        return e.line.clone();
    };
    let shown = match e.value_kind.as_deref() {
        Some("time") => match e.record_time {
            Some(t) => tokens.time(t),
            None => value.clone(),
        },
        Some("duration") => "<dur>".to_string(),
        Some("id") => match e.id_kind {
            Some(kind) => tokens.id(kind.as_str(), value),
            None => value.clone(),
        },
        _ => value.clone(),
    };
    format!("[{id}] measured {name}={shown}")
}
