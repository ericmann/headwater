// SPDX-License-Identifier: Apache-2.0

//! Domain-separation tags: every row of the PROTO section 1 table.

pub const DOMAIN: &str = "hw/domain/v1";
pub const PARTY_ID: &str = "hw/party-id/v1";
pub const COMMIT: &str = "hw/commit/v1";
pub const LANE_KEY: &str = "hw/lane-key/v1";
pub const PARTY_REG: &str = "hw/party-reg/v1";
pub const DELEGATION: &str = "hw/delegation/v1";
pub const REVOCATION: &str = "hw/revocation/v1";
pub const COMMAND: &str = "hw/command/v1";
pub const TX: &str = "hw/tx/v1";
pub const CONTRACT_ID: &str = "hw/contract-id/v1";
pub const LEAF: &str = "hw/leaf/v1";
pub const NODE: &str = "hw/node/v1";
pub const BATCH: &str = "hw/batch/v1";
pub const QUANTUM_DAY: &str = "hw/quantum-day/v1";
pub const SEAL: &str = "hw/seal/v1";
pub const STATE: &str = "hw/state/v1";
pub const DOMAIN_LINK: &str = "hw/domain-link/v1";
pub const CONTRACT: &str = "hw/contract/v1";
pub const REASSIGN_ID: &str = "hw/reassign-id/v1";
pub const DOMAIN_V2: &str = "hw/domain/v2";
pub const SEAL_V2: &str = "hw/seal/v2";

pub const ALL: [&str; 21] = [
    DOMAIN,
    PARTY_ID,
    COMMIT,
    LANE_KEY,
    PARTY_REG,
    DELEGATION,
    REVOCATION,
    COMMAND,
    TX,
    CONTRACT_ID,
    LEAF,
    NODE,
    BATCH,
    QUANTUM_DAY,
    SEAL,
    STATE,
    DOMAIN_LINK,
    CONTRACT,
    REASSIGN_ID,
    DOMAIN_V2,
    SEAL_V2,
];
