// SPDX-License-Identifier: Apache-2.0

use hw_ledger::Canonical;
use hw_sim::{Params, run};
use hw_types::config::Config;
use std::sync::Arc;

// The run that exposed the P2-14 participant defect (commit a0677c0): seed 1, 60 steps,
// 3 parties, a 20 percent fault rate.
const SEED: u64 = 1;
const STEPS: u64 = 60;
const PARTIES: usize = 3;
const FAULT_RATE_PPM: u32 = 200_000;

#[test]
fn seed_1_steps_60_parties_3_restarted_participant_adopts_a_late_lane() {
    let dir = tempfile::tempdir().unwrap();
    let params = Params {
        steps: STEPS,
        parties: PARTIES,
        fault_rate_ppm: FAULT_RATE_PPM,
        domains: 1,
        genesis_version: 1,
    };
    let result = run(
        SEED,
        &params,
        &Config::default(),
        Arc::new(Canonical),
        dir.path(),
    );
    assert!(
        result.violations.is_empty(),
        "violations: {:?}",
        result.violations
    );
}
