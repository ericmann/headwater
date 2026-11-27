# Tuning: batch interval, batch size, pipeline depth and target TPS (P4-10)

SPEC 5 marks `batch.interval_ms` (default 50), `batch.max_entries` (2000) and
`lane.pipeline_depth` (8) as assumptions to be tuned once the benchmark harness exists, and
`bench.target_tps` (10000) as a constant used only in the storage arithmetic.

Method: `./scripts/bench.sh --quick` with `HW_BENCH_DURATION_SECS=10` (warm-up and the
two-point lane sweep 1, 2 come from the quick settings), over the compose topology with three
participants, on one machine (8 cores). One key was varied at a time through its `HW_*`
variable in the host shell, the others left at default. The first row is the "before" run with
nothing exported; each key's default value was also re-run inside its own group, which shows
the run-to-run noise. Every run exited 0. Columns are the `headwater-p256` end-to-end row of
measurement 4 (accepted transactions per second inside the 10 s window, submit-to-publication
latency percentiles), the re-anchors observed during the lane sweep (measurement 5/7), and the
other three modes' transactions per second.

| run | value | p256 tps | p50 ms | p99 ms | re-anchors | ed25519 tps | direct-ecdsa tps | direct-mldsa44 tps |
|---|---|---|---|---|---|---|---|---|
| before (defaults) | | 418.3 | 33.41 | 80.906 | 0 | 531.2 | 189.2 | 157.2 |
| `batch.interval_ms` | 10 | 190.1 | 28.91 | 47.56 | 0 | 157.2 | 112.7 | 105.9 |
| `batch.interval_ms` | 50 (default) | 414.9 | 36.319 | 94.565 | 0 | 519.8 | 200.3 | 149.4 |
| `batch.interval_ms` | 200 | 477.1 | 113.288 | 201.806 | 0 | 488.1 | 459.5 | 431.3 |
| `batch.max_entries` | 500 | 403.7 | 34.807 | 96.091 | 0 | 465.0 | 203.4 | 162.2 |
| `batch.max_entries` | 2000 (default) | 418.0 | 36.51 | 95.962 | 0 | 476.5 | 210.1 | 162.1 |
| `batch.max_entries` | 8000 | 415.7 | 35.789 | 92.366 | 0 | 478.6 | 211.7 | 160.7 |
| `lane.pipeline_depth` | 1 | 239.2 | 35.6 | 56.086 | 0 | 236.4 | 228.1 | 210.1 |
| `lane.pipeline_depth` | 8 (default) | 419.8 | 36.576 | 96.426 | 0 | 521.1 | 207.8 | 141.0 |
| `lane.pipeline_depth` | 32 | 423.9 | 37.86 | 97.15 | 0 | 513.9 | 209.5 | 148.4 |

The four runs at the default values give `headwater-p256` between 414.9 and 419.8
transactions per second (418.3 in the first), a spread of about 1%, with p99 between 80.9 and
96.4 ms.

## Decision

Rule per key: change the default only if a value gives more than 10% higher transactions per
second without a worse p99 latency and without more re-anchors; otherwise keep SPEC's default.

- `batch.interval_ms`: 200 gives 14% more transactions per second (477.1 against about 417)
  but a p99 of 201.8 ms against about 92 ms, so the p99 is worse; 10 is half the throughput.
  Keep **50**.
- `batch.max_entries`: 500 and 8000 are within noise of 2000 (403.7, 415.7 against 418.0), no
  value is more than 10% better. Keep **2000**. At about 420 transactions per second a batch
  holds about twenty entries, so the cap is never reached; the key matters only above a
  load this machine does not produce.
- `lane.pipeline_depth`: 1 loses 43% of the throughput; 32 gains 1% over 8 and adds
  under 1 ms of p99. Keep **8**.

No re-anchors were observed in any run (the lane limit `lane.max_uses` is far above what ten
seconds of load uses), so that clause did not decide anything.

## `bench.target_tps`

The constant feeds only the storage arithmetic of measurement 8, so no before and after run
applies. The measured `headwater-p256` end-to-end rate here is about 418 transactions per
second, about 24 times below the 10000 target. SPEC says the target is "used only for the
storage arithmetic in the report", and nothing measured contradicts that wording, so it stays
**10000**; the report labels those rows arithmetic.

## Result

| key | before | after |
|---|---|---|
| `batch.interval_ms` | 50 | 50 |
| `batch.max_entries` | 2000 | 2000 |
| `lane.pipeline_depth` | 8 | 8 |
| `bench.target_tps` | 10000 | 10000 |

No default changed, so `config.rs`, its test and SPEC's table agree, and `deploy/scenarios/S12.env`
(interval 1000, twenty times the default) is unchanged.
