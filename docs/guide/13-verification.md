# Verification

This page explains how the project knows that it works, layer by layer, and what no layer checks. It covers the test suites, the property tests, the provenance of the test vectors, the scenarios and their golden transcripts and negative controls, the simulation, mutation testing, the smoke and recovery runs over compose, the benchmark gates, the claims ledger and `scripts/preflight.sh`, which runs them all. It does not explain a protocol rule; the rules the tests check are in `docs/protocol.md`, cited as `PROTO §n`, and the rules of `PROTO §6.1`, `PROTO §4.2`, `PROTO §4.3` and `PROTO §9` are covered one by one in `05-submissions.md`, `04-identity-and-lanes.md` and `08-quantum-day.md`.

## The layers

```mermaid
flowchart TB
  rules["rule tests: one test per numbered rule"]
  props["property tests: apply never panics"]
  vec["vectors: published, with provenance"]
  scen["scenarios S1 to S26: assertions, goldens, negative controls"]
  sim["simulation: fourteen invariants, ten sabotaged ledgers"]
  mut["mutation testing of the pure crates"]
  comp["smoke and recovery over compose"]
  bench["benchmark gates"]
  claims["claims ledger"]
  guide["guide checks"]
  pre["preflight.sh"]
  rules --> pre
  props --> pre
  vec --> pre
  scen --> pre
  sim --> pre
  mut --> pre
  comp --> pre
  bench --> pre
  claims --> pre
  guide --> pre
```

Every layer is a test or a script that fails when the property is false. A check that cannot run, because it finds no scenarios, no seeds, no claims, no diagrams or no files, fails instead of passing.

## Rule tests

Every numbered rule of `PROTO §6.1`, `PROTO §4.2`, `PROTO §4.3` and `PROTO §9` has a test named after it: `rule_6_1_05_commitment_mismatch_leaves_lane_unchanged`, `rule_4_2_root_signature_must_verify`, `rule_9_threshold_of_distinct_valid_members` and so on. The tests are in `crates/hw-ledger/tests/` (`submission_link.rs`, `submission_window.rs`, `delegation.rs`, `quantum_day.rs`, `quantum_day_rules.rs`, `registration.rs`, `retirement.rs`, `algorithm.rs`). The test of a rule fails when the rule is removed from the code, which is checked by the mutation pass below, and `05-submissions.md` names one test for each of the twelve rules of `PROTO §6.1`. Tests live in the `tests/` directory of the crate, and none is skipped or ignored.

The network's rules are tested the same way, one test per step: `link_rule_1_wrong_domain` to `link_rule_5_nonce_reused` for `PROTO §14.2` (`links.rs`), and the `unassign_step_`, `assign_step_` and `reclaim_step_` tests for `PROTO §15` (`reassign_unassign.rs`, `reassign_assign.rs`, `reassign_reclaim.rs`), with tests that an input failing two adjacent steps gets the earlier code. `reassign_vectors.rs` checks the new hashes against known answers computed independently of the code under test, and `outcomes_are_unchanged_with_the_source_clock_shifted_by_a_year` checks that no clock crosses a domain. `18-reassignment.md` and `17-domains-and-links.md` name the tests step by step.

Two tests hold 0.3 to the earlier encoding. `crates/hw-ledger/tests/replay_0_2.rs` replays a batch log written by the 0.2 release to its committed digest (`batches_0_2_log_replays_to_its_committed_digest`), and `crates/hw-types/tests/appended_variants.rs` compares every 0.1 `Command` and `Envelope` variant with bytes committed from that release (`every_0_1_variant_encodes_to_its_v0_2_0_bytes`).

Other suites cover the encoding and the vocabulary (`crates/hw-types/tests/canon.rs`, `vocab.rs`, `config_defaults.rs`), the cryptographic wrappers and sizes (`crates/hw-crypto/tests/sizes.rs`, `registry.rs`, `lane_key.rs`, `hybrid_seal.rs`), the interpreter and templates (`crates/hw-ledger/tests/interpretation.rs`), batches, the Merkle tree and evidence (`batch.rs`, `merkle.rs`, `evidence.rs`), and the sequencer and participant (`crates/hw-sequencer/tests/`, `crates/hw-participant/tests/`).

Two further test files, and the files of bytes behind them, hold a version-1 domain to the bytes of the previous release. `crates/hw-ledger/tests/version_freeze.rs` checks that a version-1 `Genesis` keeps its bytes and domain id (`v1_genesis_keeps_its_bytes_and_domain_id`), that a `DomainLink` keeps its bytes, hash and peer id (`domain_link_keeps_its_bytes_hash_and_peer_id`) and that a `Sealed` still opens to its envelope (`sealed_keeps_its_bytes_and_opens_to_its_envelope`). `crates/hw-ledger/tests/replay_0_3.rs` replays a 0.3 batch log to its committed digests (`batches_0_3_log_replays_to_its_committed_digests`). These tests are not edited once written.

## Property tests

`crates/hw-ledger/tests/properties.rs` drives `hw_ledger::apply` with generated input, and asserts that it never panics on any bytes and that valid fixture envelopes are accepted in order. Rejections are values. Property tests never sign with SLH-DSA, which is too slow.

## Vectors and their provenance

The known-answer tests for ML-DSA and SLH-DSA are in `crates/hw-crypto/tests/mldsa_kat.rs`, `mldsa87_kat.rs` and `slhdsa_kat.rs`, those for P-384 signing and ECDH in `p384_lane.rs` and `seal2_kat.rs`, and those for ML-KEM-1024 and AES-256-GCM in `seal2_kat.rs`. `lane_key_p384.rs` checks the 48-byte lane key derivation against a second implementation written in the test. and the vectors are files under `crates/hw-crypto/tests/vectors/`. Each scheme directory has a `SOURCE.toml` entry per file: the `url` it came from, the `sha256` of the upstream file, the vector ids taken from it, and the `sha256` of the committed extract. `crates/hw-crypto/tests/vector_provenance.rs` checks that every file has an entry and matches its hash. `scripts/check-vectors.sh` downloads each `url`, checks its hash, re-extracts the listed ids and compares byte for byte, so a value that cannot be traced to its published source fails. It needs the network, so it is a script and not a test; `--offline` runs only the committed-hash half.

## Scenarios

Of the twenty-six scenarios of `docs/scenarios.md`, all run in process (`hw demo all --in-process`) and over compose (`scripts/demo.sh`), except S17, which runs over compose only. S1 to S12 and S20 use one domain, S13 to S19 and S21 the network of three, S22 to S25 one domain with a version-2 genesis, and S26 the network of three on mixed profiles (`deploy/compose.network.yaml` with `deploy/scenarios/S26.compose.yaml`). Each `Expect:` line of a scenario is one assertion with an id `S<n>-E<k>`, and these ids are what the guide cites.

- Coverage. `crates/hw-cli/tests/coverage.rs` checks that every `Expect:` line has an assertion, in order, that every assertion holds in a passing structured transcript, and that every assertion has a negative control.
- Negative controls. `crates/hw-cli/tests/negative_controls.rs` has a test `negative_s<n>_e<k>` for each assertion. It wraps the in-process environment in a `Tamper` decorator that alters the one value the assertion reads, and passes only if exactly that assertion fails. An assertion that cannot fail does not count.
- The network. S13 to S21 have 53 assertions between them. The controls of the network scenarios are in `crates/hw-cli/tests/negative_controls_net.rs`, behind a `NetTamper` decorator. S17 needs a process to die, so its assertions are a pure function over what a compose run observed, and its controls (`negative_s17_e1`, `negative_s17_e2`) alter a recording of those observations, `crates/hw-cli/tests/fixtures/S17.observations.json`.
- The 0.4 scenarios. S22 to S26 have 22 assertions between them, each with a negative control: S22 runs the first scenario on a `cnsa` domain, S23 shows that a domain accepts only what its genesis names, S24 runs a quantum day on `p384`, S25 retires `p256` while `p384` continues, and S26 links domains on different profiles and shows that a party cannot follow its contract to a domain that does not accept its root (`S26-E1` to `S26-E4`).
- Goldens. `docs/transcripts/<id>.txt` is the normalised transcript of each scenario, with record times, ids and measured durations replaced by tokens. `crates/hw-cli/tests/golden.rs` runs every scenario and compares. Only `scripts/bless-transcripts.sh` writes there, and the review reads its diff. The goldens of S1 to S21 are the regression test for 0.4: the script refuses to rewrite them, and S17's golden is compared with its compose run only.
- Honest output. Transcripts print what the ledger produced, and the `PASS` or `FAIL` verdict is computed from the assertions and nothing else. S12 passes by showing the attack succeed (`09-adversary.md`).

## The simulation

`hw-sim` runs the real ledger, sequencer and participants against a workload chosen by one `u64` seed, with injected faults, and checks its invariants after every batch or at the end. The definitions are in `docs/testing/simulation.md`:

| Invariant | What it says |
|---|---|
| I1 | Every participant reports the header's `state_digest` at the height it has replayed |
| I2 | No key and no index is accepted twice on a lane, and accepted indexes increase |
| I3 | Per issuer, the active `Iou` amounts equal issued minus redeemed, in an independent model |
| I4 | Every recorded outcome equals the outcome of a replay from genesis |
| I5 | After an effective quantum day no accepted entry is authorized by a classical lane |
| I6 | An entry's evidence bundle verifies, and a flipped bit does not |
| I7 | After the drain every command expected to succeed was accepted once, or a fault is recorded against it |
| I8 | No step panics |

With more than one domain, I1 to I8 hold on each and four more hold across them. The domains' test clocks start a year apart, so that code comparing two domains' record times would fail a seed.

| Invariant | What it says |
|---|---|
| I9 | A contract id is active on at most one domain |
| I10 | A target's decision on a reassignment never changes, and a source reactivates a contract only when that decision is `Refused` |
| I11 | Per issuer, `Iou` amounts in every store and every `outbound` entry not decided `Assigned` equal issued minus redeemed |
| I12 | After a domain's quantum day nothing it accepts was authorized classically, there or on the source of an assign, and an assign rejected with `E_QUANTUM_DAY` recorded `Refused` |

The faults are a dropped submission, a duplicate, a late delivery, a delayed batch feed, a participant restart and a sequencer restart. With several domains an assign can also be dropped, duplicated, delayed past an unlink, sent to the wrong domain, interrupted by a restart or overtaken by a quantum day. The model and the expected-outcome oracle are written from the protocol and never call the ledger; a constraint keeps them from naming it. Reproducibility is a rule: a run reads no clock and no system randomness, and a failing run prints its seed and the command that replays it.

Three sabotage tests in `crates/hw-sim/tests/sabotage.rs` prove the invariants can fail: `a_ledger_that_accepts_a_spent_key_is_caught`, `a_ledger_that_skips_a_revocation_is_caught` and `a_ledger_that_misreports_the_digest_is_caught`, with `the_canonical_ledger_passes_the_same_seeds` as the control. Three more break reassignment: `a_ledger_that_skips_assign_step_3_trips_i9`, `a_ledger_that_skips_assign_step_6_trips_i12` and `a_ledger_that_reclaims_on_any_rejection_trips_i10`. `crates/hw-sim/tests/fixed_seeds.rs` runs a fixed list of one-domain seeds and a second of multi-domain seeds (claim C-53), and `scripts/soak.sh` runs many more in a release build. 

The simulation also builds version-2 domains (`hw-sim run --genesis 2`), each with algorithm sets chosen by the seed, and adds sunset, reschedule, delegation and unaccepted-delegation steps. Two invariants hold there as well:

| Invariant | What it says |
|---|---|
| I13 | Nothing a domain accepts is authorized, rooted or attested under an algorithm its genesis does not list |
| I14 | After an algorithm's retirement no accepted entry is authorized on a lane of it, and every entry accepted before stays accepted on replay |

I5 is stated by retirement there: a domain's quantum day is effective when every classical algorithm it accepts is retired, and a sunset that leaves one in service is not a quantum day. Four sabotage tests cover these: `a_ledger_that_skips_e_algorithm_trips_i13`, `a_ledger_that_retires_all_on_a_sunset_trips_i7`, `a_ledger_that_ignores_retirement_trips_i14` and `a_ledger_that_changes_an_outcome_accepted_before_a_retirement_trips_i14_on_replay`. The targeted ones reach their invariant through the same checks a run makes, `check_batch` and `check_replay`. `fixed_seeds.rs` runs a third list of seeds at version 2 (`v2_seed_list_holds_every_invariant`, claim C-157), and `scripts/soak.sh` runs both genesis versions. What the simulation does not cover is listed in `docs/testing/simulation.md`: an honest ordering service only, no SLH-DSA roots, no HTTP layer, and a test clock; across domains it also bypasses the participant's reassignment orchestrator, which has its own tests, S17 and `scripts/recovery.sh`.

## Mutation testing

`scripts/mutants.sh` mutates the pure crates with `cargo-mutants` and runs their tests against each mutant. A mutant that survives means a rule that no test notices. `docs/testing/mutants.md` records the last pass, its scope, every survivor and the test that now kills it. `scripts/mutants.sh --check` re-runs only the mutants of that list and fails if one is no longer caught, and `preflight.sh --full` runs it. A full pass is too slow for a verify command. The 0.3 pass covered the new ledger and contract code (links, reassignment, `Swap`, `Renew` and the reassigners): every survivor is killed by a new test and none is equivalent. The 0.4 pass (`MUTANTS_SCOPE=algorithms`) covered the code 0.4 changed in the ledger and in the type crate, including all of `quantum_day.rs`, `identity.rs` and `links.rs`: of 123 mutants 99 were killed, 21 did not compile and 3 survived, each now killed by a new test.

## Smoke and recovery over compose

`scripts/smoke.sh` brings the compose stack up, issues and transfers an `Iou` with the host's `hw` binary against the published ports, and checks that the three participants end on the same non-empty state digest. `scripts/recovery.sh` restarts participant b and then the ordering service in the middle of a workload and checks that nothing was lost or doubled. On the network topology, `smoke.sh` checks which domains each participant follows, and `recovery.sh` finishes a reassignment across a restart of the participant and across a stopped target sequencer, with the assign accepted once. Both take the stack down on the way out, whatever the exit status.

## Benchmark gates

`scripts/bench.sh` writes `out/bench/results.json`, and `hw-bench check` compares a results file with `docs/bench/thresholds.toml`. The byte sizes in `[sizes]` must be equal exactly. A throughput measurement passes if it reaches `bench.floor_ratio_ppm` parts per million of its committed baseline. Timings are recorded and not gated. `preflight.sh --bench` runs the quick benchmark and the check. `crates/hw-bench/tests/check.rs` shows the check fails on a broken results file.

## The claims ledger

`docs/CLAIMS.md` has one row per claim the repository makes, each with an evidence column naming a test, a scenario assertion, a benchmark key or a ratio of two keys. `crates/hw-cli/tests/claims.rs` checks that each test exists by name in the source tree, that each assertion is registered, and that each benchmark key and number agrees with `docs/bench/thresholds.toml` to the significant figures stated. The README carries a claim id on every line that states a measured number (`crates/hw-cli/tests/readme.rs`), and the guide cites ids from the ledger and checks that they exist (`crates/hw-cli/tests/guide.rs`).

## The guide

`crates/hw-cli/tests/guide.rs` checks the pages of `docs/guide/` against the code and `docs/protocol.md`: every rejection code, algorithm identifier, domain-separation tag, configuration key with its default, route and command appears and none appears that the code lacks; byte sizes equal what `hw_crypto` reports; the worked examples are recomputed; every flow has a sequence diagram whose lifelines are the actors of `02-actors.md` and whose HTTP labels are routes of `docs/api.md`. A route also has to be in `docs/api.md`, which `crates/hw-cli/tests/api_doc.rs` checks against the routers. `scripts/check-docs.sh` renders every Mermaid block.

## `scripts/preflight.sh`

`preflight.sh` is the one verification entry point. It runs the steps below in order, stops at the first failure, prints one line per step, and ends with `preflight: PASS` or `preflight: FAIL <step>`. The hosted workflow runs it and nothing else.

| Step | What it runs | Skipped by |
|---|---|---|
| `typecheck` | `cargo check --workspace --all-targets --locked` | |
| `fmt` | `cargo fmt --all -- --check` | |
| `clippy` | `cargo clippy --workspace --all-targets --locked -- -D warnings` | |
| `headers` | `scripts/check-headers.sh` | |
| `deps` | `scripts/check-deps.sh` | |
| `test` | `cargo test --workspace --locked`, which includes every suite above | |
| `vectors` | `scripts/check-vectors.sh`, offline under `--quick` | |
| `docs` | `scripts/check-docs.sh`, with `npx` under `--no-docker` | `--quick` |
| `demo` | `scripts/demo.sh` for the scenarios named by `--scenarios`, default all | `--quick`, `--no-docker` |
| `smoke` | `scripts/smoke.sh` | `--quick`, `--no-docker` |
| `recovery` | `scripts/recovery.sh` | `--quick`, `--no-docker` |
| `soak` | `scripts/soak.sh` | `--quick` |
| `bench` | `scripts/bench.sh --quick` | `--quick`, `--no-docker`, no `--bench` |
| `bench-check` | `hw-bench check` on the quick results | the same |
| `tour` | `hw tour build` | the same, and a `--scenarios` list that lacks a scenario of the tour |
| `mutants` | `scripts/mutants.sh --check` | `--quick`, no `--full` |

`--quick` runs nothing after the vectors step. `--full` adds the mutation re-check. `--no-docker` skips every step that needs compose. `--bench` adds the three benchmark steps. `scripts/fresh-clone.sh` runs preflight in a fresh clone of `HEAD`, so that a file that exists only in the working tree cannot make it pass.

## What replaced each manual check

The first version of the project left eleven checks to a human. Each is now automated:

| Manual check | Automated replacement |
|---|---|
| Read the spike file on cryptographic crates | `spike_versions_match_cargo_lock` in `crates/hw-crypto/tests/repo_docs.rs` asserts every crate and version it names matches `Cargo.lock` |
| Compare printed sizes with `PROTO §3` | `protocol_section_3_table_matches_hw_crypto` in `crates/hw-crypto/tests/sizes.rs` parses the table and compares every size with what `hw_crypto` reports |
| Confirm vector provenance | `SOURCE.toml`, `crates/hw-crypto/tests/vector_provenance.rs` and `scripts/check-vectors.sh` |
| Read the transcripts of the early scenarios | Goldens, coverage and negative controls for every scenario |
| Bring compose up, issue and transfer an `Iou`, compare digests | `scripts/smoke.sh` |
| Read the S8 transcript: same contract id across the cutover, equal digests | The named assertions `S8-E4` and `S8-E5`, in the golden, each with a negative control |
| S10: the treasury party's lane uses stay at one | The named assertions of S10, with the same treatment |
| Run the benchmarks on the target machine and read the report | `hw-bench check`, run by `preflight.sh --bench` |
| Run every scenario from a fresh clone on a second machine | `scripts/fresh-clone.sh`, and the hosted runner, which is a second machine and a fresh clone |
| Read the README against `PROTO §13` | `readme_states_every_protocol_section_13_limitation` in `crates/hw-cli/tests/readme.rs` |
| Human check of the review-fix mutants | The mutation pass and `scripts/mutants.sh --check` |

## What none of this verifies

- That the protocol is secure. There is a security argument with stated assumptions and no formal proof (`10-limitations.md`). The tests show the code implements the rules; they cannot show the rules are enough.
- A dishonest ordering service. The simulation models an honest one, and S12 shows the one case in which a dishonest one wins within a domain. Nothing checks a peer domain against a dishonest operator's attestation, because the protocol does not (`PROTO §14.3`).
- The cryptographic libraries themselves. The vectors check that the wrapper agrees with published answers, not that the libraries are free of faults, and timing and other side channels are not examined.
- Performance on any production system. The measurements are from one machine, one ordering node and reference implementations, and a ratio between modes is the only thing to read from them.
- Scale and long-running behaviour: the largest workload is the soak run, and nothing here looks at a lane table of a million parties.
- That a guide page is clear. The checks compare its facts with the code and cannot judge its prose.
