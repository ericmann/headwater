# Tuning: `bench.floor_ratio_ppm` (P3-08)

`bench.floor_ratio_ppm` (SPEC 5, ASSUMPTION, default 500000) is the share of its committed
baseline that a throughput key of `hw-bench check` must reach, in parts per million. Too high
and run-to-run noise on a shared host fails the gate; too low and a real regression passes. The
key was varied only through `HW_BENCH_FLOOR_RATIO_PPM`.

## Before: how far a run falls below its median

For every gated key (the keys of `[full]` and of `[quick]` in `docs/bench/thresholds.toml`),
the lowest of the three runs divided by their median. Full: the three full runs of
`docs/bench/RESULTS.md` (`out/evidence/bench/run-1..3.json`). Quick: three fresh
`./scripts/bench.sh --quick` runs, made for this task. Sorted by the ratio.

### Full runs

| key | run 1 | run 2 | run 3 | median | lowest / median |
|---|---|---|---|---|---|
| e2e.direct-mldsa44.tps | 47.83 | 62.73 | 61.53 | 61.53 | 0.7774 |
| lane_sweep.headwater-p256.4.tps_per_party | 20.98 | 20.20 | 15.84 | 20.20 | 0.7844 |
| e2e.direct-ecdsa.tps | 61.73 | 81.47 | 69.73 | 69.73 | 0.8853 |
| e2e.headwater-ed25519.tps | 180.07 | 158.00 | 174.80 | 174.80 | 0.9039 |
| lane_sweep.headwater-p256.2.tps_per_party | 22.10 | 20.44 | 18.68 | 20.44 | 0.9136 |
| lane_sweep.headwater-p256.16.tps_per_party | 17.16 | 15.50 | 16.49 | 16.49 | 0.9400 |
| lane_sweep.headwater-p256.1.tps_per_party | 22.44 | 19.22 | 20.29 | 20.29 | 0.9474 |
| derivation.p256.keys_per_second | 10281.20 | 9836.50 | 10577.27 | 10281.20 | 0.9567 |
| lane_sweep.headwater-p256.8.tps_per_party | 20.30 | 14.80 | 15.40 | 15.40 | 0.9610 |
| inprocess.direct-mldsa44.apply_per_second | 4926.65 | 5104.10 | 4776.58 | 4926.65 | 0.9695 |
| derivation.ed25519.keys_per_second | 41713.13 | 40506.94 | 45041.84 | 41713.13 | 0.9711 |
| inprocess.headwater-p256.apply_per_second | 2695.96 | 2635.24 | 2745.55 | 2695.96 | 0.9775 |
| inprocess.headwater-ed25519.apply_per_second | 10374.29 | 10161.96 | 10510.66 | 10374.29 | 0.9795 |
| inprocess.direct-ecdsa.apply_per_second | 2732.52 | 2674.51 | 2724.22 | 2724.22 | 0.9818 |
| e2e.headwater-p256.tps | 293.03 | 294.30 | 289.23 | 293.03 | 0.9870 |

Smallest ratio, full: **0.7774** (`e2e.direct-mldsa44.tps`).

### Quick runs

| key | run 1 | run 2 | run 3 | median | lowest / median |
|---|---|---|---|---|---|
| e2e.headwater-p256.tps | 215.00 | 423.67 | 416.67 | 416.67 | 0.5160 |
| derivation.p256.keys_per_second | 9847.39 | 8086.81 | 11342.50 | 9847.39 | 0.8212 |
| inprocess.direct-ecdsa.apply_per_second | 2880.21 | 2585.57 | 2997.46 | 2880.21 | 0.8977 |
| lane_sweep.headwater-p256.2.tps_per_party | 75.56 | 86.78 | 83.33 | 83.33 | 0.9067 |
| inprocess.headwater-p256.apply_per_second | 2083.15 | 2292.72 | 2485.86 | 2292.72 | 0.9086 |
| lane_sweep.headwater-p256.1.tps_per_party | 94.44 | 93.78 | 86.44 | 93.78 | 0.9218 |
| derivation.ed25519.keys_per_second | 41297.30 | 38953.10 | 47997.68 | 41297.30 | 0.9432 |
| inprocess.direct-mldsa44.apply_per_second | 4602.57 | 4499.06 | 4284.50 | 4499.06 | 0.9523 |
| e2e.direct-mldsa44.tps | 298.00 | 301.67 | 284.33 | 298.00 | 0.9541 |
| e2e.headwater-ed25519.tps | 707.00 | 682.00 | 658.67 | 682.00 | 0.9658 |
| e2e.direct-ecdsa.tps | 364.00 | 344.33 | 335.33 | 344.33 | 0.9739 |
| inprocess.headwater-ed25519.apply_per_second | 11697.91 | 10480.03 | 10706.60 | 10706.60 | 0.9788 |

Smallest ratio, quick: **0.516** (`e2e.headwater-p256.tps`): the first of the three runs, which
began straight after the stack came up, measured 215.0 where the other two measured 423.67 and
416.67. The same thing happened once in a verify run of P3-07 (71.3 against a baseline of 432.67).
The quick e2e measurement is three seconds long and is sensitive to what else the host is doing.

## Decision

Rule: if the smallest ratio is at least 0.75 in both sets, keep 500000; otherwise set the default
to the largest multiple of 50000 that is at most (r minus 0.25) times 1,000,000, and not below
200000. The quick set is under 0.75, so r is 0.516: (0.516 minus 0.25) times 1,000,000 is 266000,
and the largest multiple of 50000 at most that is **250000**. The default is now 250000 (a run
must reach a quarter of its baseline). SPEC section 5's table now disagrees: it says 500000.

## After

`hw-bench check` on a quick result with the chosen floor must pass, and a quick result made with
`HW_BATCH_INTERVAL_MS=10` is the regression to catch (0.1's tuning showed that setting roughly
halves throughput).

| result | floor 250000 (chosen) | floor 500000 (before) |
|---|---|---|
| quick run 3 of the fresh runs (a normal run) | PASS | PASS |
| quick run 1 of the fresh runs (the cold outlier, e2e.headwater-p256.tps 215.0) | PASS | FAIL throughput (215.0 against a floor of 216.33) |
| quick run with `HW_BATCH_INTERVAL_MS=10` (e2e.headwater-p256.tps 186.0, headwater-ed25519 206.67, direct-ecdsa 158.67, direct-mldsa44 125.0) | PASS (**not caught**) | FAIL throughput (four e2e keys and `lane_sweep.headwater-p256.1.tps_per_party`) |

With `HW_BATCH_INTERVAL_MS=10` the end-to-end rates fell to between 31 and 44 percent of their
baselines (headwater-p256 186.0 of 432.67, 43 percent). At the chosen floor of 25 percent the check
does **not** catch that slowdown; at the old floor of 50 percent it did. The rule traded that
sensitivity for stability, because a floor of 50 percent fails a normal run whenever the host
is busy. A regression of less than three quarters is not caught by the quick gate; the full run
(`[full]`, whose smallest ratio is 0.7774) is the place to look for one, and the sizes, which are
exact, are unaffected by this key.
