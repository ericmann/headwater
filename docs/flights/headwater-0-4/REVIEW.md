# Headwater 0.4 review
Round: 3

Branch `build/2026-12-09`, base `c287a90282ab`, head `254090b`. There are 56 tasks, all done: 0 blocked, 0 skipped. This round reviews what changed since the round-2 review (`4580321..254090b`), which is R2-01 and R2-02.

## Verdict

APPROVED

`kukulu_verify` with no files is green at `254090b`:

- All 29 constraints pass, with no hits and no fixture failures.
- `cargo check`, `cargo fmt --check`, `clippy -D warnings`, `check-headers.sh` (324 files), `check-deps.sh` (10 members) and `cargo test --workspace --locked` all pass.

Both round-2 findings are fixed:

- **R2-01.** `runner.rs` now has `check_batch` (I13, then I5, then I14, in the old order) and `check_replay` (`check_i14_replay`, then `check_i4`). The runner calls both. Two sabotage tests now go through `check_batch`: `a_ledger_that_skips_e_algorithm_trips_i13` and `a_ledger_that_ignores_retirement_trips_i14`. A new test, `a_ledger_that_changes_an_outcome_accepted_before_a_retirement_trips_i14_on_replay`, goes through `check_replay`. Each test has a canonical-ledger control in the same loop. The D16 spellings are fixed ("authorized", "Behavior"). The guide's count, "ten sabotaged ledgers", matches the ten `a_ledger_that_*` tests.
- **R2-02.** `sim_a_lane_of_a_sunset_algorithm_is_not_reanchored` in `crates/hw-participant/tests/params.rs` covers both retired-algorithm filters in `lanes.rs`:
  - The worn-lane stop at `:710`. A worn `p256` lane is not stopped, which the test shows after the retirement is lifted.
  - The re-anchor at `:732`. A `p256` lane stopped by the holder rule is not re-anchored while `p256` is retired.

  A worn `p384` lane is re-anchored. The change touches tests only.

Neither commit touched a file outside its task's Files touched list. `.gitignore`, `.gitattributes`, `.github/`, `NOTICE` and the goldens are untouched.

## Findings

None in categories 1 to 7.

## Mutation sampling

This round mutated only the files of the round-2 fix tasks. It is past `review.mutationFixRounds` (2), so a survivor goes under Notes, not into a task.

| File | Mutant | Result |
|---|---|---|
| `crates/hw-sim/src/runner.rs` | drop `check_i13` from `check_batch` | killed by `a_ledger_that_skips_e_algorithm_trips_i13` (`None` instead of `I13`); confirmed on the unmutated tree |
| `crates/hw-sim/src/runner.rs` | drop `check_i14_replay` from `check_replay` | killed by `..._trips_i14_on_replay` (`I4` instead of `I14`); confirmed |
| `crates/hw-sim/src/runner.rs` | `final_checks` calls `check_i4` instead of `check_replay` | survived (Note 1) |
| `crates/hw-sim/src/runner.rs` | the per-batch call keeps only an I5 result from `check_batch` | survived (Note 1) |
| `crates/hw-participant/src/lanes.rs` | drop the retired filter on worn lanes (`:710`) | failed on the expected assertion, `params.rs:354`: `used_up` was re-anchored. The tool reported "inconclusive" only because its confirm re-run timed out during the 40-minute rebuild. The unmutated test passes in this round's `kukulu_verify`, so I count it as killed. Logged as tool feedback. |

## Spec issues

These are unchanged from round 2 and are for the owner to decide.

1. **SPEC 2 against SPEC 6.3 and PROTO §4.** On a version-1 genesis, an unlisted root or lane algorithm is now `E_ALGORITHM`, where 0.3 answered `E_MALFORMED`. A 0.3 log holding such an entry therefore no longer replays. `CHANGELOG.md` says `Breaking: yes` and gives the reason. The owner either accepts this or amends PROTO §4 for version 1.
2. **D2 (PLAN spec issue 6).** §15.2 step 6 also refuses an `Assign` authorized on a lane of a retired algorithm. It is implemented as written, and the simulation oracle follows it.
3. **PROTO §9 on version 1 (PLAN spec issue 4).** A version-1 quantum-day record that names one algorithm stays `E_MALFORMED`, as in 0.3. The simulation oracle (`expect_retirement`) encodes the same reading.
4. PLAN spec issues 1, 2, 3, 5 and 7 to 15 stand as written.

## Manual checks still owed

None from the tasks: every task logs `Manual check: none; covered by ./scripts/preflight.sh`. By SPEC 10.5, these stay with a person:

- the merge, the tag and the release
- publishing the explainer site (`gh workflow run walkthrough.yml --ref main`)
- the paper's own text
- the owner's decision on D2

## Notes

1. **The runner's own call sites are still unchecked (advisory).** R2-01 took the factored route that round 2 allowed. Removing a check from `check_batch` or `check_replay` is now caught. Two mutants of the call sites still survive:
   - The runner keeps only I5 from `check_batch` (`runner.rs:2122`).
   - `final_checks` calls `check_i4` in place of `check_replay` (`runner.rs:2176`).

   No whole run can trip I13 or I14 first, because the oracle reports I7 earlier, so these call sites are held by reading only. The remaining risk is one line each. A test that runs `hw_sim::run` with a sabotaged `Applier` and reaches I13 or I14 would close it.
2. **CI.** `prChecks` reads `unknown: no checks reported on the 'build/2026-12-09' branch`. This is expected, because the workflow has only `workflow_dispatch`. The last dispatched run was green on `fb35f8b` (P3-14), which predates S26, the version-2 simulation and the R1 and R2 fixes. `preflight.sh --bench` and `fresh-clone.sh` have not been re-run since P3-14. `soak.sh` (R2-01) and `demo.sh all`, `smoke.sh` and `recovery.sh` (R2-02) ran in the round-2 verifies. The summary should say all of this.
3. **"normalised".** The British spelling appears in two new test lines, `bless_script.rs:210` and `demo_script.rs:56`. Both match messages from 0.3 scripts (`bless-transcripts.sh:107`), so changing them means changing those scripts too.
4. **Trailing space.** `docs/guide/13-verification.md:91` still ends in a trailing space.
5. **Still open from round 2 and advisory:**
   - S26-E4 relies on the default `algs.root` without printing K's `root_alg`.
   - `NetInProcEnv::genesis` and `NetHttpEnv::genesis` panic on a version-2 domain by design.
   - `seed_len().saturating_sub(64)` appears outside `hw-crypto`.
   - `algorithm_facts` recomputes `retired` instead of calling `retired_at`.
   - The adversary's forge uses only the version-1 ordering row.
6. **Codebase note from R2-02.** The `entropy` helper in `params.rs` repeats within a few draws. Use `counted_entropy` where submission ids matter.
