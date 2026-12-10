# Headwater 0.4 review
Round: 1

Branch `build/2026-12-09`, base `c287a90282ab`, head `b794fc3` (plus two feedback commits). 50 tasks: 44 done, 3 blocked (P1-07, P2-12, P3-12), 3 skipped (P1-08, P1-09, P1-11).

## Verdict

CHANGES REQUESTED

`kukulu_verify` with no files is green: 29 of 29 constraints with no hits and no fixture failures; check, fmt, clippy, headers, deps and `cargo test --workspace --locked` all pass. Version 1 stays frozen. `replay_0_2.rs`, `replay_0_3.rs`, `version_freeze.rs` and `appended_variants.rs` were committed once and never edited. The S1 to S21 goldens and `NOTICE` are unchanged, and `.gitignore`, `.gitattributes` and `.github/` are untouched. The only `Applier` outside tests is `Canonical`. Even so, approval is blocked by three blocked tasks, one acceptance test that does not test anything, two weak tests and a changelog that misstates compatibility.

## Findings

### 1. Category 3: P2-07 is marked done, but its per-domain settings and two of its acceptance tests were never built

- `crates/hw-crypto/tests/repo_docs.rs:322`: `domain_settings_match_their_compose_override` counts the `*.compose.yaml` files, prints the count and asserts nothing. It passes with zero files, so it breaks the "a check that cannot run fails" principle. It compares no `DOMAIN_SETTINGS` with any compose override.
- `crates/hw-cli/tests/net_inproc.rs`: `domain_settings_apply_to_their_domain_only` does not exist. `NetInProcEnv` (`crates/hw-cli/src/demo/net_inproc.rs`) has no `DOMAIN_SETTINGS` mechanism. `NetEnv::domain_genesis` is the version-1 default, and `NetHttpEnv::genesis` (`crates/hw-cli/src/demo/net_http_env.rs:196`) never asks `/v1/genesis2`. The P2-07 log says "NOT done" and the task was still checked off.
- What breaks: S26 cannot be built. This is the real cause of P2-12's block, and a compose override can drift from its in-process twin without any test noticing.
- Fix: this work goes into P2-12, which is unblocked below with these files and tests added. The repo_docs test must parse each override, compare it with the scenario's `DOMAIN_SETTINGS`, and fail when it compares nothing.

### 2. Category 3: no known-answer test signs with ML-DSA-87 (SPEC 6.2, principle 28)

- `crates/hw-crypto/tests/mldsa87_kat.rs:44-60`: `mldsa87_siggen_vectors` only verifies the published signatures. SPEC 6.2 requires known-answer tests for ML-DSA-87 "key generation, signing and verification", so signing has none. The P0-08 interpretation says clippy `-D warnings` forbids the deprecated expanded-key constructor. That is not so: a local `#[allow(deprecated)]` on the test function is allowed and fails no lint.
- Fix: in the test, build the crate's ML-DSA-87 signing key from the vector's expanded `sk` under `#[allow(deprecated)]`. Sign `msg` deterministically with the empty context and assert byte equality with `sig` for every case. Keep the verification checks.
- Task: R1 (P0-08).

### 3. Category 3: the API test of `root_alg` cannot tell a requested root from the default

- `crates/hw-participant/tests/api.rs:972-987`: `create_party_takes_an_optional_root_alg` asks for `ml-dsa-65`, which is the rig's default `algs.root`. If the handler dropped `root_alg`, the party would still have root `ml-dsa-65` and the test would pass.
- The mutant that drops it (`create_party_with(&label, root_alg.and(None))` in `crates/hw-participant/src/api.rs`) timed out under `kukulu_mutate` on this host, so it is inconclusive. Reading the test shows it would survive the workspace suite. Only the compose S23 run reaches this path.
- Fix: also request `slh-dsa-sha2-128s` (row 0, accepted on a version-1 domain; one SLH-DSA signature) and assert that the party's `root_alg` is 0. Keep the default case and assert that it gives 1.
- Task: R1 (P2-04).

### 4. Category 5: `CHANGELOG.md` claims 0.3 compatibility that the build does not keep (SPEC 2, SPEC 6.6)

- `CHANGELOG.md` `## [0.4.0]` says `Breaking: no` and "every 0.1 to 0.3 record, rule and rejection code unchanged". On a version-1 genesis these outcomes changed:
  - a registration whose `root_alg` names no accepted root row was `E_MALFORMED` in 0.3 and is now `E_ALGORITHM` (`crates/hw-ledger/src/identity.rs:27-32`);
  - a delegation whose `alg` is unknown, or not of its kind, was `E_MALFORMED` and is now `E_ALGORITHM` (`identity.rs:57-59`);
  - a classical `Static` lane without `bench.allow_classical_static` changed the same way.
- `verify_and_replay_with` compares each recorded outcome (`crates/hw-ledger/src/batch.rs:196`). Both the sequencer restart (`crates/hw-sequencer/src/core.rs:374`) and the participant (`crates/hw-participant/src/node.rs:266`) replay through it. So a 0.3 batch log holding one such rejected entry no longer replays on 0.4 binaries, and that sequencer refuses to restart.
- By SPEC 6.6's own rule, that makes the release `Breaking: yes`, with the reason. The code follows PROTO §4 and SPEC 6.3, so the code stays as it is. The conflict is listed under Spec issues.
- Fix:
  - in `## [0.4.0]`, set `Breaking: yes`;
  - add `### Breaking changes`, naming the `E_MALFORMED` to `E_ALGORITHM` change on version-1 domains and its replay effect;
  - delete the "rejection code unchanged" clause;
  - add a `repo_docs.rs` test for this.
- Task: R1.

### 5. Category 7: the three blocked tasks, with their skipped dependents

- **P1-07** (and P1-08, P1-09, P1-11): the blocker was real when it was hit, because P2-04 had not landed. It has landed now. `Sequencer::with_domain` and `restore_domain` hold a `DomainGenesis`. `Participant::open` and `open_with_applier` read `DomainParams` through `SequencerLink::genesis_versioned`, and the in-memory link answers the real version. Unblocked as written. SPEC 6.4 (I13, I14, I5 restated, the three sabotage tests) is otherwise unmet.
- **P2-12**: the blocker was real, and its cause is finding 1. Unblocked with the missing network-environment files and tests added, plus the S26 claim that `claims.rs::every_0_4_scenario_has_a_claim` will require once S26 is registered.
- **P3-12**: the blocker was real. The stream protocol kept the task out of `crates/hw-cli/tests/check_docs_script.rs`, whose `FIGURES` list pins the figure names. Unblocked with that file added. The wave is merged, so the stream restriction no longer applies.

### 6. Category 5: the prose that says "not built" must change once the blocked tasks land

These places describe the missing pieces as not built:

- the S26 claim and an I13/I14 claim (SPEC 6.6; P3-07 left both out);
- `docs/guide/13-verification.md:91` ("The simulation builds version-1 domains only …");
- the S26 and "18 assertions" wording on pages 22, 10, 02 and 21, and page 11's "no `deploy/scenarios/<id>.compose.yaml` exists";
- `guide.rs` accepts scenario ids only up to S25;
- the "not built" bullets in `CHANGELOG.md` `## [0.4.0]`.

Fix: one R1 task after P1-09, P2-12 and P3-12.

## Mutation sampling

| File | Mutant | Result |
|---|---|---|
| `crates/hw-crypto/src/ecdsa_p384.rs` | delete the high-S rejection in `verify` | killed by `p384_verify_rejects_high_s`; the confirm re-run timed out, so the tool says "inconclusive", but the failure tail names the expected test |
| `crates/hw-ledger/src/reassign.rs` | drop D2's `on_retired_lane` from the step-6 gate | timed out (the tool reported it as killed; I count it as inconclusive). P1-10's on-disk cargo-mutants outcomes (`out/mutants/mutants.out/caught.txt`) list `lane_retired -> false/true`, every `||`/`&&` swap of the gate, `retired_at`, `quantum_day_effective`, `v2_affected`, `delegation_alg_ok` and the link-row predicates as caught; its only 3 survivors (`genesis.rs`) were killed by tests that exist |
| `crates/hw-bench/src/check.rs` | never report a missing profile | killed by `check_names_the_missing_profile` |
| `crates/hw-cli/src/commands.rs` | `ordering_row` ignores the key length | killed by `evidence_verify_infers_ml_dsa_87_from_the_key_length` and `evidence_verify_rejects_a_key_of_unknown_length` |
| `crates/hw-sequencer/src/core.rs` | drop the `Sealed2` `alg` check | killed by `sealed2_with_another_alg_is_refused_before_ordering` (`Malformed` instead of `Algorithm`) |
| `crates/hw-participant/src/api.rs` | ignore the requested `root_alg` | timed out, inconclusive; finding 3 by reading |

On this host, `cargo test --workspace` with a filter took 58 minutes after `hw-ledger` was rebuilt (14% CPU, mostly system time spent starting about 150 freshly linked test binaries). That rules out mutants in `hw-types` and `hw-ledger` within the 40-minute cap. For those two crates I relied on P1-10's cargo-mutants pass, whose per-mutant outcomes I read on disk.

## Spec issues

1. **SPEC 2 against SPEC 6.3 and PROTO §4.** SPEC 2 says a version-1 genesis behaves exactly as in 0.3 and that 0.3 logs replay. SPEC 6.3 and PROTO §4 make every unlisted algorithm `E_ALGORITHM`, including the 0.4 identifiers on a version-1 genesis, which 0.3 answered `E_MALFORMED`. Because replay compares outcomes, a 0.3 log holding such an entry diverges. The build follows SPEC 6.3 and PROTO; the owner either accepts `Breaking: yes` (finding 4) or amends PROTO §4 for version 1.
2. **D2** (PLAN spec issue 6): §15.2 step 6 also refuses an `Assign` authorized on a retired algorithm's lane. Implemented as written; owner's decision.
3. **PROTO §9 on version 1** (PLAN spec issue 4): a version-1 quantum-day record naming one algorithm stays `E_MALFORMED`, as in 0.3; PROTO §9 does not say so.
4. PLAN spec issues 1, 2, 3, 5 and 7 to 15 stand as the planner wrote them; I found nothing that contradicts them.

## Manual checks still owed

Nothing. HANDOFF.md says every task logs `Manual check: none; covered by ./scripts/preflight.sh`. What stays human by SPEC 10.5: the merge, the tag and the release, publishing the explainer site (`gh workflow run walkthrough.yml --ref main`), the paper's own text, and the owner's decision under D2.

## Notes

- Principle 27, borderline:
  - `crates/hw-ledger/src/build.rs:316` and `crates/hw-bench/src/primitives.rs:203` compute an ephemeral seed as `seed_len().saturating_sub(64)`, which writes hw-crypto's ML-KEM seed layout outside `hw-crypto`.
  - `build.rs:303` sizes the version-1 classical key as `[u8; 32]`, but the frozen `Seal` trait forces that one.
  - A `Seal2::eph_seed_len()` accessor would remove the first two.
- `crates/hw-participant/src/api.rs` (`algorithm_facts`) computes `"retired": *t <= at` instead of calling `hw_ledger::quantum_day::retired_at`. It only feeds the status display, not a validity decision, but it repeats a rule.
- `hw-adversary`'s forge still re-attests only under the version-1 ordering row (P2-04 log). No scenario runs the adversary on a version-2 domain.
- On this host, the workspace suite and any targeted mutant outside the leaf crates are near or past the 40-minute command cap. The handoff already recommends raising `timeoutMs` in `docs/kukulu.json`, and a per-package targeted mutation command would help.
