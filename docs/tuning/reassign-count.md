# Tuning: bench.reassign_count

The key says how many contracts the reassignment measurement moves from `coop` to `main`.
The aim is a full measurement of about a minute. Starting value: 200.

## How it was measured

The reassignment step of `scripts/bench.sh` on its own: the compose profile `network` of
`deploy/compose.bench.yaml`, fresh volumes for every run, `hw-bench reassign` without
`--quick`, three runs per value, the value set with `HW_BENCH_REASSIGN_COUNT`. Wall time is
the whole `hw-bench reassign` container run: linking the two domains, registering a party,
issuing the contracts and moving them.

Host: Apple M4 Max running Docker Desktop (8 cores visible to the containers), commit
`2ab232f`.

## Results

| value | run | wall time (s) | round trips per second | p50 (ms) | p99 (ms) |
|---|---|---|---|---|---|
| 200 (before) | 1 | 14.7 | 15.87 | 301.0 | 569.5 |
| 200 (before) | 2 | 14.7 | 15.88 | 290.5 | 572.1 |
| 200 (before) | 3 | 14.7 | 15.95 | 288.8 | 533.2 |
| 100 | 1 | 7.9 | 16.67 | 283.7 | 575.0 |
| 100 | 2 | 8.5 | 15.50 | 291.8 | 568.1 |
| 100 | 3 | 8.3 | 15.85 | 291.6 | 526.3 |
| 400 | 1 | 27.2 | 16.11 | 288.1 | 561.0 |
| 400 | 2 | 27.4 | 16.06 | 292.4 | 570.3 |
| 400 | 3 | 27.5 | 15.88 | 298.1 | 571.1 |

All nine runs moved every contract.

Median wall times: 8.3 s at 100, 14.7 s at 200, 27.4 s at 400.

## Decision

The rule: take the value whose median wall time is closest to 60 s, unless its p99 varies by
more than 20 % across its three runs, in which case take the next larger one. 400 is the
closest, and its p99 varies by 1.8 % (561.0 to 571.1 ms). The default is now 400.

Even 400 takes under half of the minute aimed for on this host. The rule chooses among the
three values only, so nothing larger was tried. The rate and the percentiles are the same at
all three values, to within the spread between runs.

`docs/SPEC.md` section 5 still says 200: the table and the code now disagree on this key.
