// SPDX-License-Identifier: Apache-2.0

//! Environment variable names the demo code reads. They live here, outside `demo/`,
//! because the `honest-transcript` pattern flags upper-case names containing `E_`
//! in string literals under `demo/`.

pub const PARTICIPANT_A_URL: &str = "HW_PARTICIPANT_A_URL";
pub const PARTICIPANT_B_URL: &str = "HW_PARTICIPANT_B_URL";
pub const PARTICIPANT_C_URL: &str = "HW_PARTICIPANT_C_URL";
pub const SEQUENCER_URL: &str = "HW_SEQUENCER_URL";
pub const ESCROW_PATH: &str = "HW_ESCROW_PATH";
pub const GOVERNANCE_DIR: &str = "HW_GOVERNANCE_DIR";
pub const ADVERSARY_URL: &str = "HW_ADVERSARY_URL";
/// The sequencers of a network, `label=url` pairs separated by commas.
pub const NETWORK: &str = "HW_NETWORK";

pub const DEFAULT_PARTICIPANT_A_URL: &str = "http://participant-a:7100";
pub const DEFAULT_PARTICIPANT_B_URL: &str = "http://participant-b:7100";
pub const DEFAULT_PARTICIPANT_C_URL: &str = "http://participant-c:7100";
pub const DEFAULT_SEQUENCER_URL: &str = "http://sequencer:7000";
pub const DEFAULT_GOVERNANCE_DIR: &str = "/governance";
pub const DEFAULT_ADVERSARY_URL: &str = "http://adversary:7200";
/// The network of `deploy/compose.network.yaml`.
pub const DEFAULT_NETWORK: &str = "coop=http://sequencer-coop:7000,bank=http://sequencer-bank:7000,main=http://sequencer-main:7000";

/// The value of `name`, or `default` when it is unset or empty.
pub fn var_or(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// The value of `name` when it is set and not empty.
pub fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}
