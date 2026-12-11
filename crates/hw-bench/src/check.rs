// SPDX-License-Identifier: Apache-2.0

//! `hw-bench check`: gate a results file. Sizes must equal their committed values; rates
//! must reach a share of their committed baseline (`bench.floor_ratio_ppm`).

use crate::model::Results;
use crate::thresholds::{Thresholds, is_size_key};
use hw_cli::benchkeys::{lookup, numeric_keys};
use serde_json::Value;

/// Parts per million in one.
const PPM_SCALE: f64 = 1_000_000.0;

/// One comparison, as it is printed.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub class: Class,
    pub key: String,
    /// What the results hold, or `missing`.
    pub measured: String,
    /// The expected value (sizes) or the floor (throughput), or what is wrong.
    pub expected: String,
    pub ok: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Sizes,
    Throughput,
}

/// Every comparison, and the verdict.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub comparisons: Vec<Comparison>,
    /// Problems that are not one key's comparison: a missing table, nothing to compare.
    pub problems: Vec<(Class, String)>,
}

impl Outcome {
    pub fn failed(&self, class: Class) -> bool {
        self.comparisons.iter().any(|c| c.class == class && !c.ok)
            || self.problems.iter().any(|(c, _)| *c == class)
    }

    /// The last line, and whether the run passes.
    pub fn verdict(&self) -> (String, bool) {
        if self.failed(Class::Sizes) {
            ("hw-bench check: FAIL sizes".to_string(), false)
        } else if self.failed(Class::Throughput) {
            ("hw-bench check: FAIL throughput".to_string(), false)
        } else {
            ("hw-bench check: PASS".to_string(), true)
        }
    }

    /// Every comparison and problem, one line each, then the verdict.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for c in &self.comparisons {
            let (name, what) = match c.class {
                Class::Sizes => ("sizes", "expected"),
                Class::Throughput => ("throughput", "floor"),
            };
            out.push_str(&format!(
                "{name} {} measured {} {what} {} {}\n",
                c.key,
                c.measured,
                c.expected,
                if c.ok { "ok" } else { "FAIL" }
            ));
        }
        for (class, text) in &self.problems {
            let name = match class {
                Class::Sizes => "sizes",
                Class::Throughput => "throughput",
            };
            out.push_str(&format!("{name} FAIL {text}\n"));
        }
        out.push_str(&self.verdict().0);
        out.push('\n');
        out
    }
}

fn number(doc: &Value, key: &str) -> Option<serde_json::Number> {
    match lookup(doc, key) {
        Some(Value::Number(n)) => Some(n),
        _ => None,
    }
}

/// The profile a key is about, when its second segment names one: `sizes.cnsa.<mode>.<field>`
/// is of the `cnsa` profile. Keys of the `default` profile carry no profile segment.
fn profile_of(key: &str) -> Option<&str> {
    let mut parts = key.split('.');
    let section = parts.next()?;
    let second = parts.next()?;
    (["sizes", "reassign_sizes", "inprocess", "e2e"].contains(&section) && second == "cnsa")
        .then_some(second)
}

/// Compare `results` with `thresholds`. The floor is `floor_ratio_ppm` parts per million of
/// each baseline.
pub fn check(results: &Results, thresholds: &Thresholds, floor_ratio_ppm: u32) -> Outcome {
    let doc = serde_json::to_value(results).unwrap_or(Value::Null);
    let mut comparisons = Vec::new();
    let mut problems = Vec::new();

    // A profile the thresholds hold keys of must have been measured at all: a results file
    // that never ran it is named, not only counted as missing keys.
    let measured = numeric_keys(&doc);
    let mut profiles: Vec<(&str, Class)> = Vec::new();
    let committed = [
        (Class::Sizes, thresholds.sizes.keys().collect::<Vec<_>>()),
        (
            Class::Throughput,
            thresholds.baseline(results.quick).1.keys().collect(),
        ),
    ];
    for (class, keys) in &committed {
        for profile in keys.iter().filter_map(|k| profile_of(k)) {
            if !profiles.iter().any(|(p, c)| *p == profile && c == class) {
                profiles.push((profile, *class));
            }
        }
    }
    for (profile, class) in profiles {
        if !measured.iter().any(|k| profile_of(k) == Some(profile)) {
            problems.push((
                class,
                format!("the results hold no measurement of the {profile} profile"),
            ));
        }
    }

    // Sizes: every committed key is there and equal; no size-class key is uncommitted.
    if thresholds.sizes.is_empty() {
        problems.push((Class::Sizes, "the thresholds hold no [sizes]".to_string()));
    }
    for (key, want) in &thresholds.sizes {
        let got = number(&doc, key);
        comparisons.push(Comparison {
            class: Class::Sizes,
            key: key.clone(),
            measured: got
                .as_ref()
                .map_or("missing".to_string(), ToString::to_string),
            expected: want.to_string(),
            ok: got.as_ref() == Some(want)
                || got.as_ref().and_then(|g| g.as_f64()) == want.as_f64() && got.is_some(),
        });
    }
    for key in numeric_keys(&doc).into_iter().filter(|k| is_size_key(k)) {
        if !thresholds.sizes.contains_key(&key) {
            comparisons.push(Comparison {
                class: Class::Sizes,
                measured: number(&doc, &key).map_or("missing".to_string(), |n| n.to_string()),
                key,
                expected: "not in the thresholds".to_string(),
                ok: false,
            });
        }
    }

    // Throughput: the baselines of this run's mode.
    let (table_name, baseline) = thresholds.baseline(results.quick);
    if baseline.is_empty() {
        problems.push((
            Class::Throughput,
            format!("the thresholds hold no baseline [{table_name}] for this run"),
        ));
    }
    for (key, base) in baseline {
        let want = base.as_f64().unwrap_or(0.0);
        let floor = want * f64::from(floor_ratio_ppm) / PPM_SCALE;
        let got = number(&doc, key);
        let ok = got
            .as_ref()
            .and_then(serde_json::Number::as_f64)
            .is_some_and(|g| g >= floor);
        comparisons.push(Comparison {
            class: Class::Throughput,
            key: key.clone(),
            measured: got
                .as_ref()
                .map_or("missing".to_string(), ToString::to_string),
            expected: format!("{floor} (baseline {base})"),
            ok,
        });
    }
    if comparisons.is_empty() && problems.is_empty() {
        problems.push((Class::Throughput, "nothing was compared".to_string()));
    }
    Outcome {
        comparisons,
        problems,
    }
}
