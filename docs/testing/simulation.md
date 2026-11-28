# Simulation (`hw-sim`)

`hw-sim` runs the ledger, the sequencer and the participants against a seeded workload
with injected faults, and checks eight invariants against an independent model. A run is
a pure function of one `u64` seed and its parameters: it reads no clock and no
operating-system randomness.

```text
hw-sim run --seed <u64> [--steps n] [--parties n] [--fault-rate-ppm n]
hw-sim soak [--seeds <n>] [--from <u64>]
```

Values not given come from `Config` (`sim.steps`, `sim.parties`, `sim.fault_rate_ppm`,
`sim.soak_seeds`; the `HW_SIM_*` variables apply). A run that ends in a violation prints
the invariant, the step, `seed=<n>` and the exact command that replays it, and exits 1.
`soak` prints one line per failing seed and a last line `soak: <n> seeds, <k> failed`.

## What a run does

1. **World** (`src/world.rs`). One in-memory sequencer with a test clock and a batch log
   under `<dir>/sequencer`, and one participant per party under `<dir>/p<i>`, each behind a
   `SimLink` that can drop, duplicate, hold or withhold traffic. Roots are `ml-dsa-65`
   because SLH-DSA is too slow to simulate. Every key and every entropy byte comes from
   `SimRng` (`H("hw-sim/rng/v1", seed || stream || counter)`), one stream per concern.
2. **Workload** (`src/workload.rs`). A generator picks the next step from the kinds that are
   possible in the model's present state, weighted. A quantum day is decided once, when the
   generator is made.
3. **Oracle** (`src/oracle.rs`). States what each step must produce, from PROTO alone: an
   accepted outcome, a specific `Reject`, or a refusal at intake.
4. **Runner** (`src/runner.rs`). For each step: roll faults, carry the step out through the
   participant's own API (the invalid kinds are built by hand), let a seeded amount of time
   pass, order the queue, let every participant catch up, and feed the new entries to the
   model. After the last step it drains: it orders what is queued, moves time past
   `submit.max_sequencing_ms`, and sequences throwaway registrations until nothing is
   pending for several rounds.

## Step kinds

Register a party; create lanes (`Chain` or `Static`, some with a short window that the
workload later uses as an expired window); `Iou` issue, transfer and redeem; treasury
create (one submission authorized by the treasury party and every member); propose;
approve; execute (above and below threshold, before and after expiry); revoke a lane;
schedule a quantum day (at most once per run, in a seeded fraction of runs, after which
the workload migrates every party to `Static` lanes). Deliberately invalid: wrong party,
spent key, expired window, revoked lane, classical lane after the cutover, malformed bytes.

## Faults

Each kind rolls independently at every step with probability `sim.fault_rate_ppm`, from its
own stream (`src/faults.rs`).

| Fault | What happens |
|---|---|
| drop | the participant's next command is discarded before the sequencer sees it |
| duplicate | it is delivered twice |
| hold-late | it is kept and delivered after 1 to 20 later steps |
| feed-delay | one participant's feed is withheld for 1 to `lane.pipeline_depth` batches |
| restart-participant | the participant is rebuilt from its data directory (`batches.log`, keystore) |
| restart-sequencer | the sequencer is rebuilt from its batch log; its queue is lost |

Faults on submissions apply only to commands (the link cannot tell a registration from a
command because submissions are sealed, so the runner opens a gate around command steps).
A sequencer restart waits until the queue holds only commands. Every injected fault is
written to the run's fault log with the step it touched.

## Invariants

| Id | Statement | Checked by |
|---|---|---|
| I1 | every participant reports the header's `state_digest` at the height it has replayed, none has halted, and the digest recomputed from its contracts is the header's | `invariants::check_i1`, after every settle |
| I2 | no key and no index is accepted twice on a lane; accepted indexes increase | `invariants::IndexBook`, per batch |
| I3 | per issuer, active `Iou` amounts equal issued minus redeemed in the model | `invariants::check_i3`, on participants at the head |
| I4 | every recorded outcome equals the outcome of a replay from genesis | `invariants::check_i4`, at the end |
| I5 | after an effective quantum day no accepted entry is authorized by a classical lane | `invariants::check_i5`, per batch |
| I6 | one entry's evidence bundle per batch verifies, and a flipped bit does not | `invariants::check_i6`, per batch |
| I7 | after the drain every command expected to succeed was accepted once, or a fault is recorded against it; an invalid step is never accepted | `invariants::check_i7`, at the end |
| I8 | no step panics | `runner`, around every step |

The model (`src/model.rs`) and the oracle never call `hw-ledger` or the contract
interpreter; CI refuses a file that does (`sim-model-independent-of-ledger`).

## What the workload does about faults

A dropped or held command, and a command a participant signs again after a
`E_COMMITMENT_MISMATCH`, can reach the ledger after later steps. The workload therefore stops
naming the contracts, lanes and parties such a command touched (`Directory` taints), and I7
asks only that a step with a fault recorded against it is never accepted when it should be
rejected, not that it carries the exact code. A command whose every send was refused with
`E_COMMITMENT_MISMATCH` in a run with faults is excused only when a sequenced send carried
authorizations from more than one party, because participants do not re-sign a submission
assembled from several parties' links; a single-party command lost that way is an I7
violation.

## Sabotage

`crates/hw-sim/tests/sabotage.rs` runs the fixed seed list (`SEEDS` at `TEST_STEPS`, the
default fault rate) against three deliberately broken ledgers. Each is a decorator around
`hw_ledger::Canonical`, defined in the test file and installed on the sequencer and on every
participant, so the replicas agree and only the invariants and the oracle can notice. A
fourth test runs the same seeds with the canonical ledger and asserts none fails.

| Sabotage | Behaviour | Caught by | First seed that does |
|---|---|---|---|
| accepts a spent key | reports `Accepted` for a submission the ledger refuses with `E_COMMITMENT_MISMATCH` when the index it reveals is one the lane already consumed | I2 (a key accepted twice on a lane); I7 would catch the spent-key step expected to be rejected | 1 |
| skips a revocation | reports an accepted `Revocation` as `Accepted` without applying it, so the lane stays open | I7 (a step on the revoked lane, expected `E_REVOKED`, is accepted) | 1 |
| mis-reports a digest | flips one bit of the contract-store digest | I1 (the digest recomputed from a participant's contracts is not the header's) | 1 |

"First seed" is the lowest seed of the list that fails; the test prints it. Seeds after the
first failure are not started.

## What it does not cover

- An honest ordering service only: the sequencer attests what it orders and is never
  adversarial (S11 and S12 cover the adversary).
- `ml-dsa-65` roots; SLH-DSA is covered by the vectors and the scenarios.
- No HTTP layer: links are in memory. The compose stack has its own scripts.
- No persistent queue: a sequencer restart loses its queue, and a restart is deferred while
  the queue holds a registration or delegation.
- Wall-clock behaviour: the clock is a test clock moved by the runner.

## Participant recovery limits seen

These are not fixed in this flight and the simulation works around them.

- A command sequenced after its `max_sequencing_time` (`E_MAX_SEQUENCING_TIME`) or onto a
  lane revoked meanwhile (`E_REVOKED`) is not signed again by the participant.
- A registration or delegation lost before it reached the sequencer is not sent again.
- A participant that restarts forgets its in-flight commands, its resubmission map and which
  lanes were pinned.

## Tuned values

`sim.fault_rate_ppm` stays at 20000 and `sim.soak_seeds` is 10 (SPEC 5 says 200). Every fault
kind fires in every seed at 5000, 20000 and 80000 ppm; 20000 meets the rule and is kept. A
seed of 2000 steps costs about two CPU-minutes, almost all of it ML-DSA-65 signing and
verification, so a soak of 10 seeds takes about 7.5 minutes on 8 cores, still above the two
minutes SPEC asks for (the rule's floor of 10 binds). Both tables are in
`docs/tuning/simulation.md`. `hw-sim soak` prints, before its last line, in how many seeds each
kind fired and how many commands a fault was recorded against, recovered or lost.

## Defects found

Defects in `hw-participant`, found by the simulation or by building it, each fixed with a
regression test:

- A participant that restarted came back with an empty lane book and could not sign (found
  while building the restart fault, fixed in P2-03): `crates/hw-participant/tests/restart.rs`,
  `restart_supersedes_every_open_chain_lane` and its siblings.
- A participant that restarted with a `batches.log` that did not yet hold a lane's delegation
  never adopted the lane once the delegation was sequenced, and could not sign for the party
  again (found by a soak at a 20 percent fault rate, fixed in P2-14):
  `crates/hw-participant/tests/restart.rs`,
  `a_lane_accepted_after_the_restart_replay_is_adopted_at_the_next_sync`, and the failing
  run itself replayed in `crates/hw-sim/tests/regressions.rs`,
  `seed_1_steps_60_parties_3_restarted_participant_adopts_a_late_lane`.

None in `hw-ledger` or `hw-sequencer`: the invariants held on the fixed seed list, on throwaway
sweeps of 130 seeds (network faults) and 72 seeds (all six faults) at a 10 percent rate, on 160
seeds at 20 percent for 120 steps, and on the 32-seed tuning soak at each of the three rates.

Corrections to the simulation itself (not defects of the system under test): the drain had to
order what was queued before moving time past `submit.max_sequencing_ms`; the workload stops
naming what a dropped, held or re-signed command touches; the deadline guard of the workload is
three batch intervals (a command is sequenced up to one interval after it was issued); I7 does
not demand an exact code for a step a fault was recorded against.
