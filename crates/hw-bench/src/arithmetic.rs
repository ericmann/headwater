// SPDX-License-Identifier: Apache-2.0

//! Measurements 8 and 9: arithmetic over measured sizes, labelled as arithmetic
//! wherever they appear. Nothing here is measured.

use crate::model::{KIND_ARITHMETIC, MerkleRow, SizeRow, StorageRow};
use crate::sweeps::MERKLE_LOG2_N;

/// Seconds in a day.
const SECONDS_PER_DAY: u64 = 86_400;
/// Bytes of one hash in a Merkle path.
const HASH_BYTES: u64 = 32;

/// Measurement 8: bytes per day per mode at `target_tps`, from the envelope size of
/// measurement 1.
pub fn storage_rows(sizes: &[SizeRow], target_tps: u64) -> Vec<StorageRow> {
    sizes
        .iter()
        .map(|s| StorageRow {
            mode: s.mode.clone(),
            envelope_bytes: s.envelope_bytes,
            target_tps,
            bytes_per_day: s
                .envelope_bytes
                .saturating_mul(target_tps)
                .saturating_mul(SECONDS_PER_DAY),
            kind: KIND_ARITHMETIC.to_string(),
        })
        .collect()
}

/// Measurement 9: `32 * log2(N)` extra bytes for a Merkle delegation variant, for
/// `N = 2^k` with `k` from the sweep definitions.
pub fn merkle_rows() -> Vec<MerkleRow> {
    MERKLE_LOG2_N
        .iter()
        .map(|k| MerkleRow {
            log2_n: *k,
            n: 1u64 << k,
            extra_bytes: HASH_BYTES * k,
            kind: KIND_ARITHMETIC.to_string(),
        })
        .collect()
}
