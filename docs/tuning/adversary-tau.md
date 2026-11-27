# Tuning: `adversary.tau_ms` against S11 and S12 (P4-05)

`adversary.tau_ms` (SPEC 5, ⚠️ ASSUMPTION, default 200) is how long the simulated quantum
adversary waits between first observing a public key and being handed its private key from
the escrow. Both scenarios run over the compose topology with the adversary profile, one fresh
environment each, via `./scripts/demo.sh S11 S12`. The value was varied only through
`HW_ADVERSARY_TAU_MS` in the host shell. Cells are each scenario's own `elapsed_secs`.

S12 does not read the default: it passes its own `tau_ms` with every front-run request
(one tenth of `batch.interval_ms`, then twice it; the interval is 1000 ms in `S12.env`), so
the default matters to S11 only, where every forgery waits tau before it is sent.

| tau default (ms) | run | S11 verdict | S11 wall s | S12 verdict | S12 wall s | S12 race 1 (tau 100, interval 1000) | S12 race 2 (tau 2000, interval 1000) |
|---|---|---|---|---|---|---|---|
| 200 (before) | 1 | PASS | 2.961 | PASS | 15.695 | forged submission won | honest submission won |
| 200 (before) | 2 | PASS | 2.947 | PASS | 15.791 | forged submission won | honest submission won |
| 200 (before) | 3 | PASS | 2.966 | PASS | 15.604 | forged submission won | honest submission won |
| 20 | 1 | PASS | 2.053 | PASS | 15.608 | forged submission won | honest submission won |
| 20 | 2 | PASS | 2.045 | PASS | 15.632 | forged submission won | honest submission won |
| 20 | 3 | PASS | 2.092 | PASS | 15.805 | forged submission won | honest submission won |
| 1000 | 1 | PASS | 6.922 | PASS | 16.588 | forged submission won | honest submission won |
| 1000 | 2 | PASS | 6.941 | PASS | 16.621 | forged submission won | honest submission won |
| 1000 | 3 | PASS | 6.995 | PASS | 15.772 | forged submission won | honest submission won |

"Won" is read from the transcript: in race 1 the forged submission is `Accepted` and the
honest one `E_COMMITMENT_MISMATCH`; in race 2 the reverse. Every run held all seven S12
expectations and all of S11's. The printed pairs were the same in all nine runs: tau 100 ms
against a 1000 ms interval, and tau 2000 ms against a 1000 ms interval.

A first attempt at the 20 and 1000 loops had a shell bug (a helper overwrote the loop
variable), so its second and third runs of each value ran with a garbage value and exited 1;
those six were discarded and all six repeated, and the table holds the repeats. The first
run of each value in that attempt, with the right value, also passed (S11 1.985 s at 20,
6.960 s at 1000).

## S12 and tau

Whether the dishonest operator wins is decided by tau against `batch.interval_ms`, not by
the configured default: with tau at one tenth of the interval the forgery is inserted before
the sequencer's next tick and goes first; with tau at twice the interval the tick comes first
and the honest submission is sequenced before the forgery arrives. This held in all nine runs
and in the in-process run (where the batch timer is simulated).

## Decision

Keep 200 unless a run fails at it. No run failed at 200 (or at 20 or 1000), so the default
stays **200**.

| | before | after |
|---|---|---|
| `adversary.tau_ms` | 200 | 200 |
| S11 mean wall seconds | 2.958 | unchanged |

S11's wall time grows with tau (about 2.06 s at 20 ms, 2.96 s at 200 ms, 6.95 s at 1000 ms:
S11 waits tau before each of its five forgeries), which is the only cost; no value changed a
verdict.
