# End-to-end parity

Why the 0.2 end-to-end table showed `e2e.headwater-p256` at several times the throughput of `e2e.direct-ecdsa` while the in-process measurement had the two within a few percent of each other. The cause is in the harness: the four modes run one after another against one ledger that is never reset, and every batch costs time in proportion to the contracts already on it.

## What drives each mode

All four modes go through the same code: `run_e2e` calls `run_mode` for each entry of `E2E_MODES`, and `run_mode` calls `prepare` and `run_load` (`crates/hw-bench/src/e2e.rs`). The values below are the defaults of a quick or a full run.

| Mode | Client threads | Parties | Lanes per party | Lane | In flight per party, at most |
|---|---|---|---|---|---|
| `headwater-p256` | 3 workers and 1 feed follower | 3, one per participant | 4 (`lane.lanes_per_party`) | `Chain`, P-256 | 32 (4 lanes times `lane.pipeline_depth` 8) |
| `headwater-ed25519` | the same | the same | 4 | `Chain`, Ed25519 | 32 |
| `direct-ecdsa` | the same | the same | 4 | `Static`, P-256 | 32 |
| `direct-mldsa44` | the same | the same | 4 | `Static`, ML-DSA-44 | 32 |

The next submission is scheduled the same way in every mode. Each worker owns one participant and walks the parties hosted on it, calling `submit_command` back to back (`run_load`). There is no pacing: the loop is closed by the participant, which answers that it is busy when every lane of the party has `lane.pipeline_depth` submissions unpublished (`pick_lane`, `crates/hw-participant/src/lanes.rs`); the worker then sleeps one millisecond (`BUSY_PAUSE_MS`) and goes on.

The first place a mode leaves the shared path is `mode_lane`, which returns only a lane algorithm and a lane kind. `prepare` passes both to `create_lanes`. Inside the participant the first branch on them is in `sign_on`: a `Chain` lane derives a single-use key and commits to the next one, a `Static` lane signs with its delegated key.

## What the instrumented runs showed

`run_load` was instrumented with counters printed to standard error, in a change that was not committed. Throughput below is accepted transactions in the measured window divided by its length. The machine is an Apple silicon laptop running Docker Desktop, not the machine of the 0.2 table.

Quick run, three-second windows, modes in their usual order:

| Position | Mode | Active contracts at start | Busy answers | Accepted in window |
|---|---|---|---|---|
| 1 | `headwater-p256` | 0 | 1874 | 4286 |
| 2 | `headwater-ed25519` | 5780 | 4224 | 5760 |
| 3 | `direct-ecdsa` | 13460 | 2736 | 3580 |
| 4 | `direct-mldsa44` | 18259 | 0 | 4344 |

Two runs with twenty-second windows, the second with the modes reordered:

| Position | Usual order | tps | Reordered | tps |
|---|---|---|---|---|
| 1 | `headwater-p256` | 1195 | `direct-ecdsa` | 1227 |
| 2 | `headwater-ed25519` | 1646 | `direct-mldsa44` | 1052 |
| 3 | `direct-ecdsa` | 473 | `headwater-ed25519` | 1080 |
| 4 | `direct-mldsa44` | 349 | `headwater-p256` | 259 |

Throughput follows the position, not the mode. `direct-ecdsa` run first matches `headwater-p256` run first to within three percent, and `headwater-p256` run last is the slowest row of its run. The 0.2 table has the same shape: its four rows fall in the order the modes run.

## Cause

**Shared, growing state (harness).** Every accepted transaction of every mode creates an `Iou` and nothing archives one, so each mode starts with the contracts of all the modes before it: about 77,000 by the end of a twenty-second run. `state_digest` encodes and hashes every active contract (`crates/hw-ledger/src/digest.rs`), and it is computed once per batch by the sequencer and again by each participant that replays the batch. In a participant the replay holds the same lock that `submit_command` needs, so a long digest also stops the participant from accepting the next command. That is why the later modes stop receiving busy answers: the generator can no longer keep the lanes full. The cost of the digest against the number of contracts is measured in `docs/tuning/state-digest.md`.

**Signing cost (not harness).** `direct-mldsa44` received no busy answer even at position 2, so it is limited by how fast the participant can sign and submit, not by its lanes. That is a property of the scheme and the mode, and stays in the result.

**Closed-loop ceiling (not a difference between modes).** Where lanes do fill, a batch holds at most 96 entries (3 parties times 32 in flight), so throughput is bounded by that over the publication latency. The bound is the same for every mode.

## What follows

Each mode has to start from the same ledger state for the rows to be compared. Nothing about the protocol, the ledger or any mode's concurrency needs to change.

## The fix

`run_load` is now `drive`, the one closed-loop generator. A mode supplies a `LaneChoice` (the lane algorithm and kind, which fix how an authorization is built and how the ledger checks it) and nothing else. Each result row records the generator's parameters (`client_tasks`, `in_flight_per_party`, `lanes_per_party`, `parties`, `schedule`), the same for every mode, and both reports print them. `scripts/bench.sh` gives each end-to-end mode, and the lane sweep, a fresh topology with empty volumes. No mode's parameters were changed.

The lane sweep still runs its lane counts one after another on one ledger, so its later points start with more contracts than its first. Its rows are measurement 5 and are not part of this comparison.

## Quick baselines, old and new

Median of three quick runs (accepted transactions per second). The old values are the `[quick]` keys of `docs/bench/thresholds.toml` as 0.2 measured them, on an AMD Ryzen 5 3400G; the new ones are from the Apple silicon machine above, with a fresh ledger per mode. The two columns differ in machine as well as in harness, so compare rows within a column.

| Key | 0.2 | New |
|---|---|---|
| `e2e.headwater-p256.tps` | 432.7 | 1452.7 |
| `e2e.headwater-ed25519.tps` | 658.3 | 1920.0 |
| `e2e.direct-ecdsa.tps` | 358.7 | 1494.7 |
| `e2e.direct-mldsa44.tps` | 307.0 | 1790.3 |

`direct-ecdsa` and `headwater-p256` are now within three percent of each other, as the in-process measurement has them. `direct-mldsa44` is the faster of the two direct modes here, the order the in-process measurement has them in too (`inprocess.direct-mldsa44.apply_per_second` is the higher). The signing-cost explanation given above for its place in the shared-ledger runs was drawn from runs with a large state and is not tested by these.

## Full medians, old and new

Median of three full runs through `scripts/evidence.sh` (accepted transactions per second, and the submit-to-batch latency percentiles in milliseconds). The old values are the 0.2 runs on an AMD Ryzen 5 3400G with one ledger shared by the modes; the new ones are from an Apple M4 Max under Docker Desktop with a fresh ledger per mode. Inside the virtual machine the processor's name is not readable, so `docs/bench/RESULTS.md` gives it as unknown.

| Key | Old median | New median |
|---|---|---|
| `e2e.headwater-p256.tps` | 293.0 | 1069.8 |
| `e2e.headwater-ed25519.tps` | 174.8 | 1723.6 |
| `e2e.direct-ecdsa.tps` | 69.7 | 1073.5 |
| `e2e.direct-mldsa44.tps` | 61.5 | 1277.5 |
| `e2e.headwater-p256.p50_ms` | 36.3 | 49.1 |
| `e2e.headwater-ed25519.p50_ms` | 48.9 | 28.1 |
| `e2e.direct-ecdsa.p50_ms` | 97.3 | 51.1 |
| `e2e.direct-mldsa44.p50_ms` | 98.7 | 26.5 |
| `e2e.headwater-p256.p99_ms` | 98.9 | 98.7 |
| `e2e.headwater-ed25519.p99_ms` | 104.1 | 66.8 |
| `e2e.direct-ecdsa.p99_ms` | 154.4 | 98.6 |
| `e2e.direct-mldsa44.p99_ms` | 151.3 | 66.2 |

`headwater-p256` and `direct-ecdsa` are within one percent of each other. The 0.2 ratio of the p256 lane mode to the ML-DSA-44 baseline mode, 4.76, was the order the modes ran in; measured evenly it is 0.837 (`C-20`).
