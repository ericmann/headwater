# Tuning: scenario wall time against `demo.max_scenario_secs` (P2-18)

`demo.max_scenario_secs` (default 60, SPEC 5) is the wall-time budget each scenario must
finish in. Measured from the transcripts of one full `./scripts/demo.sh all` run over the
compose topology (one fresh environment per scenario), with the default root algorithm
`slh-dsa-sha2-128s`, each transcript's own `elapsed_secs`:

| scenario | wall seconds (before) |
|---|---|
| S1 register, delegate, transact | 0.795 |
| S2 a key is good once | 1.047 |
| S3 record time decides expiry | 4.168 |
| S4 revocation and supersession | 1.660 |
| S5 evidence without trusting classical signatures | 0.807 |
| S6 authority follows the contract | 1.760 |
| S7 lanes, pipelining and an abandoned submission | 4.485 |

Whole run including image start-up and tear-down for each scenario: about 67 s for seven.

Slowest scenario: S7 at 4.5 s, 7.5% of the 60 s budget. No scenario exceeds the budget, so
`HW_ALGS_ROOT=ml-dsa-65` is **not** added to `deploy/scenarios/default.env`, and the
default stays the SPEC's `slh-dsa-sha2-128s`. The budget default is also unchanged: the
slowest scenario is nowhere near within 20% of it.

| | before | after |
|---|---|---|
| root algorithm in scenarios | slh-dsa-sha2-128s | unchanged |
| `demo.max_scenario_secs` | 60 | unchanged |

Note: the per-scenario time is dominated by the batch interval and polling (settle waits
for a quiet batch interval), not by signatures; one SLH-DSA signature is about 160 ms.
