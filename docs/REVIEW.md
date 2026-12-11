# Headwater 0.4 review
Round: 2

Branch `build/2026-12-09`, base `c287a90282ab`, head `d723b5d`. 54 tasks, all done: 0 blocked, 0 skipped. This round reviews what changed since the round-1 review (`9cee83f..d723b5d`): P1-07, P1-08, P1-09 and P1-11 (the version-2 simulation), P2-12 (S26), P3-12 (the sunset figure) and R1-01 to R1-04.

## Verdict

CHANGES REQUESTED

`kukulu_verify` with no files is green at `d723b5d`. All 29 constraints pass with no hits and no fixture failures. Check, fmt, clippy, headers, deps and `cargo test --workspace --locked` all pass.

The round-1 findings are fixed:

- R1-01 regenerates every ML-DSA-87 signature byte for byte.
- R1-02 asks for an SLH-DSA root and checks that the default gives row 1.
- R1-03 sets `Breaking: yes` and explains why.
- R1-04 removes every "not built" statement. C-156 and C-157 exist.

S26 is built in process and over compose. The compose run `out/transcripts/S26.norm.txt` matches `docs/transcripts/S26.txt`, and all 26 compose transcripts end in `PASS`. `NOT_YET_BUILT` is gone, and `coverage.rs` pins 119 assertions. `DOMAIN_SETTINGS` and `deploy/scenarios/S26.compose.yaml` are now compared both ways, and the comparison fails when nothing is compared. The S1 to S21 goldens, `NOTICE`, `.gitignore`, `.gitattributes` and `.github/` are untouched.

Approval is blocked by two category-3 gaps:

1. The simulation's wiring of I13 and I14 is untested (three surviving mutants).
2. Half of the P1-08 defect fix has no regression test.

## Findings

### 1. Category 3 (mutation): no test notices if the simulation stops checking I13 and I14 (SPEC 6.4)

Three mutants of `crates/hw-sim/src/runner.rs` survived:

- `runner.rs:2101`: deleting `check_i13(...)` from the per-batch chain.
- `runner.rs:2103`: deleting `.or_else(|| check_i14(...))`.
- `runner.rs:2159`: deleting `check_i14_replay(...)` from `final_checks`, which leaves only `check_i4`.

What is wrong:

- `a_ledger_that_skips_e_algorithm_trips_i13` and `a_ledger_that_ignores_retirement_trips_i14` (`crates/hw-sim/tests/sabotage.rs:603`, `:687`) build a world by hand. They then call `check_i13` and `check_i14` on its batches themselves (`first_found`), so they prove the check functions work, not that the simulation runs them.
- The `invariants.rs` tests do the same.
- No whole run, fixed seed or soak can fail on a removed check, because the canonical ledger never violates it.

Only `a_ledger_that_retires_all_on_a_sunset_trips_i7` goes through `hw_sim::run`.

What breaks: SPEC 6.4 says the simulation checks I1 to I12 plus I13 and I14, and that each sabotaged `Applier` trips its invariant. As built, a simulation that silently dropped I13 or I14 would still pass every test, and C-157's claim that the version-2 seeds hold I13 and I14 would be unchecked.

Minimal fix: make the I13 and I14 sabotage tests go through the code the runner runs. Two ways:

- Run `hw_sim::run` over the version-2 seed list, as the I7 test does, and assert that the first violation is I13 (resp. I14), with the canonical ledger passing the same run.
- Where a whole run cannot reach the invariant first, move the runner's per-batch checks and its per-domain final replay into public functions that the runner itself calls, and have the targeted tests drive their batches through those functions. Keep the RNG draws and the order of checks unchanged, so `version_1_runs_are_unchanged` holds.

Add a test that fails when `final_checks` no longer runs `check_i14_replay` (I14 reported before I4).

In the same files, D16 asks for American English: `invariants.rs:209` says "authorised", and the new sabotage table in `docs/testing/simulation.md` is headed "Behaviour".

Belongs to P1-09.

### 2. Category 3: the re-anchor half of the P1-08 defect fix has no regression test

Where: `crates/hw-participant/src/lanes.rs:710` and `:732`.

What is wrong:

- P1-08 fixed the participant in three places: lane choice (`:370`), the worn-lane stop (`:710`) and re-anchoring (`:732`).
- Its regression test `sim_a_lane_of_a_sunset_algorithm_is_not_picked` (`crates/hw-participant/tests/params.rs:234`) only checks `authorize`.
- No participant test covers a lane of an algorithm that is retired while another classical algorithm stays in service. `no_chain_reanchor_after_cutover` only covers a full quantum day.
- Removing the filter at `:710` ran past the 40-minute cap under `kukulu_mutate`, so the result is inconclusive, and reading the tests shows nothing that would catch it.

What breaks: if either filter is lost, a participant again stops and re-anchors a lane of a sunset algorithm. The superseding delegation is then `E_QUANTUM_DAY`. The commit body and `docs/testing/simulation.md` say the participant "does not re-anchor them", but no test holds that.

Minimal fix: add a test to `params.rs` on a version-2 domain with `p256,p384` chains and `p256` retired. A `p256` lane that is worn out (at `max_uses`) is neither stopped nor re-anchored. A worn `p384` lane is re-anchored. The test fails when either filter is removed.

Belongs to P1-08.

## Mutation sampling

Round 2 mutates the files of the last fix round only (`git diff --name-only 9cee83f..HEAD`).

| File | Mutant | Result |
|---|---|---|
| `crates/hw-sim/src/runner.rs` | drop `check_i13` from the per-batch checks | survived (finding 1) |
| `crates/hw-sim/src/runner.rs` | drop `check_i14` from the per-batch checks | survived (finding 1) |
| `crates/hw-sim/src/runner.rs` | drop `check_i14_replay` from `final_checks` | survived (finding 1) |
| `crates/hw-sim/src/oracle.rs` | `expect_delegation` never predicts `E_QUANTUM_DAY` for a retired `Chain` algorithm | killed by `v2_seed_list_holds_every_invariant` (seed 337, I7), confirmed on the unmutated tree |
| `crates/hw-participant/src/lanes.rs` | drop the retired-algorithm filter on worn lanes | timed out at 40 minutes, so inconclusive (the tool reported it as killed); finding 2 is based on reading the tests |

Only the files above were mutated: rebuilding `hw-participant` or `hw-cli` pushes a targeted run past the 40-minute cap on this host. I checked the R1-01 to R1-04 test changes and the S26 controls by reading them:

- `negative_s26_e1` to `negative_s26_e4` each alter one value that their assertion reads.
- `changelog_0_4_*` read the 0.4.0 entry.

## Spec issues

1. **SPEC 2 against SPEC 6.3 and PROTO §4** (from round 1). On a version-1 genesis, an unlisted root or lane algorithm is now `E_ALGORITHM` where 0.3 answered `E_MALFORMED`, so a 0.3 log holding such an entry no longer replays. The changelog now says `Breaking: yes` with the reason. Whether to accept that or amend PROTO §4 for version 1 is the owner's decision.
2. **D2** (PLAN spec issue 6): §15.2 step 6 also refuses an `Assign` authorized on a lane of a retired algorithm. It is implemented as written, and the simulation's oracle follows it. Owner's decision.
3. **PROTO §9 on version 1** (PLAN spec issue 4): a version-1 quantum-day record that names one algorithm stays `E_MALFORMED`, as in 0.3. The simulation's oracle encodes the same reading (`expect_retirement`).
4. PLAN spec issues 1, 2, 3, 5 and 7 to 15 stand as written.

## Manual checks still owed

None. Every task logs `Manual check: none; covered by ./scripts/preflight.sh`. By SPEC 10.5, these stay human: the merge, the tag and the release, publishing the explainer site (`gh workflow run walkthrough.yml --ref main`), the paper's own text, and the owner's decision under D2.

## Notes

- `prChecks` reads `unknown: no checks reported on the 'build/2026-12-09' branch`. The workflow has only `workflow_dispatch`, so this is expected and not a finding. The last dispatched run was green on `fb35f8b` (P3-14), which predates S26 and the version-2 simulation.
- After round 1:
  - P1-11 ran `preflight.sh --quick` and `soak.sh`, both green.
  - R1-04 ran `demo.sh all` over compose, 26 of 26.
  - `kukulu_verify` is green.
  - The full `preflight.sh --bench` and `fresh-clone.sh` have not been run since P3-14. The summary should say so.
- S26-E4 relies on `algs.root`'s default (`slh-dsa-sha2-128s`) for K's root. It does not print or check the root, so the assertion would still hold if the default changed to another algorithm that `main` refuses. Printing K's `root_alg` as a `measured_text` would make the setup visible. That would change the S26 golden, which is new in 0.4 and may be re-blessed.
- `docs/guide/13-verification.md:91` ends in a trailing space.
- `NetInProcEnv::genesis` and `NetHttpEnv::genesis` panic on a version-2 domain by design. Only S13 to S21, which run on version 1, call them.
- From round 1, still open and advisory:
  - `seed_len().saturating_sub(64)` outside `hw-crypto` (`build.rs`, `primitives.rs`).
  - `algorithm_facts` recomputes `retired` instead of calling `retired_at`.
  - The adversary's forge uses the version-1 ordering row only.
