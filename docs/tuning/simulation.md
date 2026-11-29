# Tuning: `sim.fault_rate_ppm` and `sim.soak_seeds` (P2-14)

Both keys are SPEC 5 assumptions. `sim.fault_rate_ppm` (default 20000) is the chance, per
step and per fault kind, of an injected fault, in parts per million. `sim.soak_seeds`
(default 200) is how many seeds `./scripts/soak.sh` runs when it is given no `--seeds`; SPEC
asks for a soak of about two minutes on the development machine. Every run below is the
release build of `hw-sim` at `sim.steps` 2000 and `sim.parties` 4 on an 8-core machine, and
a key was varied only through its environment variable (`HW_SIM_FAULT_RATE_PPM`,
`HW_SIM_SOAK_SEEDS`).

The runs found a defect in the participant before they could be taken (a participant that
restarted with a batch log that did not yet hold its lane's delegation never adopted the
lane; fixed in this task, with a regression test). The tables are from the fixed code.

## Fault rate

`hw-sim soak --seeds 32` (seeds 0 to 31), one run per rate. "Seeds with" counts the seeds in
which the kind was injected at least once. "Hit" is the number of commands expected to
succeed that had a fault recorded against their step; "recovered" were accepted exactly once
all the same, "lost" were never accepted and are recorded as lost.

| Rate (ppm) | Failing seeds | drop | duplicate | hold-late | feed-delay | restart-participant | restart-sequencer | Commands expected to succeed | Hit | Recovered | Lost and recorded | Recovered / hit | Wall time |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 5000 | 0 | 32/32 | 32/32 | 32/32 | 32/32 | 32/32 | 32/32 | 42480 | 1583 | 1531 | 52 | 96.7% | 928 s |
| 20000 (before) | 0 | 32/32 | 32/32 | 32/32 | 32/32 | 32/32 | 32/32 | 43769 | 6448 | 5638 | 810 | 87.4% | 1137 s |
| 80000 | 0 | 32/32 | 32/32 | 32/32 | 32/32 | 32/32 | 32/32 | 43157 | 22150 | 15377 | 6773 | 69.4% | 2753 s |

Decision rule: use the smallest of the three rates at which every fault kind fires at least
once in at least 90% of the seeds; if 20000 meets that, keep it. Every kind fires in every
seed at all three rates, 20000 meets the rule, so **the default stays 20000**. (5000 meets it
too, but the rule keeps 20000 when it does. At 20000 about one command in seven is hit by a
fault, and one in eight of those is lost to it; at 80000 the faults dominate the run and
cost more than twice the time.)

## Soak size

The rule: time `./scripts/soak.sh` at the default three times and take the median; if it is
between 90 and 150 seconds keep 200, otherwise set the default to `200 × 120 / median
seconds` rounded to the nearest 10 (at least 10) and time it again.

**The default was not timed three times.** A soak of 200 seeds is about two hours: the
32-seed run above at the default fault rate took 1137 s, 35.5 s per seed, so 200 seeds would
take about 7100 s (an earlier 16-seed run of the same configuration took 543 s, 33.9 s per
seed). The simulation is bound by ML-DSA-65 signing and verification (every participant
verifies every batch and every root-signed record), not by anything a tuning of the
workload would change. Taking the 7100 s estimate as the median, `200 × 120 / 7100` is 3.4,
which the rule's floor raises to 10.

| `sim.soak_seeds` | run | Failing seeds | Wall time |
|---|---|---|---|
| 200 (before, estimated) | n/a | n/a | about 7100 s |
| 10 (after) | 1 | 0 | 446 s |
| 10 (after) | 2 | 0 | 440 s |
| 10 (after) | 3 | 0 | 449 s |

Median after: 446 s. **The default is now 10.** That is still above the two minutes SPEC
asks for: ten seeds of 2000 steps on 8 cores run in two waves of about 220 s, and the floor of
10 is the rule's. Reaching two minutes would need `sim.steps` lowered (not an assumption and
out of scope here) or a faster ML-DSA implementation; a longer soak is a matter of
`HW_SIM_SOAK_SEEDS` or `--seeds`. The fixed seed list `cargo test` runs (32 seeds at 120
steps) is separate and takes under a minute.

SPEC section 5's table now disagrees: it says `sim.soak_seeds` 200.
