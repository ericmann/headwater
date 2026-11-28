# Handoff

- Branch: `build/2026-11-27-2`; base commit `bd4a35ffb16c`; head at handoff: the commit after `7d0a108`.
- Tasks: 80 total, 80 done, 0 blocked, 0 skipped.
- Blocked or skipped tasks: none.

## Interpretation choices (this session, P4-18 to P4-22)

Earlier tasks' choices are in their `docs/PROGRESS.md` log entries.

- P4-18: bold run-in labels ending in a full stop are not glossary terms; plural bold terms match singular entries; glossary entry `max_sequencing_time` uses the code spelling; ECDSA, Ed25519, ML-DSA and SLH-DSA entries added; two bold spans in `08-quantum-day.md` un-bolded; guide index link label is "Paper map" so only page 14 says white paper.
- P4-19: the route reader moved to `crates/hw-cli/tests/routes_reader/mod.rs`, shared by `api_doc.rs` and `guide.rs`; a backticked `hw ...` span names every prefix path it resolves, words after a leaf command are arguments.
- P4-20: diagram kinds are checked on the page that carries them; no page needed fixing.
- P4-21: a commit no branch reaches is fetched by hash into the clone; the clone lives under `TMPDIR`.
- P4-22: the first CI dispatch failed (runner out of disk in the soak step); a "Free disk space" step was added to `.github/workflows/preflight.yml`; the second dispatch passed. Two of three dispatches used.

## Assumption config keys

Defaults are in `crates/hw-types/src/config.rs`; tuning tables are under `docs/tuning/`. Known divergence from SPEC section 5: `bench.floor_ratio_ppm` is 250000 (tuned, `docs/tuning/bench-floor.md`), `quantum_day.min_notice_ms` is 1000 and `sim.soak_seeds` is 10; the SPEC table is stale on these.

## Human checks

None required: every manual check is replaced by `./scripts/preflight.sh`. Phase 4 results: `fresh-clone.sh --bench` at `e519f3e` took 1525 s and ended `preflight: PASS`; CI run https://github.com/ericmann/headwater/actions/runs/46164363973 succeeded (first run 46162011974 failed on disk space). Manual check: NOT VERIFIED (human). The owner still cuts the video from `out/tour/tour.json`.

## Codebase notes

- The `no-unsafe` constraint matches the word in string literals and comments, so test helpers must not list it as a keyword.
- GitHub runners run out of disk during the full preflight (debug and release builds plus images); the workflow frees preinstalled SDKs first.
- Guide checks (`crates/hw-cli/tests/guide.rs`) cover links and anchors (GitHub slug rules), glossary use, protocol citations, vocabulary both ways, sizes, the two worked examples, rule tests, the code map and flows.

## For a reviewer

The guide cites `docs/protocol.md` and never states a rule it lacks; every fact shared with code is test-checked. `scripts/fresh-clone.sh` clones HEAD, so untracked files cannot make preflight pass.
