# Tuning: lane count, lane lifetime, sequencing window (P2-11)

Run: `cargo run --release -p hw-participant --example tune_lanes` (in process, in-memory
sequencer, system clock, `ml-dsa-65` and `slh-dsa-sha2-128s` roots, 4 lanes unless the sweep
varies them). Sweep values live only in `crates/hw-participant/examples/tune_lanes.rs`.
Wall times are for one run on the development machine (release build); read ratios, not
absolute numbers.

Decision rule (task): a default changes only if a variant is better by more than 10% on
the measured quantity with no worse outcome elsewhere.

**Result: no default changed.** SPEC 5 still agrees with `Config::default()`.

## A defect the measurement found (fixed in this task)

First run ("before"), `max_uses = 100`, 5,000 creates: **4,808 accepted**. The participant
kept up to `lane.pipeline_depth` submissions in flight on a lane that had `max_uses` links
left, so the surplus in-flight commands were sequenced after the lane reached `max_uses` and
rejected with `E_MAX_USES` (rule 10), 4 lanes x 48 re-anchors = 192 commands lost.
`pick_lane` now counts in-flight submissions against the lane's remaining uses
(`crates/hw-participant/src/lanes.rs`, test `lane_is_not_loaded_past_max_uses`). After the
fix ("after"): 5,000 of 5,000 accepted at every `max_uses`.

## lane.lanes_per_party (default 4), 2,000 creates, pipelined

| lanes | accepted/s before fix | accepted/s after fix | root signatures |
|---|---|---|---|
| 1 | 471 | 487 | 2 |
| 2 | 537 | 543 | 3 |
| **4 (default)** | 576 | 582 | 5 |
| 8 | 589 | 607 | 9 |

8 lanes is +4.3% over 4 (after fix), below the 10% bar, and costs four more root signatures
at setup. 1 and 2 lanes are worse. Keep 4.

## lane.max_uses (default 10000), 5,000 creates, 4 lanes

| root | max_uses | re-anchors | root signing spent | share of wall | accepted (before / after fix) |
|---|---|---|---|---|---|
| ml-dsa-65 | 100 | 48 | 0.075 s | 0.8% | 4808 / 5000 |
| ml-dsa-65 | 1000 | 4 | 0.006 s | 0.1% | 5000 / 5000 |
| ml-dsa-65 | **10000 (default)** | 0 | 0 s | 0.0% | 5000 / 5000 |
| slh-dsa-sha2-128s | 100 | 48 | 8.311 s (0.173 s per signature) | 42.9% | 4808 / 5000 |
| slh-dsa-sha2-128s | 1000 | 4 | 0.693 s | 6.9% | 5000 / 5000 |
| slh-dsa-sha2-128s | **10000 (default)** | 0 | 0 s | 0.0% | 5000 / 5000 |

The default is already the best variant on the measured quantity. Keep 10000.

## lane.ttl_secs (default 3600), 4 lanes per party

Cost of one re-anchor: one root signature plus one delegation.

| root | signature | delegation size | root signing per re-anchor |
|---|---|---|---|
| ml-dsa-65 | 3,309 B | 3,457 B | 1.7 ms |
| slh-dsa-sha2-128s | 7,856 B | 8,004 B | 170 ms |

| ttl_secs | re-anchors / hour / party | slh-dsa root signing / hour | ml-dsa-65 root signing / hour | delegation bytes / hour (slh / ml) |
|---|---|---|---|---|
| 60 | 240 | 40.8 s | 0.42 s | 1,920,960 / 829,680 |
| 600 | 24 | 4.08 s | 0.04 s | 192,096 / 82,968 |
| **3600 (default)** | 4 | 0.68 s | 0.007 s | 32,016 / 13,828 |
| 86400 | 0.2 | 0.028 s | 0.0002 s | 1,334 / 576 |

86400 s is cheaper by the measured quantity, but the measured cost at 3600 s is already
under 0.02% of an hour for the slowest root, and `ttl_secs` is the bound on how long a lane
(and so a leaked key chain head) stays usable; lengthening it 24x is a worse outcome on the
exposure axis this sweep does not measure. Shorter values are clearly worse. Keep 3600.
(Reviewer: this is a judgement about the "no worse outcome elsewhere" clause.)

## submit.max_sequencing_ms (default 2000), 2,000 creates, 4 lanes, batch timer 50 ms

One run without a fault and one with a single 1,000 ms pause in ordering (the pause
constant is in the example).

| max_sequencing_ms | no pause: accepted / holder-rule re-anchors | 1,000 ms pause: accepted / `E_MAX_SEQUENCING_TIME` / re-anchors |
|---|---|---|
| 500 | 2000 / 0 | 1968 / 32 / 0 |
| **2000 (default)** | 2000 / 0 | 2000 / 0 / 0 |
| 8000 | 2000 / 0 | 2000 / 0 / 0 |

500 ms loses 32 commands to a one-second ordering pause; 2000 ms and 8000 ms lose none, and
the sweep cannot tell them apart (a longer window only delays how long an abandoned
submission waits before the holder rule fires, which this run never exercises). Keep 2000.

Observation for the reviewer: a submission sequenced after its `max_sequencing_time` is
rejected `E_MAX_SEQUENCING_TIME` with its link consumed; the participant does not re-sign it
(the holder rule of PROTO 6.2 covers unsequenced submissions and `E_COMMITMENT_MISMATCH`).
