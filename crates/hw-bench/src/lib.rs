// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Benchmarks (SPEC 6.7): the results model, the machine description, and the
//! measurements. Every scheme is reached through `hw_crypto`.

pub mod accumulating;
pub mod arithmetic;
pub mod check;
pub mod digest_sweep;
pub mod domain_scaling;
pub mod e2e;
pub mod evidence;
pub mod inprocess;
pub mod machine;
pub mod median;
pub mod model;
pub mod primitives;
pub mod reassign;
pub mod reassign_sizes;
pub mod report;
pub mod sizes;
pub mod slots;
pub mod sweeps;
pub mod thresholds;

use hw_types::config::Config;
use model::Results;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file name inside the output directory.
pub const RESULTS_FILE: &str = "results.json";

/// `Config::default()` with every `HW_*` environment override applied.
pub fn config_from_env() -> Result<Config, String> {
    let mut config = Config::default();
    config
        .apply_overrides(std::env::vars())
        .map_err(|e| e.to_string())?;
    Ok(config)
}

/// Every configuration key and its value, as text.
pub fn snapshot(config: &Config) -> BTreeMap<String, String> {
    Config::KEYS
        .iter()
        .filter_map(|k| config.get(k).map(|v| ((*k).to_string(), v)))
        .collect()
}

pub fn results_path(dir: &Path) -> PathBuf {
    dir.join(RESULTS_FILE)
}

/// The results already in `dir`, or an empty file's worth when there are none.
pub fn load_results(dir: &Path) -> Result<Results, String> {
    let path = results_path(dir);
    if !path.exists() {
        return Ok(Results::default());
    }
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    Results::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn write_results(dir: &Path, results: &Results) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let path = results_path(dir);
    std::fs::write(&path, results.to_json()?).map_err(|e| format!("write {}: {e}", path.display()))
}

/// Measurements 1, 2, 6, the static part of 7, the reassignment sizes and the
/// accumulating-authorization rounds, merged into `existing`. The machine
/// description and configuration snapshot are refreshed.
pub fn run_static(existing: Results, config: &Config, quick: bool) -> Result<Results, String> {
    let counts = sweeps::counts(quick);
    let mut results = existing;
    results.machine = machine::describe();
    results.config = snapshot(config);
    results.quick = quick;
    results.sizes = Some(sizes::measure_sizes()?);
    results.reassign_sizes = Some(reassign_sizes::measure()?);
    results.static_lane_sizes = Some(sizes::measure_static_lane_sizes()?);
    let (cnsa_sizes, cnsa_totals) = sizes::measure_cnsa_sizes()?;
    results.cnsa_sizes = Some(cnsa_sizes);
    results.cnsa_totals = Some(cnsa_totals);
    results.cnsa_reassign_sizes = Some(reassign_sizes::measure_cnsa()?);
    results.accumulating = Some(accumulating::measure(config)?);
    results.schemes = Some(sizes::measure_schemes()?);
    results.primitives = Some(primitives::measure_primitives(counts)?);
    results.kem = Some(primitives::measure_kem(counts)?);
    results.derivation = Some(primitives::measure_derivation(counts)?);
    results.delegations = Some(sizes::measure_delegations(counts)?);
    Ok(results)
}

/// Measurement 3 and the arithmetic rows of measurements 8 and 9, merged into
/// `existing`. Measurement 8 uses the sizes already in `existing`, or measures them.
pub fn run_inprocess(existing: Results, config: &Config, quick: bool) -> Result<Results, String> {
    let counts = sweeps::counts(quick);
    let mut results = existing;
    results.machine = machine::describe();
    results.config = snapshot(config);
    results.quick = quick;
    results.inprocess = Some(inprocess::measure_inprocess(config, counts.transactions)?);
    results.cnsa_inprocess = Some(inprocess::measure_inprocess_cnsa(
        config,
        counts.transactions,
    )?);
    let sizes = match &results.sizes {
        Some(s) => s.clone(),
        None => sizes::measure_sizes()?,
    };
    results.storage = Some(arithmetic::storage_rows(&sizes, config.bench.target_tps));
    results.sizes = Some(sizes);
    results.merkle = Some(arithmetic::merkle_rows());
    Ok(results)
}

/// Which end-to-end measurements one invocation makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum E2eSelection {
    /// Every mode and the lane sweep, on the one topology.
    All,
    /// One mode, so that it can have a topology of its own.
    Mode(String),
    /// The lane sweep only.
    LaneSweep,
}

/// Measurements 4 and 5 against a running topology, merged into `existing`.
pub fn run_e2e_measurements(
    existing: Results,
    config: &Config,
    quick: bool,
    selection: &E2eSelection,
    rig: &mut e2e::Rig,
) -> Result<Results, String> {
    let timing = e2e::Timing::from_config(config);
    let mut results = existing;
    results.machine = machine::describe();
    results.config = snapshot(config);
    results.quick = quick;
    match selection {
        E2eSelection::All => {
            results.e2e = Some(e2e::run_e2e(rig, config, timing)?);
            results.lane_sweep = Some(e2e::run_lane_sweep(rig, config, timing)?);
        }
        E2eSelection::Mode(mode) => {
            let row = e2e::run_mode(rig, config, mode, timing)?;
            // A mode of the `cnsa` profile is a row of its own section: the profile is one
            // more level of its keys.
            let (slot, order): (&mut Option<Vec<model::E2eRow>>, &[&str]) =
                if e2e::is_cnsa_mode(mode) {
                    (&mut results.cnsa_e2e, &e2e::CNSA_E2E_MODES)
                } else {
                    (&mut results.e2e, &e2e::E2E_MODES)
                };
            let mut rows = slot.take().unwrap_or_default();
            rows.retain(|r| r.mode != row.mode);
            rows.push(row);
            rows.sort_by_key(|r| order.iter().position(|m| *m == r.mode));
            *slot = Some(rows);
        }
        E2eSelection::LaneSweep => {
            results.lane_sweep = Some(e2e::run_lane_sweep(rig, config, timing)?);
        }
    }
    Ok(results)
}

/// Reassignment round trips against a running network, merged into `existing`. A quick
/// run moves a share of `bench.reassign_count`.
pub fn run_reassign(
    existing: Results,
    config: &Config,
    quick: bool,
    rig: &mut dyn reassign::ReassignRig,
) -> Result<Results, String> {
    let count = sweeps::reassign_count(config.bench.reassign_count, quick);
    let mut results = existing;
    results.machine = machine::describe();
    results.config = snapshot(config);
    results.quick = quick;
    results.reassign = Some(vec![reassign::measure(rig, config, count)?]);
    Ok(results)
}

/// Domain scaling for as many domains as `rigs` has, merged into `existing`: the row of
/// that count is replaced and the others are kept.
pub fn run_domain_scaling(
    existing: Results,
    config: &Config,
    quick: bool,
    rigs: &mut [e2e::Rig],
) -> Result<Results, String> {
    let row = domain_scaling::run(rigs, config, e2e::Timing::from_config(config))?;
    let mut results = existing;
    results.machine = machine::describe();
    results.config = snapshot(config);
    results.quick = quick;
    let mut rows = results.domains.take().unwrap_or_default();
    rows.retain(|r| r.domains != row.domains);
    rows.push(row);
    rows.sort_by_key(|r| r.domains);
    results.domains = Some(rows);
    Ok(results)
}
