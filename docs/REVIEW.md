# Review: Headwater 0.2 build (build/2026-11-27-2)
Round: 1

## Verdict

CHANGES REQUESTED

Scope: every commit from base `bd4a35ffb16c` to `d40ca0e` (80 tasks, all done, none blocked or skipped). `kukulu_verify` with no files is green: all 22 constraints pass their fixture self-tests with zero hits, and typecheck, fmt, clippy, the header and dependency scripts, and `cargo test --workspace` all pass. No edits to `.gitignore`, `.gitattributes`, `NOTICE`, `CLAUDE.md`, `docs/protocol.md`, `docs/scenarios.md` or `docs/kukulu.json`. The only CI edit is the "Free disk space" step that P4-22 added to fix its own dispatch failure, which the task allowed. None of the three `hw-ledger` source files P3-04 touched differs from base, which matches its decision rule.

Mutation sample (24 targeted `kukulu_mutate` runs; two of them were reruns after a filter that matched the wrong tests):

- Killed. `hw-participant/src/lanes.rs` (restart lane-book stop rule), `hw-sequencer/src/core.rs` (restore through the installed applier), `hw-sim/src/model.rs` (a bad signature closes a Chain lane), `hw-sim/src/invariants.rs` (the I6 flipped bit; the I7 desync excuse is needed by seed 13), `hw-sim/src/oracle.rs` (the Execute expiry boundary), `hw-sim/src/faults.rs` (feed hold), `hw-bench/src/check.rs` (the floor comparison), `hw-bench/src/median.rs` (the spread flag), `hw-bench/src/evidence.rs` (a failed assertion in a slot), `hw-types/src/config.rs` (the `sim.soak_seeds` setter), `hw-cli/src/demo/normalize.rs` (dropping environment-dependent events), `hw-cli/src/demo/s08.rs` (S8-E6), `hw-cli/src/commands.rs` (`resubmitted_as`), `hw-cli/src/tour/check.rs` (protocol section, undeclared placeholder), `scripts/preflight.sh` (skip after failure), `docs/guide/03-cryptography.md` (a size, kill confirmed).
- Survived. Three in `crates/hw-cli/src/tour/check.rs`: the qubit rule, the brace rule and the placeholder-name rule (finding 3). Also the participant fix of P2-14 against the simulation's seed lists (finding 2).

## Findings

1. **Category 3 (tests): I7 excuses any command lost to `E_COMMITMENT_MISMATCH` in any run that saw a fault.** `crates/hw-sim/src/invariants.rs:381-393`.
   - What is wrong: `desynced` is true when the run has any fault at all, on any step, and every sequenced send of the intent was `E_COMMITMENT_MISMATCH`. Such an intent is then excused from "expected to be accepted, never was". The comment and `docs/testing/simulation.md:89-90` justify the excuse only for "a submission assembled from several parties' links", which only `TreasuryCreate` produces. The code applies it to every kind, single-party `IssueIou`, `Transfer` and `Redeem` included.
   - What would break: SPEC 6.3 I7 says a command expected to succeed is "accepted exactly once or was dropped by an injected fault and recorded as such". The fixed seeds and the soak run at 20000 ppm, so most runs have a fault. In those runs, a ledger or participant defect that rejects a valid single-party submission with `E_COMMITMENT_MISMATCH` and never gets it re-signed passes I7. The holder rule is exactly the code this simulation exists to check.
   - Mutation evidence: removing the excuse entirely fails seed 13 on a `TreasuryCreate` intent, so the excuse is needed only for multi-party submissions.
   - Minimal fix: apply the excuse only when the sequenced submission carries authorizations from more than one party, read from the batch entries. Single-party intents keep the strict rule.
   - Belongs to: P2-09 (introduced) and P2-08.

2. **Category 3 and 5 (tests and spec drift): the defect hw-sim found has no regression test named after its seed.** `crates/hw-participant/tests/restart.rs` (`a_lane_accepted_after_the_restart_replay_is_adopted_at_the_next_sync`); `docs/testing/simulation.md` "Defects found".
   - What is wrong: SPEC 6.3 says "A defect found in `hw-ledger`, `hw-participant` or `hw-sequencer` is fixed in this flight with a regression test named after the seed." P2-14 found a participant defect with hw-sim at seed 1, 60 steps, 3 parties and 200000 ppm (commit a0677c0). It fixed the defect with a hand-built unit test and no seed-named test.
   - What would break: with the fix removed (deleting `self.restore_lane_book();` from `process_outcomes`), `fixed_seed_list_holds_every_invariant`, `the_canonical_ledger_passes_the_same_seeds` and `seeds_with_every_fault_hold_every_invariant` all still pass. The simulation that found the defect would not catch it coming back. Only the unit test guards it.
   - Minimal fix: add `crates/hw-sim/tests/regressions.rs` with a test named after the seed that replays the failing run's parameters and asserts no violation. Confirm by mutation that it fails without the participant fix, and record the test in `simulation.md`.
   - Belongs to: P2-14.

3. **Category 3 (tests): three rules of `hw tour check` have no failing fixture.** `crates/hw-cli/src/tour/check.rs:165` (placeholder names must be lowercase letters and underscores), `:212` (a qubit estimate in narration), `:216` (an unclosed or stray brace). Each mutant that deletes a rule survives every test in `tour_check.rs` and `tour_build.rs`.
   - What is wrong: `narration_has_no_digit_and_no_qubit_estimate` and `every_placeholder_is_declared_and_digit_free` check only the committed storyboard, never the checker.
   - What would break: SPEC 6.6 says no qubit estimate may appear in the narration, and SPEC 3.17 says placeholders resolve by name. A regression in any of these rules ships silently.
   - Minimal fix: one broken-fixture test per rule in `crates/hw-cli/tests/tour_check.rs`, in the pattern of `check_fails_on_a_digit`.
   - Belongs to: P3-11.

No category 1 or 2 finding. The structural reading checks hold:

- `apply` is still the only validity decision. The `Applier` hook is used only by hw-sim and tests.
- No new primitive is written by hand.
- S12's steps, verdict line and settings are unchanged.
- The verdict comes from the expectations alone.
- The adversary still names no keystore.

## Spec issues

- **SPEC 5 table is stale on two keys.** `sim.soak_seeds` is 10 (P2-14) and `bench.floor_ratio_ppm` is 250000 (P3-08). Both follow the plan's decision rules, and both tasks reported the disagreement.
- **The soak does not meet SPEC 5's time target.** SPEC 5 says to tune `sim.soak_seeds` "so a soak takes about two minutes". The plan's rule has a floor of 10 seeds, and 10 seeds take about 446 s. Either SPEC's target or the floor should change.
- **The benchmark gate cannot catch a halving of throughput.** At 250000 (P3-08) the check passes a quick run with `HW_BATCH_INTERVAL_MS=10`, which is about 43 percent of baseline, as recorded in `docs/tuning/bench-floor.md`. The gate that replaces 0.1's "read the report" check therefore catches only collapses. The owner should decide whether per-mode floors, or a quieter quick run, are wanted.
- **P2-14's fault-rate rule is self-contradictory.** "Use the smallest rate at which every kind fires in 90% of seeds; if 20000 meets that, keep it" contradicts itself when 5000 also meets it, as measured: all six kinds fired in 32 of 32 seeds at 5000. The implementer kept 20000, the reading that keeps more fault coverage. The owner may want to confirm.
- **HANDOFF lists a divergence that does not exist.** It says SPEC 5 is stale on `quantum_day.min_notice_ms`, but SPEC 0.2 section 5 already says 1000.
- **Known-gap candidates (clean-room guard).** None: clean-room mode was off for this flight (`cleanroom: null`).

## Manual checks still owed

From HANDOFF.md:

- None required: every manual check is replaced by `./scripts/preflight.sh`. Phase 4 results: `fresh-clone.sh --bench` at `e519f3e` ended `preflight: PASS`, and CI run 46164363973 succeeded. Manual check: NOT VERIFIED (human).
- The owner still cuts the video from `out/tour/tour.json`.

Also owed by the owner:

- A citation for the "detection-triggered algorithm switches" row of `docs/guide/15-prior-art.md`. It reads `citation needed (owner)`, as P4-16 instructed.

## Notes

- `scripts/recovery.sh:26` exports `HW_BATCH_INTERVAL_MS` with a default of 1000. That respects "vary a key only through its `HW_*` variable", but it puts a process setting in a script rather than in a `deploy/scenarios/<name>.env` file, as S12 does. A `recovery.env` would keep every non-default stack setting in one place.
- hw-sim applies network faults only while the runner's gate is open around a command submission. Registrations and delegations are therefore never dropped or duplicated. `simulation.md` says why, but it could list this under "does not cover" too.
- `Transcript::finish` names the first failed check, numbered or not. When an unnumbered check fails before a numbered one, the verdict omits the assertion id. The negative controls tolerate this because each tampers with one value. It is worth knowing when reading a FAIL line.
