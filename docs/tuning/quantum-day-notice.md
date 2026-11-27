# Tuning: `quantum_day.min_notice_ms` against the S8 and S9 drill (P3-11)

`quantum_day.min_notice_ms` (SPEC 5, ⚠️ ASSUMPTION, SPEC default 3000, "short so the drill
fits a demo") is how far ahead of its own record time a `QuantumDay` must name its
effective time. S8 schedules at notice plus one second and waits past it; S9 schedules two
records at notice plus 1 s and notice plus 6 s. Both run over the compose topology, one fresh
environment each, via `./scripts/demo.sh S8 S9`. Each cell is the scenario's own
`elapsed_secs` from `out/transcripts/S8.txt` and `S9.txt`; every run also passed (exit 0).
The notice was varied only through `HW_QUANTUM_DAY_MIN_NOTICE_MS` in the host shell.

| notice (ms) | run | S8 verdict | S8 wall s | S9 verdict | S9 wall s |
|---|---|---|---|---|---|
| 3000 (default, before) | 1 | PASS | 6.952 | PASS | 5.484 |
| 3000 (default, before) | 2 | PASS | 6.959 | PASS | 5.481 |
| 3000 (default, before) | 3 | PASS | 6.966 | PASS | 5.480 |
| 1000 | 1 | PASS | 5.074 | PASS | 3.536 |
| 1000 | 2 | PASS | 4.959 | PASS | 3.492 |
| 1000 | 3 | PASS | 5.002 | PASS | 3.481 |
| 6000 | 1 | PASS | 9.901 | PASS | 8.505 |
| 6000 | 2 | PASS | 9.990 | PASS | 8.521 |
| 6000 | 3 | PASS | 9.964 | PASS | 8.444 |

Means of S8: 3000 ms gives 6.959 s, 1000 ms gives 5.012 s (28.0% less), 6000 ms gives
9.952 s. No run failed at any value.

Decision rule: keep 3000 unless it fails a run, or unless 1000 passes all three runs and
saves more than 20% of S8's wall time. 3000 passed all three runs; 1000 passed all three and
saved 28.0% of S8's wall time, so the default becomes **1000**.

| | before | after |
|---|---|---|
| `quantum_day.min_notice_ms` | 3000 | 1000 |
| S8 mean wall seconds | 6.959 | 5.012 |
| S9 mean wall seconds | 5.482 | 3.503 |

SPEC 5's table still says 3000 and now disagrees with `crates/hw-types/src/config.rs`; the
SPEC is not edited by this task.

The notice margin in the scenarios (one second over the notice period) is unchanged and is
still larger than the batch interval, so a record is not sequenced before its notice has
run out.
