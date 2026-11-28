// SPDX-License-Identifier: Apache-2.0

//! Shared by the tests that run the fixed seed list. These are test-file constants, not
//! `Config` keys (SPEC 5).

/// The seeds `cargo test` runs: Fibonacci numbers, so that they are spread out and none is
/// a small round number a human would pick.
pub const SEEDS: [u64; 32] = [
    1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233, 377, 610, 987, 1_597, 2_584, 4_181, 6_765, 10_946,
    17_711, 28_657, 46_368, 75_025, 121_393, 196_418, 317_811, 514_229, 832_040, 1_346_269,
    2_178_309, 3_524_578,
];

/// Steps per seed in the test profile.
pub const TEST_STEPS: u64 = 120;
