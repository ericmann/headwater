# Review: Headwater 0.2 build (build/2026-11-27-2)
Round: 2

## Verdict

APPROVED

Scope: the whole branch from base `bd4a35ffb16c` to `c66aab8`. Round 1 reviewed every task commit up to `d40ca0e`. This round reviews the three fix tasks since `c168787` (R1-01 `7cad348`, R1-02 `7644560`, R1-03 `ae937ca`) against their PLAN entries and SPEC 6.3 and 6.6. 83 tasks are done, none blocked or skipped.

The fix round touched only `crates/hw-sim/src/invariants.rs`, `crates/hw-sim/tests/invariants.rs`, `crates/hw-sim/tests/regressions.rs` (new), `crates/hw-cli/tests/tour_check.rs`, `docs/testing/simulation.md`, and the pipeline's own `docs/HANDOFF.md`, `docs/PROGRESS.md` and `.kukulu/state.json`. None of `.gitignore`, `.gitattributes`, `NOTICE`, CI config, `CLAUDE.md` or `docs/kukulu.json` changed.

Verification run by the reviewer:

- `kukulu_verify` with no files: green. All 22 constraints pass their fixture self-tests with zero hits. Typecheck, fmt, clippy, `check-headers.sh`, `check-deps.sh` and `cargo test --workspace` all pass.
- `kukulu_verify` with `crates/hw-sim/src/invariants.rs`: green, and it also ran the `./scripts/soak.sh` extra. The soak ended `soak: 10 seeds, 0 failed` (13546 commands expected to succeed, 2001 hit by a fault, 1757 recovered, 244 lost and recorded). The narrowed I7 excuse therefore raises no new violation across the soak seeds.
- PR checks: `prChecks` reported `unknown: no checks reported on the 'build/2026-11-27-2' branch`. CI is `workflow_dispatch` only, so this is not a finding.

Mutation sample on the fix round's files. All five runs were targeted and passed `confirmKill`, and each kill was confirmed against the unmutated tree:

- `crates/hw-sim/src/invariants.rs`: removing `&& ids.iter().any(|id| multi_party.contains(id))`, which restores the round 1 any-kind excuse, was killed by `i7_flags_a_single_party_command_lost_to_commitment_mismatches`. The implementer did not run this mutant. The reviewer ran it.
- `crates/hw-participant/src/lanes.rs`: deleting `self.restore_lane_book();` from `process_outcomes` was killed by `seed_1_steps_60_parties_3_restarted_participant_adopts_a_late_lane`, with an I7 violation at step 44 (Transfer). The participant fix that hw-sim found now has a seed-named guard, as SPEC 6.3 requires.
- `crates/hw-cli/src/tour/check.rs`:
  - The qubit rule (`contains("qubitx")`) was killed by `check_fails_on_a_qubit_estimate`.
  - The brace rule (`unbalanced && false`) was killed by `check_fails_on_an_unbalanced_brace`.
  - The placeholder-name rule (`if name.is_empty() {`) was killed by `check_fails_on_a_bad_placeholder_name`.
  - Each mutant failed exactly its own test and none of the other eight `check_fails_on_*` tests.

## Findings

None. Category by category:

- **Category 1 and 2 (constraints and boundaries).** No hits, and nothing in the diff crosses a boundary. `invariants.rs` still names neither `hw_ledger::apply` nor the interpreter (sim-model-independent-of-ledger is clean). The regression test's seed, step, party and fault-rate literals live in a `tests/` file, which the tunables rule permits.
- **Category 3 (tests).** The three round 1 findings are closed, and the mutants above prove each one.
  - R1-01 decides "multi-party" from the sequenced `Submission` envelope's distinct authorizing parties, as the task asked. This is the reading most consistent with SPEC 6.3 I7.
  - R1-02's test replays the parameters that commit a0677c0 recorded, and runs in about 5 s.
  - R1-03's fixtures use the file's `broken` helper and keep every other rule passing.
- **Category 5 and 6 (spec drift and interpretation).** `docs/testing/simulation.md` now states the narrowed excuse exactly and lists the new regression test under "Defects found". The one interpretation choice in this round (R1-01, multi-party read from the envelope) matches the plan's design constraint.

## Spec issues

Carried from round 1, none resolved by this round, since they need the owner:

- **SPEC 5's table is stale on two keys.** `sim.soak_seeds` is 10 (P2-14) and `bench.floor_ratio_ppm` is 250000 (P3-08). Both follow the plan's decision rules, and both tasks reported the disagreement.
- **The soak misses SPEC 5's time target.** SPEC 5 says to tune `sim.soak_seeds` "so a soak takes about two minutes". The plan's floor of 10 seeds takes about 446 s. Either the target or the floor should change.
- **The benchmark gate catches only collapses.** At 250000 ppm, a quick run at about 43 percent of baseline still passes (`docs/tuning/bench-floor.md`). The owner should decide whether per-mode floors or a quieter quick run are wanted.
- **P2-14's fault-rate rule contradicts itself.** It says to use "the smallest rate at which every kind fires in 90% of seeds; if 20000 meets that, keep it". At 5000 all six kinds fired in 32 of 32 seeds. The implementer kept 20000, and the owner may want to confirm.
- **HANDOFF lists a divergence that does not exist.** It says SPEC 5 is stale on `quantum_day.min_notice_ms`, but SPEC 0.2 section 5 already says 1000.
- **Known-gap candidates (clean-room guard).** None, because clean-room mode was off for this flight (`cleanroom: null`).

## Manual checks still owed

From HANDOFF.md:

- None required: every manual check is replaced by `./scripts/preflight.sh`. Phase 4 results: `fresh-clone.sh --bench` at `e519f3e` ended `preflight: PASS`, and CI run 46164363973 succeeded. Manual check: NOT VERIFIED (human).
- The owner still cuts the video from `out/tour/tour.json`.

Also owed by the owner:

- A citation for the "detection-triggered algorithm switches" row of `docs/guide/15-prior-art.md`. It reads `citation needed (owner)`, as P4-16 instructed.

## Notes

- The round 1 fix tasks named `kukulu_mutate` in their verification lines, but the implementer reported that the tool was not offered to it. It applied each mutant by hand in a throwaway worktree outside the repo, and it never ran the R1-01 mutant. The reviewer reran all five here. This is logged as pipeline feedback and is not a code finding.
- `i7_excuses_a_multi_party_submission_desynced_by_a_fault` also sets `intent.kind = TreasuryCreate`. The excuse no longer reads the kind, so that line is decorative. It is harmless.
- These round 1 notes still stand and are advisory only:
  - `scripts/recovery.sh` sets `HW_BATCH_INTERVAL_MS` in the script rather than in a `deploy/scenarios/<name>.env` file.
  - hw-sim never drops or duplicates registrations or delegations.
  - `Transcript::finish` names the first failed check even when that check is unnumbered.
