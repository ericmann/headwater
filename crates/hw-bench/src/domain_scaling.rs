// SPDX-License-Identifier: Apache-2.0

//! Domain scaling (SPEC 6.7): the end-to-end driver of SPEC 6.8, unchanged, run against
//! several independent domains at once on one host, and their accepted transactions per
//! second added up. Every domain has its own sequencer and participants.

use crate::e2e::{Rig, Timing, run_mode_together};
use crate::model::{DomainRow, MODE_HEADWATER_P256};
use hw_types::config::Config;
use std::sync::Barrier;

/// The mode every domain runs.
pub const MODE: &str = MODE_HEADWATER_P256;

/// What the report says under the table.
pub const SHARED_CORES: &str = "Domains on one host share its cores, so the number is a floor on what separate hosts would give, not a prediction.";

/// The sequencer's URL and the three participants' URLs of domain `index` (from 1) in
/// `deploy/compose.bench.yaml`. The first domain is the ordinary topology.
pub fn service_urls(index: u64) -> (String, [String; 3]) {
    let part = if index <= 1 {
        String::new()
    } else {
        format!("-{index}")
    };
    (
        format!("http://sequencer{part}:7000"),
        ["a", "b", "c"].map(|p| format!("http://participant{part}-{p}:7100")),
    )
}

/// Drive every rig at once, each as one domain of its own. The measured windows start
/// together, once every domain's parties and lanes are ready.
pub fn run(rigs: &mut [Rig], config: &Config, timing: Timing) -> Result<DomainRow, String> {
    if rigs.is_empty() {
        return Err("no domain to drive".to_string());
    }
    let barrier = Barrier::new(rigs.len());
    let rows = std::thread::scope(|scope| {
        let runs: Vec<_> = rigs
            .iter_mut()
            .map(|rig| {
                let barrier = &barrier;
                scope.spawn(move || run_mode_together(rig, config, MODE, timing, barrier))
            })
            .collect();
        runs.into_iter()
            .map(|r| {
                r.join()
                    .map_err(|_| "a domain's driver panicked".to_string())?
            })
            .collect::<Result<Vec<_>, String>>()
    })?;
    let driver = rows
        .first()
        .and_then(|r| r.driver.clone())
        .ok_or("the driver reported no parameters")?;
    Ok(DomainRow {
        domains: rows.len() as u64,
        mode: MODE.to_string(),
        driver,
        duration_secs: timing.measure.as_secs(),
        accepted: rows.iter().map(|r| r.accepted).sum(),
        tps: rows.iter().map(|r| r.tps).sum(),
        per_domain_tps: rows.iter().map(|r| r.tps).collect(),
    })
}
