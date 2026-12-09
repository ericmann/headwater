# Tuning: reassign.wait_ms

The key bounds how long `POST /v1/reassign` waits for the unassign to appear in a batch of
the source domain before it answers that the move is still `Started`. The move itself is
never abandoned. Starting value: 5000.

## How it was measured

The network topology of `deploy/compose.network.yaml` on fresh volumes for every row, `coop`
and `main` linked, one party registered on both with the default lanes. Fifty `Iou`s on
`coop` were moved one after another with `POST /v1/reassign`, and each request was timed to
its answer. The batch interval was set with `HW_BATCH_INTERVAL_MS` and the key with
`HW_REASSIGN_WAIT_MS`.

The answer comes once the participant has applied the batch holding the unassign, so the
time to the answer is an upper bound on the latency from unassign to batch, and is what is
compared with the key.

Host: Apple M4 Max running Docker Desktop, commit `c221863`.

## Results

| batch interval (ms) | reassign.wait_ms | p50 (ms) | p99 (ms) | answered `Started` | answered `Unassigned` | answered `Assigned` |
|---|---|---|---|---|---|---|
| 50 (default) | 5000 (before) | 55.0 | 111.3 | 0 | 45 | 5 |
| 1000 | 5000 | 1012.6 | 1020.4 | 0 | 0 | 50 |
| 50 (default) | 2000 | 55.0 | 110.6 | 0 | 47 | 3 |
| 50 (default) | 10000 | 55.7 | 110.2 | 0 | 40 | 10 |
| 1000 | 2000 | 1013.6 | 1021.4 | 0 | 50 | 0 |
| 1000 | 10000 | 1014.7 | 1020.5 | 0 | 50 | 0 |

All six rows moved fifty contracts and no request answered `Started`. Whether an answer
already says `Assigned` depends on when the target's batch falls after the source's, which
differs from one start of the stack to the next.

## Decision

The rule: keep the default if it is at least three times the p99 at both batch intervals;
otherwise take the next multiple of 1000 ms above three times the larger p99. Three times
the larger p99 is 3064 ms, and 5000 is above it. The default stays 5000.
