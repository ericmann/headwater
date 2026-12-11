// SPDX-License-Identifier: Apache-2.0

//! Benchmark sweep definitions: how many operations each measurement runs. These are
//! the only measurement counts written as literals in this crate; the tunables of
//! SPEC 5 (`bench.duration_secs`, `bench.parties`, ...) come from `Config`.

/// Operation counts for one run of the static measurements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    /// Sign and verify operations timed per scheme.
    pub ops: usize,
    /// Signing operations timed for SLH-DSA, which is slow.
    pub slh_sign_ops: usize,
    /// Single-use key derivations timed per lane algorithm.
    pub derivations: usize,
    /// `Iou` creates pre-signed per mode for the in-process throughput measurement.
    pub transactions: usize,
}

/// A full run: SPEC 6.7 asks for at least 10,000 operations per scheme and 1,000 for
/// SLH-DSA signing.
pub const FULL: Counts = Counts {
    ops: 10_000,
    slh_sign_ops: 1_000,
    derivations: 10_000,
    transactions: 20_000,
};

/// The plaintext sealed and opened in the sealing-set timings, in bytes: about the size of
/// one submission envelope.
pub const KEM_PLAINTEXT_BYTES: usize = 400;

/// A quick run, to check that the machinery works.
pub const QUICK: Counts = Counts {
    ops: 20,
    slh_sign_ops: 3,
    derivations: 50,
    transactions: 200,
};

pub fn counts(quick: bool) -> Counts {
    if quick { QUICK } else { FULL }
}

/// Measurement 9: the sizes of Merkle delegation variants, as powers of two.
pub const MERKLE_LOG2_N: [u64; 3] = [10, 16, 20];

/// How long one poll of the batch feed waits for a new batch, in milliseconds.
pub const FEED_WAIT_MS: u64 = 500;
/// Pause when a feed poll returns nothing, in milliseconds.
pub const FOLLOW_PAUSE_MS: u64 = 2;
/// Pause when a participant reports every lane busy, in milliseconds.
pub const BUSY_PAUSE_MS: u64 = 1;
/// How long the generator waits for a party's lanes to open, in seconds.
pub const READY_TIMEOUT_SECS: u64 = 120;
/// Pause between looks at a party's lanes while waiting for them, in milliseconds.
pub const READY_POLL_MS: u64 = 50;
/// How the end-to-end driver schedules the next submission, as every result row says.
pub const SCHEDULE: &str = "closed loop, back to back, a short pause when busy";
/// The `Iou` amount of every generated create.
pub const LOAD_AMOUNT: u64 = 1;

/// Runs of one commit disagree when the highest value exceeds the lowest by more than this
/// share of the lowest, in percent (`hw-bench median`).
pub const SPREAD_PERCENT: u32 = 10;

/// `hw-bench digest-sweep`: the numbers of active contracts to build a state with.
pub const DIGEST_SWEEP_COUNTS: [u64; 4] = [100, 1_000, 10_000, 50_000];
/// The same, for a quick run.
pub const DIGEST_SWEEP_COUNTS_QUICK: [u64; 3] = [10, 100, 1_000];
/// How many times `state_digest` is timed over each state.
pub const DIGEST_SWEEP_RUNS: usize = 21;
/// Creates applied through `build_batch` on top of each state.
pub const DIGEST_SWEEP_PROBE: u64 = 2_000;
/// The same, for a quick run.
pub const DIGEST_SWEEP_PROBE_QUICK: u64 = 100;

/// Reassignments the driver keeps under way at once.
pub const REASSIGN_IN_FLIGHT: usize = 8;
/// Pause between looks at the reassignment journal, in milliseconds.
pub const REASSIGN_POLL_MS: u64 = 5;
/// A quick run moves this fraction of `bench.reassign_count`.
pub const REASSIGN_QUICK_DIVISOR: u64 = 10;

pub fn reassign_count(configured: u64, quick: bool) -> u64 {
    if quick {
        (configured / REASSIGN_QUICK_DIVISOR).max(1)
    } else {
        configured
    }
}

/// Complete accumulating-authorization rounds timed per shape; the median is reported.
pub const ACCUMULATING_ROUNDS: usize = 21;

/// The rate the comparison table prices storage at, in transactions per second (SPEC 6.5).
pub const COMPARISON_TPS: u64 = 10_000;
/// Seconds in a day, for the storage column.
pub const COMPARISON_SECONDS_PER_DAY: u64 = 86_400;
