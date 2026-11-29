// SPDX-License-Identifier: Apache-2.0

//! `hw-bench median`: reduce several results files of one commit to a median per key,
//! with the lowest, the highest and a flag for runs that disagree (SPEC 6.12).

use crate::model::{Machine, Results};
use crate::sweeps::SPREAD_PERCENT;
use hw_cli::benchkeys::{lookup, numeric_keys};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};
use std::collections::BTreeMap;

/// What the runs said about one key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stat {
    pub median: Number,
    pub min: Number,
    pub max: Number,
    /// The highest exceeds the lowest by more than `SPREAD_PERCENT` percent of the lowest
    /// (when the lowest is zero: the highest is not zero).
    pub spread_flag: bool,
}

/// `bench/median.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Median {
    /// How many runs it reduces.
    pub runs: u64,
    pub quick: bool,
    pub commit: String,
    /// The machine of the first run.
    pub machine: Machine,
    /// Key (as `hw_cli::benchkeys` names it) to what the runs said.
    pub values: BTreeMap<String, Stat>,
}

impl Median {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(text: &str) -> Result<Median, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}

/// A float that is a whole number small enough to be exact is written as an integer.
fn number_from(x: f64) -> Number {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    if x.fract() == 0.0 && x.abs() < EXACT {
        if x >= 0.0 {
            return Number::from(x as u64);
        }
        return Number::from(x as i64);
    }
    Number::from_f64(x).unwrap_or_else(|| Number::from(0u64))
}

/// Whether `max` exceeds `min` by more than `SPREAD_PERCENT` percent of `min`.
pub fn spread_flag(min: f64, max: f64) -> bool {
    if min == 0.0 {
        return max != 0.0;
    }
    (max - min) * 100.0 > min.abs() * f64::from(SPREAD_PERCENT)
}

/// The median of the numbers, which are one value per run. With an odd count it is one of
/// them as it was written; with an even count it is the mean of the middle two.
fn median_of(mut values: Vec<(f64, Number)>) -> (Number, Number, Number) {
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = values.len();
    let min = values[0].1.clone();
    let max = values[n - 1].1.clone();
    let mid = if n % 2 == 1 {
        values[n / 2].1.clone()
    } else {
        number_from((values[n / 2 - 1].0 + values[n / 2].0) / 2.0)
    };
    (mid, min, max)
}

/// Reduce the runs. Refuses no run, a mix of quick and full runs, runs of different
/// commits, and a key of the first run that another run does not have as a number.
pub fn reduce(runs: &[Results]) -> Result<Median, String> {
    let Some(first) = runs.first() else {
        return Err("no run to take a median of".to_string());
    };
    if runs.iter().any(|r| r.quick != first.quick) {
        return Err("the runs mix quick and full counts".to_string());
    }
    if let Some(other) = runs
        .iter()
        .find(|r| r.machine.commit != first.machine.commit)
    {
        return Err(format!(
            "the runs are from different commits ({} and {})",
            first.machine.commit, other.machine.commit
        ));
    }
    let docs: Vec<Value> = runs
        .iter()
        .map(|r| serde_json::to_value(r).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let mut values = BTreeMap::new();
    for key in numeric_keys(&docs[0]) {
        let mut column = Vec::with_capacity(docs.len());
        for (i, doc) in docs.iter().enumerate() {
            let number = match lookup(doc, &key) {
                Some(Value::Number(n)) => n,
                _ => return Err(format!("the key {key} is missing from run {}", i + 1)),
            };
            let x = number
                .as_f64()
                .ok_or_else(|| format!("the key {key} is not a finite number in run {}", i + 1))?;
            column.push((x, number));
        }
        let (median, min, max) = median_of(column);
        let flag = spread_flag(min.as_f64().unwrap_or(0.0), max.as_f64().unwrap_or(0.0));
        values.insert(
            key,
            Stat {
                median,
                min,
                max,
                spread_flag: flag,
            },
        );
    }
    Ok(Median {
        runs: runs.len() as u64,
        quick: first.quick,
        commit: first.machine.commit.clone(),
        machine: first.machine.clone(),
        values,
    })
}
