# Summary

Branch `build/2026-12-08`, base `22f2783` → head `8700e0f`, 175 commits, 2 reviews, final verdict APPROVED.

## What was built

**Phase 0, housekeeping and the independent pieces (P0-01 to P0-11).** The main branch was red before the flight started, because the amended protocol and scenario documents broke four tests and `hw-bench` read `/proc`, which macOS lacks. P0-01 fixed that and added self-checking interim lists. The workspace moved to 0.3.0 and got its changelog entry. `bless-transcripts.sh` now takes scenario ids, copies from an earlier run with `--from`, and refuses S1 to S12. Fixtures were taken from the `v0.2.0` tag: a batch log that must replay to its digest, and the 0.1 variant bytes. This phase also added the types for domains and reassignment, `Proposal.Renew`, and scenario S20 (accumulating authorization). The end-to-end benchmark now uses one load generator for every mode, and the `e2e.*` keys were re-baselined.

**Phase 1, the ledger (P1-01 to P1-15).** This phase added seven config keys, `reassigners` on every template, and the `Swap` template. It built domain links (PROTO §14.2) and `Unassign`, `Assign` and `Reclaim` (PROTO §15.1 to §15.3), with apply properties and a record-size check. Participants now share one keystore across domains and can relay a registration. `hw-sim` now runs several domains, with a model and oracle for links and reassignment, new workloads and faults, invariants I9 to I12 with sabotage tests, and multi-domain seeds in the soak. A mutation pass covered the 0.3 ledger code.

**Phase 2, the network (P2-01 to P2-22).** A participant runs one node per followed domain. The participant API gained domain selection, domain and link listings and the registration relay. A reassignment orchestrator keeps a journal and resumes after a restart, with routes and a pause switch. New `hw` commands: `domains`, `links`, `link`, `reassign`, `reclaim`, `reassignments`, `register --relay` and `governance quantum-day --domains`. The phase also added network scenario plumbing (topology, `NetEnv`, in-process and HTTP environments) and `deploy/compose.network.yaml` with three domains. New scenarios: S13 to S16, S18, S19, S21, and S17, which runs over compose only. `smoke.sh` and `recovery.sh` now cover the network.

**Phase 3, numbers and claims (P3-01 to P3-11).** New benchmarks cover reassignment sizes, reassignment round trips, domain scaling and accumulating authorization. Tuning covered `bench.reassign_count`, `reassign.wait_ms` and `limits.max_record_bytes`. The phase added an evidence run and baselines for the 0.3 keys, claims C-39 onward, and marked C-36 superseded. The storyboard's limits sentence was corrected, and the README and `docs/api.md` now describe the network.

**Phase 4, guide, figures and spike (P4-01 to P4-15).** The guide got a skeleton for 0.3, five new pages (17 to 21) and updates to its existing pages. The Daml-LF spike compiles the four templates to a DAR, and a Rust reader outside the workspace reads it; the findings are in `docs/spikes/daml-lf.md`. Six Mermaid figures come with a parse check, and `scripts/figures.sh` renders them as a new `figures` preflight step. P4-15 closed the flight: fresh-clone preflight PASS, and CI run 48203578135 concluded success.

## Decisions that shaped it

- (Plan) Phases follow SPEC 8. The seven config keys moved to P1-01, and the shared keystore and registration relay moved to P1-07, because the Phase 1 simulation needs them.
- (P0-01) The red main branch was fixed first, with interim lists `NOT_YET_BUILT` (`coverage.rs`) and `PENDING_GUIDE_SECTIONS` (`guide.rs`). Each has a self-check, and P2-19 and P4-01 delete them.
- (Plan) Protocol readings:
  - (a) The five conditions of §14.2 are numbered 1 to 5 in sentence order.
  - (b) Rule 12 of §6.1 uses the moved contract.
  - (c) The source authorizations in §15.2 step 6 are those of the `Submission` inside `evidence.entry.envelope`.
  - (d) In §15.3 step 3, S is the inner evidence domain, T is the outer, `t_u` is the inner entry's record time, and the contract id is the inner `Assign`'s.
  - (e) `DomainLink.active` is one byte, 0 or 1.
  - (f) The ordering algorithm is id 5.
- (Plan) `demo.sh` has no in-process mode, so the extra verify that SPEC 7 lists for the ledger crates is dropped.
- (Plan) Each sequencer generates its genesis and governance keys on first start. Peers fetch a genesis with `GET /v1/genesis`.
- (Plan) Registration relay: `hw party registration` exports the file and `hw register --relay` sends it. The stored envelope is relayed, so the root signs only once.
- (Plan) An `Assign` of an unknown template gets `E_UNKNOWN_TEMPLATE`, checked between steps 2 and 3 (labelled build-only in the guide, P4-03).
- (Plan) Runner limits are shortened only through `HW_*` keys, never by removing a step.
- (Plan) Every new participant route is under `/v1/`.
- (Plan) `Keystore` is a clonable shared handle, and `Domains` holds one `Participant` per domain. A 0.2 data directory is still read as it is, with no migration.
- (Plan) The orchestrator journal has the states `Started`, `Unassigned`, `Assigned`, `Refused`, `Reclaimed` and `Failed`. `HW_DEBUG_REASSIGN_PAUSE` exits with status 75, and S17 gets its restart from `restart: on-failure`.
- (Plan) `Scenario` gains a topology (`single`, `network`, `compose-only`). Network negative controls go through `NetTamper`.
- (Plan) S17 checks are a pure function over recorded observations. Its negative controls use a committed fixture, and its golden is blessed from a compose run.
- (Plan) `bless-transcripts.sh` takes `[--allow-legacy] [--from] [--root] [<id>...]`, and no task passes `--allow-legacy`.
- (Plan) Vocabulary protocol: a task that adds a code, route, key, tag or subcommand also mentions it in the guide.
- (Plan) Each simulated domain's clock starts a year after the previous one. The crash fault restarts nodes from disk, and the soak alternates single-domain and multi-domain runs.
- (Plan) `hw-bench thresholds --only <prefix>`. Existing keys are never rewritten as a side effect. Latency is measured on the wall clock, never as a difference of two domains' record times.
- (Plan) The CHANGELOG has `Breaking: yes` with a `### Breaking changes` subsection.
- (Plan) This host is macOS on Apple silicon. P0-01 adds a `sysctl` fallback for the machine description.
- (Plan) The domains are `coop`, `bank` and `main`. The plan also fixed `HW_NETWORK`, the guide lifelines, pages 17 to 21 and the new flow ids.
- (Plan) `hw governance quantum-day --domains` sits beside `hw quantum-day schedule`, which stays.
- (Plan) One new preflight row, `figures`, after `docs`.
- (Plan) Phase 4 has one wave of two streams, the guide and the Daml spike. Everything else ran serially.
- (Plan) The spike reader is its own Cargo project and uses `prost` with `protox`, so no `protoc` is needed.
- (Plan) No new file name, claim id, config key, DAR or package contains the working name. maxRounds was raised to 6 by the operator.
- (P0-05) The decoder bounds evidence nesting at 4 (`canon::MAX_NESTING`, `CanonError::TooDeep`) and adds `CanonError::BadBool`.
- (P0-09) `bench.sh` gives each end-to-end mode and the lane sweep a fresh ledger.
- (P1-05) Assign step 6 also refuses a classical `Static` lane, which only `bench.allow_classical_static` can create.
- (P1-05) The white paper is cited by its fixed title, "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed". Prose about the network says "federated".
- (P1-11) Delayed or re-signed network commands get a "delayed" fault record and are held only to at-most-once.
- (P1-13) The soak alternates single-domain and multi-domain runs by position, not by seed parity.
- (P4-02) "Federated" is defined once, on page 17. The flowchart shows the links `establish_links` records, and link condition 4 states the genesis threshold as the code has it.
- (P4-04) The S19 diagram has no flow marker.
- (P4-06) The by-hand compose commands on page 21 were not run in that task.
- (P4-08) The ranking of the new limitations on page 10 is a judgement call.
- (P4-09) Page 14 keeps its five sentences and adds a separate section for "federated". Canton is named only on page 15.
- (P4-10) The compiler tarball is pinned by version and SHA-256 inside a digest-pinned image. `Action` became `ProposedAction`/`IouTerms`, and `Renew` takes `newExpiresAt`.
- (P4-11) Per-choice expression kinds follow the package's own helper values. Library values are counted only in the closure.
- (P4-12) Facts read from upstream source are marked unverified. "Forms to implement" is the sum of the expression, update, pattern, builtin and literal forms.
- (P4-13) A missing figure fails only on a run without file arguments. A label is any visible text, and a word is a whitespace-separated token. The size test accepts only a narrow Mermaid subset.
- (P4-14) The PNG is re-rendered at whole-number scales until it is 2000 px wide. The image pin is read from `check-docs.sh`. The row is skipped by `--quick` and `--no-docker`. The participant edges in `network-topology.mmd` became arrows labelled "follows".
- (R1-01) Test-only change: no defect was found and `reassign/mod.rs` is unchanged. The test setups use restarts to get the replay and the double send.

## Assumptions still in play

- `reassign.wait_ms`: 5000. Tuned and kept (`docs/tuning/reassign-wait.md`).
- `bench.reassign_count`: 400. Tuned up from SPEC's 200 (`docs/tuning/reassign-count.md`), so SPEC 5 now disagrees.
- SPEC 6.11, "the compiler binary runs standalone without a JVM": this held for `damlc` 3.4.11.
- `limits.max_record_bytes` is not marked as an assumption. It was measured and stays 65536; the largest `Reclaim` is 15045 bytes.

## Spec issues

From PLAN.md:

1. Main was red before the flight. The amended `docs/protocol.md` and `docs/scenarios.md` broke four tests, and `/proc` is missing on macOS. P0-01 fixed both.
2. SPEC 6.2's new routes lack the `/v1/` prefix. It was added.
3. SPEC 7 says preflight gains "two rows" but names only one (`figures`). One row was added. Round 1 and round 2 reviews repeat this.
4. S17's negative control "against compose" cannot run under `cargo test`. It runs on committed observations instead.
5. `hw evidence verify --ordering-pk` already existed in 0.2, so P2-07 only adds the S15 test.
6. SPEC asks for `hw governance quantum-day --domains`. It was added, and 0.2's `hw quantum-day schedule` stays.
7. SPEC 8 puts the config keys in Phase 2, but they landed in P1-01. The keystore and relay moved to P1-07.
8. SPEC 7's in-process `demo.sh` verify was dropped, because no such mode exists.
9. The storyboard's no-cross-domain sentence became false in 0.3. P3-09 corrected that one sentence only.
10. The 0.2 baselines came from Linux x86, and this flight ran on macOS. The thresholds were re-baselined where needed.
11. SPEC 6.6's crash fault bypasses the orchestrator in the simulation. The orchestrator's own resume is covered elsewhere.
12. PROTO §14.2 gives `Inbound` and `active` no encoding of their own. Both are one byte each.
13. PROTO §15.3 step 3 does not say where S, T and `t_u` come from. See reading (d).
14. SPEC 6.1's "numbered steps" of §14.2 are a sentence in the protocol. They were numbered 1 to 5 in sentence order.
15. SPEC 6.4 asks for rule-named `Renew` tests, but PROTO §10 has no numbered rules. The tests are named `rule_10_renew_…`.

From the reviews (rounds 1 and 2):

- SPEC 6.10 requires `15-prior-art.md` to credit Canton, but CLAUDE.md's guide protocol and reviewer checklist forbid naming a production ledger. The checklist should state the exception.
- SPEC 6.3 says nothing about an assign rejected with a code other than `E_UNKNOWN_PARTY` or `E_QUANTUM_DAY`, for example `E_UNKNOWN_DOMAIN` after an unlink that is later reversed. The orchestrator never resends such an assign, and `retry_reassignment` refuses it, so the user must submit `Assign` by hand, as S21 does. This sits uneasily with SPEC 5's "It never abandons one".
- SPEC 5's default for `bench.reassign_count` is 200, but the code's default is now 400.
- Round 1 claimed CLAUDE.md "was never updated for 0.3". Round 2 corrected this: it was updated. Two stale lines remain (listed below under what the human owes).

Known-gap candidates: none. The final REVIEW.md has none.

## Manual checks owed

- Phase 0 to Phase 2: none; covered by `./scripts/preflight.sh`.
- Phase 3: the benchmark baselines come from more than one machine.
  - The `e2e.*` keys and the 0.3 keys of `docs/bench/thresholds.toml` come from an Apple M4 Max.
  - `[machine]` and the older keys still name the earlier AMD host, and claims C-21 to C-32 carry its values.
  - A slower host may fail the `e2e.*` floor.
  - `docs/bench/RESULTS.md`'s accumulating section says "Machine: unknown", while C-78 and C-79 name the M4 Max.
- Phase 4: read `docs/spikes/daml-lf.md`.
- Phase 4: before the white paper includes the figures, run `./scripts/figures.sh` and inspect `out/figures/`.

What else the human still owes:

- **Pull request 5.** Merge it after this flight lands. `NOTICE` and `docs/NOTICE.txt` keep the earlier title on this branch on purpose, and pull request 5 updates them. Then repeat `git grep -n -i -I contemporary`. It should find only the handoff and the flight's records.
- **Stale `CLAUDE.md` line: Principles.** The Principles still say "exactly the 25 codes of PROTO §6.3". The enum has 28.
- **Stale `CLAUDE.md` line: preflight steps.** The list of `preflight.sh` steps in the 0.2 notes lacks `figures`, which comes after `docs`.
- **Canton exception.** Decide whether the CLAUDE.md checklist should name the Canton exception for page 15.
- **Orchestrator no-resend gap.** Decide whether the orchestrator should resend assigns rejected with codes other than `E_UNKNOWN_PARTY` or `E_QUANTUM_DAY`, or whether SPEC should say it does not. Page 18 documents the current behaviour.
- **SPEC 5 table.** Update `bench.reassign_count` to 400.

## Review history

- Round 1: 1 finding (category 3, mutation-sourced), 1 fix task (R1-01; sources: review 0, mutation 1, blocked 0). CHANGES REQUESTED. Not non-converging.
- Round 2: 0 findings, 0 fix tasks. APPROVED. No finding recurred.

Round 2 approved with a `## Notes` section, so these were flagged but not queued as work:

- R1-01 applied its mutants by hand, because `kukulu_mutate` was not available to it. The reviewer re-ran all three mutants through the tool, and each was killed.
- `s19.rs:95` takes the `max` of two domains' clocks to pick one effective time. This is operational coordination (PROTO §16) and decides nothing.
- The white paper title is the fixed one wherever it appears. `NOTICE` and `docs/NOTICE.txt` wait for pull request 5.
- The HANDOFF interpretation choices were judged the most consistent readings.

## Pipeline friction

- implement, stall: The implement-guard Stop hook fires while a task is waiting on a long background command (a ~30 min evidence run the project says to wait for without polling). A subagent cannot end its turn and be re-invoked, so it has to block on the process with repeated `tail --pid` calls.
- implement, stall: The implement Stop hook returned the agent to the loop while the last task's required background runs were in flight, although the project protocol says to wait for the completion notice without polling; the guard does not know about running background commands.
- controller, stale-context: Subagents appear to get CLAUDE.md as it was when the session started, not the version the plan stage committed (ec3ac64): the round 1 reviewer reported CLAUDE.md as still the 0.2 file with no 0.3 notes or Vocabulary protocol, and both are on disk. docs/REVIEW.md carries that false spec issue.

These came up in HANDOFF.md but were not logged: `kukulu_mutate` was not available to the R1-01 implementer. Three phase-end pushes failed on the SSH agent (P0-11, P1-15, P3-11).

## Suggested CLAUDE.md additions

- Never run the whole workspace test by hand in the foreground, because it exceeds the time limit. Use `kukulu_verify`.
- The `honest-transcript` constraint also catches `&Outcome::Accepted` between two string literals on one line.
- Replaying the 0.2 fixture log uses `Config::default()`, so changing a default that feeds a rule breaks it.
- The benchmark key grammar lives in two places: `crates/hw-cli/src/benchkeys.rs` and `tour/check.rs`.
- The volumes of a profiled compose service are removed only by a `down` that names the profile. `recovery.sh` still leaves its two `*_transcripts` volumes behind.
- A test that commits must not use the host's commit signing; gpg failed one verify run.
- The pinned `mermaid-cli` draws an arrowhead on a plain `---` flowchart line, so page 17's diagrams render with arrows.
- The Claude Code safety check refuses a shell command containing `rm` on a bare variable path. Write `"${var:?}"` instead.
- `CLAUDE.md`'s list of preflight steps lacks `figures`, which comes after `docs`. Also update "25 codes" to 28.

## Advisory mutation survivors

None.

## Breaking call

Breaking: yes. The CHANGELOG's newest entry, `## [0.3.0]`, has a `### Breaking changes` section: the participant data directory gains one subdirectory per domain.
