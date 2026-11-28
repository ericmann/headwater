# Summary: Headwater 0.2 build

## Merge line

Branch `build/2026-11-27-2`, base `bd4a35ffb16c` → head `6c44cdf` (before this summary commit), 188 commits, 2 reviews, final verdict **APPROVED** (review 2). 83 of 83 tasks done, none blocked or skipped.

## What was built

**Phase 0: housekeeping and the entry point (P0-01 to P0-06).** The workspace is now version 0.2.0 and has a `CHANGELOG.md` with `## [x.y.z]` headings. A single HTTP timeout function, `hw_sequencer::boot::http_timeout`, replaces four copies of the formula, and a test pins the adversary retry loop. Three manual checks from 0.1 are now automated: spike versions against `Cargo.lock`, PROTO §3 sizes against `hw-crypto`, and PROTO §13 limitations against the README. `scripts/preflight.sh` is the one verification entry point, and its exit contract is tested. The GitHub workflow is cut down to one preflight step and still runs only on dispatch.

**Phase 1: evidence that the tests test (P1-01 to P1-20).** Every vector directory has a `SOURCE.toml` with upstream URL and hashes. `extract.py` regenerates the vectors, and `scripts/check-vectors.sh` re-fetches and compares them. Transcripts are now structured and normalised: each scenario writes `.json` and `.norm.txt`, and both in-process and compose runs are compared with goldens under `docs/transcripts/`. All 44 `Expect:` lines have an assertion id (`S<n>-E<k>`) and a negative control that tampers with one value and checks that exactly that assertion fails. `scripts/mutants.sh` (cargo-mutants 27.1.0) ran a restricted pass over `hw-ledger` and `canon.rs`. Its survivors were killed or classified, and `mutants.sh --check` runs under `preflight.sh --full`.

**Phase 2: simulation and recovery (P2-01 to P2-18).** Five new config keys were added. A new `Applier` hook lets a sabotaged ledger be installed in tests and the simulation only. The new `hw-sim` crate has seeded randomness from `hw_crypto::hash::h`, a model written from PROTO without importing the ledger, a seventeen-kind workload, six injected faults, invariants I1 to I8, a fixed seed list under `cargo test`, and sabotage tests that must catch three broken ledgers. A restarted participant now rebuilds its lane book (`Static` lanes kept, open `Chain` lanes superseded). hw-sim found a defect in lane adoption after a restart, and P2-14 fixed it. The phase also added `scripts/soak.sh`, `scripts/smoke.sh`, `scripts/recovery.sh`, the matching preflight steps, and new `hw` subcommands (`contracts`, `batches`, `submission`, `--no-wait`).

**Phase 3: numbers, claims and the tour (P3-01 to P3-14).** New tools: `hw-bench median`, `hw-bench check` (sizes exact, throughput against a share of the baseline) and `hw-bench evidence` (twenty slots). `docs/bench/thresholds.toml` holds baselines from three full and three quick runs. A cached state digest was measured and not kept. `scripts/evidence.sh` produces the full evidence in one command. `docs/api.md` covers every route and is checked against the routers. `docs/CLAIMS.md` lists 38 claims, and every README number now carries a claim id. Also built: `docs/video/storyboard.toml`, `hw tour check`, `hw tour build` and `scripts/tour.sh`, which resolve a digit-free nine-scene narration against a real run.

**Phase 4: the guide (P4-01 to P4-22).** `docs/guide/` has seventeen reference pages, a glossary and Mermaid sequence diagrams for fifteen flows. Fifteen of the pages were written in three parallel streams (P4-03 to P4-17). `crates/hw-cli/tests/guide.rs` checks the guide against the code: links, glossary, protocol sections, codes, algorithms, tags, config defaults, routes, subcommands, sizes, worked examples, rule tests, the code map and flows. `scripts/check-docs.sh` parses every Mermaid block with a pinned `mermaid-cli`. `scripts/fresh-clone.sh` runs preflight in a clean clone. The phase ended with a passing CI dispatch.

**Review fixes (R1-01 to R1-03).** The I7 commitment-mismatch excuse now applies only to multi-party submissions. The P2-14 participant defect has a seed-named hw-sim regression test. Three `hw tour check` rules (qubit, brace, placeholder name) now have failing fixtures.

## Decisions that shaped it

From PLAN.md Decisions:

- Transcript differences between in-process and compose runs: none by default. Lines that legitimately differ are marked environment-dependent, dropped, and recorded in `crates/hw-cli/tests/golden.rs` (P1-15). In practice these were S5 batch_height, nine S7 later-submission lines and the S12 adversary clock.
- The cargo-mutants pass is restricted to `hw-ledger` and `canon.rs` when the estimate exceeds four hours. The estimate was about 4.2 h for 682 mutants, so the pass was restricted to 328 mutants (P1-17).
- A sequencer restart does not persist its queue. The holder rule is asserted to recover what was lost (P2-10, P2-17).
- Runner limits are handled by shortening soak and bench through `HW_*` env in the workflow, with no step removed (P4-22).
- Vector sources are pinned to ACVP-Server commit `975de31e…` and the RFC Editor texts (P1-01 to P1-03).
- No task reads or writes the white paper (SPEC 6.11).
- Mermaid uses an image pinned by digest, with a fallback to `npx` at the same version (P4-02).
- CHANGELOG headings are `## [x.y.z]` and keep the `Breaking: yes|no` line, with no `### Breaking changes` heading (P0-01).
- `preflight.sh --bench` gates the benchmark, the bench check and the tour step. Without the flag they are printed as skipped. Phase-end tasks pass the flag (P0-04).
- Preflight runs as a background shell command in phase-end tasks.
- `docs/api.md` is built in Phase 3 (P3-09).
- The planner updates `CLAUDE.md`, and no task edits it.
- The one timeout function lives in `hw_sequencer::boot`, and the old names remain as re-exports (P0-02).
- Repository-rule tests live in `crates/hw-crypto/tests/`. Script exit-contract tests live in `crates/hw-cli/tests/<name>_script.rs` and use fake programs.
- Vector extraction is a Python standard-library helper beside the vectors, not under `scripts/` (P1-01).
- Assertion ids are `S<n>-E<k>`, one per `Expect:` line. Unnumbered checks still count toward the verdict.
- Print-only `Expect:` lines still get a real check (P1-07, P1-11 to P1-13).
- The structured transcript is `{ scenario, title, passed, assertions, events }`. The normaliser works on typed events: times, ids, batch heights and durations become tokens (P1-05, P1-06).
- Negative controls use a `Tamper` decorator. A control passes only when exactly its assertion fails.
- Sabotage uses an `Applier` trait installed at construction, and the `applier-hook-only-in-sim` constraint keeps it out of every binary (P2-02).
- Simulation randomness comes from `hw_crypto::hash::h`, with no new dependency.
- The simulation model is driven by what was sequenced and imports neither `hw_ledger` nor the interpreter.
- I7 also covers invalid submissions. I1 also recomputes the digest by PROTO §10 (P2-08).
- hw-sim uses `ml-dsa-65` roots.
- A restarted participant supersedes its open `Chain` lanes and keeps its `Static` ones (P2-03).
- All five new config keys land in P2-01.
- There is one dotted benchmark-key namespace, resolved in `hw_cli::benchkeys` (P3-01).
- `thresholds.toml` has `[sizes]`, `[full]`, `[quick]`, `[timings]` and `[machine]` tables (P3-03, P3-07).
- `hw-bench check` prints every comparison, then exits 1 with the class named, sizes first.
- State-digest tuning runs before the evidence run.
- `evidence.sh` rewrites baselines only with `--write-baselines` (P3-06).
- The claims ledger has the columns `id | claim | kind | value | evidence | companion` (P3-10).
- Storyboard placeholders are declared in `[placeholders]` with digit-free names, and each narration is a single line (P3-11).
- The tour runs S1, S2, S5, S6, S10, S8, S11 and S12. S5 was added to SPEC's list (P3-13).
- Each guide flow is a `sequenceDiagram` preceded by `<!-- flow: <id> -->`.
- The only parallel wave is Phase 4's fifteen guide pages in three streams. Everything else is serial.
- Each phase end appends its lines to the `## [0.2.0]` CHANGELOG entry.
- There is one CI dispatch, in P4-22, after a local `fresh-clone.sh --bench` passes.
- The operator raised maxRounds from 3 to 6 (2026-11-27).

Interpretation choices from HANDOFF.md and the task logs:

- P0-02: the retry loop code is unchanged and only pinned by a test.
- P1-09: S5 fetches evidence twice and tampers with the second fetch. The "other batch" is picked by feed position, not height. The S6-E3 control learns A's root key from the batch rule.
- P2-14: the fault rate stays at 20000, although 5000 also met the rule's 90% threshold (see Spec issues).
- P3-04: the cached state digest gained only +0.5% e2e, below the 20% rule, so the `hw-ledger` files were restored exactly.
- P3-09: `docs/api.md` has one section per service and one entry per declared route, with fields read from the handlers.
- P3-10: the machine description (CPU vendor) is quoted as measured data. The "name no company" rule is read as being about ledger networks.
- P3-11 and P3-12: the tour check covers scenes, digits and qubits, placeholders, claims, assertions, bench-key grammar, protocol sections and word range. Sizes resolve exactly, and other values to 3 significant figures.
- P4-03: worked-example blocks are `key = value` lines, and their hex came from an uncommitted scratch test.
- P4-04: PROTO 4.2 gives no code for shape failures, so the guide states the code's `E_MALFORMED`.
- P4-05: the authorization-count check happens before rule 1 (`E_MALFORMED`) and is documented as a pre-rule check. Rule 7 has no rejection.
- P4-06: `Divergence` and `EvidenceError` variants are named as the code has them.
- P4-07 and P4-17: "no key, key hash or delegation id in contracts" is presented as a design decision and a property of the built-in templates, not as a PROTO rule.
- P4-10: where the code defaults and SPEC differ, the guide uses the code defaults.
- P4-13: scheme sizes without a claim id cite `thresholds.toml` keys. The page says honestly that ML-DSA-44 verify is faster than P-256.
- P4-14: PROTO §13's white-paper sentence is omitted. Items 6 to 8 have no claim row, and the page says so.
- P4-18: bold run-in labels are not glossary terms, and plural terms match singular entries. The glossary spells `max_sequencing_time` as in the code. The index label is "Paper map".
- P4-19: the route reader is shared in `crates/hw-cli/tests/routes_reader/mod.rs`. A backticked `hw …` span counts every prefix path it resolves.
- P4-20: diagram kinds are checked per page.
- P4-21: a commit no branch reaches is fetched by hash. The clone lives under `TMPDIR`, and compose naming is left to preflight and demo.sh.
- P4-22: a "Free disk space" step was added to `.github/workflows/preflight.yml` after the first dispatch ran out of disk.
- R1-01: "multi-party" is decided from the sequenced Submission envelope's distinct authorizing parties, not from the step kind.

## Assumptions still in play

| Key | Final default | Status |
|---|---|---|
| `sim.fault_rate_ppm` | 20000 | Tuned (P2-14). Kept: 5000, 20000 and 80000 all had every fault kind in 32 of 32 seeds (`docs/tuning/simulation.md`) |
| `sim.soak_seeds` | 10 (SPEC says 200) | Tuned (P2-14). Set by the rule's floor; 10 seeds take about 446 s, not SPEC's two minutes |
| `bench.floor_ratio_ppm` | 250000 (SPEC says 500000) | Tuned (P3-08), from lowest-to-median ratios (`docs/tuning/bench-floor.md`) |

## Spec issues

From PLAN.md (each was resolved in the plan as stated; SPEC should say which reading is meant):

1. `preflight.sh --bench` appears in the usage line but is never defined. It now gates bench, check and tour.
2. Throughput baselines come from the development machine, but CI runs on a hosted runner. A `bench: true` dispatch may need `HW_BENCH_FLOOR_RATIO_PPM`.
3. `docs/api.md` is asked for in both Phase 0 and Phase 3. It was built in Phase 3.
4. "Update `CLAUDE.md`" is listed as Phase 0 work, but the planner owns `CLAUDE.md`.
5. `preflight.sh` is "not in verify" yet must be green at every phase end. It runs as a background command.
6. "A decorator around `apply`" is impossible because `apply` is a free function. It became the `Applier` trait.
7. No invariant covered an accepted invalid submission, so I7 was extended.
8. I1 could not see a digest that every replica mis-reports alike, so I1 now recomputes it by PROTO §10.
9. A restarted participant could not sign in 0.1. PROTO §6.2 should say what happens on restart.
10. Print-only `Expect:` lines still need negative controls, so each got a real check.
11. The normaliser list leaves out batch heights. They are tokenised as timing.
12. Question 1's "record under Decisions" moved to the `golden.rs` table.
13. `mutants.sh --check` needs a non-empty list. It is seeded with two canon mutants from 0.1.
14. SPEC 6.8's "exits on the first class" is read as print everything, then name the first failing class.
15. The quick check has no baseline before the task that creates it. That task seeds `[sizes]` and `[quick]`.
16. `evidence.sh` would rewrite baselines on every run. It now does so only with `--write-baselines`.
17. `tour.sh` omits S5, which scene 4 needs. S5 was added.
18. `hw-cli` cannot import `hw-bench`. The key lookup lives in `hw-cli`.
19. "Name no company" conflicts with a measured CPU vendor. It is quoted as data.
20. SPEC gives no citation for detection-triggered algorithm switches. The guide row says `citation needed (owner)`.
21. Strict-mode bash in `scripts/` conflicts with a JSON parser. The Python helper lives beside the vectors.
22. Question 8's `## <version>` heading is not what Kūkulu reads. The changelog uses `## [x.y.z]`.

From REVIEW.md rounds 1 and 2:

- **SPEC 5's table is stale on two keys.** `sim.soak_seeds` is 10 (P2-14) and `bench.floor_ratio_ppm` is 250000 (P3-08).
- **The soak misses SPEC 5's time target.** The target is about two minutes, but the floor of 10 seeds takes about 446 s. Either the target or the floor should change.
- **The benchmark gate catches only collapses.** At 250000 ppm, a quick run at about 43 percent of baseline passes. Per-mode floors or a quieter quick run may be wanted.
- **P2-14's fault-rate rule contradicts itself.** 5000 also met the 90% rule, and 20000 was kept. The owner may want to confirm.
- **HANDOFF lists a divergence that does not exist.** It says `quantum_day.min_notice_ms` is stale in SPEC, but SPEC 0.2 section 5 already says 1000.
- **Known-gap candidates (clean-room guard).** None, because clean-room mode was off for this flight (`cleanroom: null`).

## Manual checks owed

Every phase replaced its manual checks with `./scripts/preflight.sh`. Each phase end recorded `Manual check: NOT VERIFIED (human)`.

- **Phase 0 to Phase 3:** none beyond a green preflight. Look for `preflight: PASS` in the phase-end log entries (P0-06, P1-20, P2-18, P3-14).
- **Phase 4:** `fresh-clone.sh --bench` at `e519f3e` passed in 1525 s, and CI run 46164363973 succeeded. Look for `preflight: PASS` on a fresh clone.
- **Owner:** cut the video from `out/tour/tour.json`.
- **Owner:** supply a citation for the "detection-triggered algorithm switches" row in `docs/guide/15-prior-art.md`. It currently reads `citation needed (owner)`.

## Review history

- **Round 1: CHANGES REQUESTED.** 3 findings, 3 fix tasks (sources: 2 review, 1 mutation, 0 blocked), not non-converging. The findings were:
  - the I7 excuse was too broad (P2-08 and P2-09);
  - there was no seed-named regression test for the P2-14 defect;
  - three tour-check rules had no failing fixture (P3-11).
- **Round 2: APPROVED.** 0 findings, 0 fix tasks. No finding recurred: none of the round 1 task ids reappears.
- **Notes-only approval:** round 2 carried a `## Notes` section. It said the following:
  - `kukulu_mutate` was not offered to the implementer, so the reviewer reran all five mutants.
  - A test sets `intent.kind = TreasuryCreate` that no longer matters.
  - Three round 1 notes are still advisory:
    - `recovery.sh` sets `HW_BATCH_INTERVAL_MS` in the script rather than in a `deploy/scenarios/*.env` file.
    - hw-sim never drops or duplicates registrations or delegations.
    - `Transcript::finish` can name an unnumbered first failure.

## Pipeline friction

- plan / doc-mismatch: Re-planning onto an existing CLAUDE.md: the skill limits merges to Constraints, Commands and Task protocols, but the earlier flight left its own task ids in those shared sections ("(from P0-02)", "Spike protocol (P0-03)") and they collide with the new flight's ids, and new crates cannot be added to the Module map, so they went into the 60-line flight notes. The skill should say whether stale task ids in shared sections may be rewritten and whether Module map rows are mergeable.
- review / tool-availability: Round 1 fix tasks prescribed kukulu_mutate in their Verification lines, but the implementer reported the tool was not offered to it, so it applied mutants by hand in throwaway worktrees outside the repo and left the R1-01 mutant unrun. The reviewer had to rerun all five planned mutants; the plan text and the implementer's tool set disagree.

## Suggested CLAUDE.md additions

- The `no-unsafe` constraint matches the word in string literals and comments, so test helpers must not list it as a keyword.
- GitHub runners run out of disk during the full preflight (debug and release builds plus images). The workflow frees preinstalled SDKs first.
- The guide checks (`crates/hw-cli/tests/guide.rs`) cover links and anchors (GitHub slug rules), glossary use, protocol citations, vocabulary both ways, sizes, the two worked examples, rule tests, the code map and flows.

## Advisory mutation survivors

None.

## Breaking call

Breaking: no. The newest CHANGELOG.md entry, `## [0.2.0]`, has no `### Breaking changes` section and says `Breaking: no`. Note: I agree. The two changed defaults (`sim.soak_seeds`, `bench.floor_ratio_ppm`) belong to keys this flight introduced. The new `hw` subcommands and flags are additive, and no protocol rule changed.
