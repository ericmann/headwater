# Headwater

A proof-of-concept ledger: post-quantum root keys, single-use classical keys behind hash commitments, validity decided by attested record time. `docs/SPEC.md` says how to build it, `docs/protocol.md` (PROTO) is the normative protocol, `docs/scenarios.md` lists scenarios S1 to S26.

## Principles

- [ ] Cryptography lives in `crates/hw-crypto/` only; every other crate reaches a scheme through its traits and registry.
- [ ] The ledger crates (`hw-types`, `hw-ledger`, `hw-contracts`) are pure: time is a `u64` argument, randomness is bytes from the caller.
- [ ] Deterministic iteration: `BTreeMap`/`BTreeSet` in the pure crates.
- [ ] No `unsafe`; every crate root has `#![forbid(unsafe_code)]`.
- [ ] One encoder for hashed or signed bytes: `hw_types::canon`. JSON only at the HTTP and CLI boundary.
- [ ] Every tunable is a `Config` key; SPEC section 5 numbers appear only in `crates/hw-types/src/config.rs`.
- [ ] Rejections are values: `hw_ledger::apply` never panics on any input.
- [ ] The `Reject` enum is closed: exactly the codes of PROTO §6.3, printed exactly (28 in 0.3; 29 once the task that adds `E_ALGORITHM` lands, and only that task edits the pinning test).
- [ ] Dependency direction: `hw-types` ← `hw-crypto`, `hw-contracts` ← `hw-ledger` ← binaries.
- [ ] Every numbered rule in PROTO §6.1, §4.2, §4.3 and §9 has a test named after it (`rule_6_1_05_…`, `rule_4_2_…`, `rule_9_…`) that fails if the rule is deleted.
- [ ] Every `.rs` file starts with `// SPDX-License-Identifier: Apache-2.0`; `NOTICE` is never edited by a task (the owner changed it once, after 0.3, for the paper's final title).
- [ ] Honest output: transcripts print what the ledger produced; verdicts come from assertions only.
- [ ] No skipped tests. A test that cannot run is fixed or deleted.
- [ ] Tests are written in the same task as the code, in `tests/` directories (no inline `#[cfg(test)]` modules holding tunable literals).

## Commands

- typecheck: `cargo check --workspace --all-targets --locked`
- lint: `cargo fmt --all -- --check`
- lint: `cargo clippy --workspace --all-targets --locked -- -D warnings`
- lint: `./scripts/check-headers.sh` and `./scripts/check-deps.sh`
- test: `cargo test --workspace --locked`
- one filter: `bash -c 'f=$(mktemp); cargo test --workspace --locked -- <filter> >"$f" 2>&1; s=$?; cat "$f"; [ "$s" -eq 0 ] && grep -Eq "test result: ok\. [1-9]" "$f"'` (cargo exits zero when a filter matches nothing; no `tee`, no pipe)
- build: `docker compose -f deploy/compose.yaml build`
- scenarios over compose: `./scripts/demo.sh <ids|all>` (extra verify when `deploy/`, `scripts/`, `crates/hw-sequencer/`, `crates/hw-participant/`, `crates/hw-cli/` or `crates/hw-adversary/` is touched; exclusive, up to 60 minutes; each scenario on the topology `hw demo --list` names: `deploy/compose.yaml`, `deploy/compose.network.yaml` or `deploy/compose.cnsa.yaml`, plus `deploy/scenarios/<id>.compose.yaml` when it exists, one at a time)
- scenarios in process: `cargo run -p hw-cli --bin hw -- demo all --in-process`
- bench: `./scripts/bench.sh` (about ten minutes, never a verify command); `./scripts/bench.sh --quick`, then `hw-bench check` on its result (extra verify for `crates/hw-bench/`)
- restart and smoke over compose: `./scripts/smoke.sh`, `./scripts/recovery.sh` (extra verify, exclusive, for `deploy/`, `crates/hw-sequencer/`, `crates/hw-participant/`)
- simulation: `./scripts/soak.sh` (extra verify for `crates/hw-sim/`); one seed: `cargo run --release -p hw-sim --bin hw-sim -- run --seed <n> [--domains <n>]`
- goldens: `./scripts/bless-transcripts.sh [--from <dir>] [<id>...]` (S1 to S12 are refused, and from 0.4 S13 to S21 too; `--allow-legacy` is never passed)
- figures: `./scripts/figures.sh` renders `docs/figures/*.mmd` to `out/figures/` (extra verify for `docs/figures/` and `scripts/figures.sh` once it exists)
- everything: `./scripts/preflight.sh [--quick] [--full] [--no-docker] [--scenarios "<ids>"] [--bench]` (never a verify command; last line `preflight: PASS` or `preflight: FAIL <step>`); `./scripts/fresh-clone.sh` runs it in a clone of `HEAD`
- never a verify command: `./scripts/check-vectors.sh` (network; `--offline` also runs as a test), `./scripts/check-docs.sh` (network), `./scripts/mutants.sh`, `./scripts/evidence.sh`, `./scripts/tour.sh`, `./scripts/bless-transcripts.sh`, anything under `spikes/` (outside the workspace)

## Module map

| Path | Holds | May import |
|---|---|---|
| `crates/hw-types/` | `canon`, `ids`, `alg` (`AlgId`), `tags`, `hexfmt`, `hash` (`HashFn` trait), `reject` (`Reject`, `Outcome`), `records`, `batch`, `genesis`, `contract`, `config` | no workspace crate |
| `crates/hw-crypto/` | `hash` (`h`, `Sha3Hasher`), `traits` (`RootScheme`, `LaneScheme`, `Attestor`, `Seal`, `KeyPair`), `mldsa`, `slhdsa`, `ecdsa_lane`, `eddsa_lane`, `lane_key`, `hybrid_seal`, `falcon`, `registry`, `random` | `hw-types` |
| `crates/hw-contracts/` | `template` (`Template`, `Choice`), `registry`, `interpreter`, `iou`, `treasury`, `proposal` | `hw-types` |
| `crates/hw-ledger/` | `state`, `hashes`, `digest`, `build` (client-side signing), `apply`, `identity`, `submission`, `interpret`, `quantum_day`, `merkle`, `evidence`, `batch` | `hw-types`, `hw-crypto`, `hw-contracts` |
| `crates/hw-sequencer/` | lib + bin: `clock`, `core` (`Sequencer`), `log`, `boot` (`load_config`, shared by all binaries), `http` | all |
| `crates/hw-participant/` | lib + bin: `keystore`, `link` (`SequencerLink`), `node` (`Participant`), `lanes`, `escrow`, `debug`, `api`, `http_link` | all |
| `crates/hw-cli/` | bin `hw`: `client` (`ParticipantApi`), `commands`, `governance`, `multiparty`, `envnames`, `demo/` (`transcript`, `env`, `inproc`, `http_env`, `s01`…`s12`) | all |
| `crates/hw-adversary/` | lib + bin: `escrow`, `observe`, `forge`, `tap`, `frontrun`, `api` | all except the participant |
| `crates/hw-bench/` | bin: `sweeps`, `model`, `machine`, `sizes`, `primitives`, `inprocess`, `arithmetic`, `e2e`, `report` | all |
| `scripts/` | `check-headers.sh`, `check-deps.sh`, `demo.sh`, `bench.sh` | |
| `deploy/` | `Dockerfile`, `compose.yaml`, `compose.bench.yaml`, `scenarios/<id>.env` | |
| `out/` | git-ignored transcripts and raw benchmark output | |

Fixed names: algorithm ids are the 0-based rows of PROTO §3 (0 slh-dsa-sha2-128s, 1 ml-dsa-65, 2 p256, 3 ed25519, 4 ml-dsa-44, 5 ordering, 6 governance, 7 seal, 8 fn-dsa-512; 0.4 adds 9 to 15, listed in the 0.4 notes). Hash inputs are the listed fields `canon`-encoded in order (fixed arrays raw, `bytes`/`string` length-prefixed); signatures sign the 32-byte `H` output. `Outcome::to_u8` is 0 for `Accepted`, else `Reject::index()` (1 to the number of codes, in PROTO §6.3 order). Environment names: `HW_<KEY>` with dots as underscores (`batch.interval_ms` → `HW_BATCH_INTERVAL_MS`); empty values are ignored.

## Constraints

Checked by `docs/kukulu.json` `constraints` (ids in brackets). The patterns are line-based and also match comments, doc comments, string literals and test files.

- No line outside `crates/hw-crypto/` matches `\b(ml_dsa|slh_dsa|ml_kem|p256|p384|ecdsa|elliptic_curve|aes_gcm|ed25519_dalek|x25519_dalek|fn_dsa|sha3|sha2|chacha20poly1305)::`; `crates/hw-bench/` may name `fn_dsa` only. [crypto-crates-only-in-hw-crypto, bench-names-only-fn-dsa]
- Under `crates/`, outside `crates/hw-crypto/`, `crates/hw-types/src/alg.rs`, `config.rs`, `crates/hw-bench/`, `crates/hw-cli/src/benchkeys.rs`, `crates/hw-cli/src/demo/`, `crates/hw-participant/examples/` and `tests/` directories, no line matches `p[-_]?(256|384)|ed[-_]?25519|ml[-_]?dsa|slh[-_]?dsa|ml[-_]?kem|x[-_]?25519` (case-insensitive; comments count). Code asks `AlgId::by_role`, `alg::V1_*`, `DomainParams` and `hw_crypto::registry`. Active from P1-01. [no-algorithm-names-outside-table]
- No file says "CNSA compliant" or "CNSA 2.0 compliant" (README, changelog, guide, claims, API, bench, figures, testing, tuning, spikes, `walkthrough/`, `crates/`, `deploy/`, `scripts/`). [no-cnsa-compliance-claim]
- `walkthrough/` holds neither "contemporary" nor the retired title "Post-Quantum Financial Ledgers". [walkthrough-no-retired-title]
- Under `crates/hw-types/`, `crates/hw-ledger/`, `crates/hw-contracts/` no line matches `SystemTime|Instant::|std::time::|rand::|thread_rng|OsRng|getrandom|std::env|std::fs|std::net|tokio`. [ledger-purity]
- Under the same three crates no line matches `\bHash(Map|Set)\b`. [no-hash-collections]
- No line under `crates/` matches `\bunsafe\b`. [no-unsafe]
- No line under `crates/hw-ledger/`, `crates/hw-contracts/`, `crates/hw-crypto/` matches `serde_json::|bincode::|postcard::`. [one-encoder]
- No line under `crates/hw-cli/src/demo/` outside `transcript.rs` matches `"[^"]*(PASS|FAIL|Accepted|E_[A-Z_]+)`. [honest-transcript]
- No line under `crates/` matches `#\[ignore`. [no-ignored-tests]
- No SPEC section 5 tunable is bound to a numeric literal outside `crates/hw-types/src/config.rs`, `tests/` directories, `crates/hw-participant/examples/` and `crates/hw-bench/src/sweeps.rs`. [no-hardcoded-tunables] The pattern sees only `name = 5` and `name: 5` shapes; the rest of SPEC 3.6 (any duration, size limit, count or threshold literal) the reviewer checks by reading.
- Under `crates/hw-sequencer/` only `src/clock.rs` names `SystemTime`, `Instant::now` or `UNIX_EPOCH`. [sequencer-clock-only-in-clock-rs]
- Nothing under `crates/hw-adversary/` names `hw_participant`, `hw-participant` or `keystore`. [adversary-no-keystore]
- `HW_DEBUG_QUEUE` is set to `1` only in `deploy/scenarios/S12.env`. [debug-queue-only-in-s12]
- No `Duration` is built from a numeric literal under `crates/` outside `config.rs`, `tests/` directories, `crates/hw-participant/examples/` and `crates/hw-bench/src/sweeps.rs`. [no-literal-durations]
- No test file names a URL beyond loopback, the compose service names or `example.invalid`. [no-network-in-tests]
- Under `crates/hw-sim/src/` no line matches `SystemTime|Instant::|thread_rng|OsRng|getrandom|os_random|SystemClock`. [sim-reproducible]
- `crates/hw-sim/src/model.rs` and `oracle.rs` name neither `hw_ledger` nor `hw_contracts::interpreter`. [sim-model-independent-of-ledger]
- `with_applier`, `restore_with_applier`, `build_batch_with`, `verify_and_replay_with` and `open_with_applier` are named only in `crates/hw-ledger/src/batch.rs` and `lib.rs`, `crates/hw-sequencer/src/core.rs`, `crates/hw-participant/src/node.rs`, those three crates' tests and `crates/hw-sim/`. [applier-hook-only-in-sim]
- In `docs/video/storyboard.toml` every `narration` is one single-line string with no digit. [no-digits-in-narration, narration-on-one-line]
- No workflow under `.github/workflows/` has a trigger other than `workflow_dispatch`. [workflow-no-automatic-trigger]
- Nothing under `crates/` or `scripts/` except `scripts/bless-transcripts.sh` writes, copies or moves a file into `docs/transcripts`. [goldens-written-only-by-bless]
- No heading under `docs/guide/`, `docs/video/`, `docs/testing/`, `docs/figures/`, `docs/CLAIMS.md`, `docs/api.md`, `docs/spikes/` or `docs/bench/e2e-parity.md` contains the working name. [working-name-not-in-new-headings]
- `HW_DEBUG_REASSIGN_PAUSE` is set to `1` only in `deploy/scenarios/S17.env` (`recovery.sh` reads that file). [reassign-pause-only-in-s17]
- `--allow-legacy` appears only in `scripts/bless-transcripts.sh` and `crates/hw-cli/tests/bless_script.rs`. [no-allow-legacy-flag]
- No `Cargo.toml`, crate, compose file, script or workflow refers to `spikes/` (`docs/spikes/` is fine). [spikes-outside-workspace]
- No `static` under any `crates/*/src/` holds a domain id, a sequencer URL, a ledger state, a genesis or a node. [domain-not-a-global]

Checked by scripts and tests, not by a line pattern:

- Every `.rs` under `crates/` starts with the SPDX line (`./scripts/check-headers.sh`).
- Dependency direction and "no cryptographic crate in any `Cargo.toml` outside `crates/hw-crypto/`" (`./scripts/check-deps.sh`, `crates/hw-crypto/tests/dep_direction.rs`); every crate root has `#![forbid(unsafe_code)]` (same test).
- Every SPEC section 5 key exists in `Config` with its default (`crates/hw-types/tests/config_defaults.rs`).
- `Reject` strings equal PROTO §6.3 (`crates/hw-types/tests/vocab.rs`); `apply` never panics (`crates/hw-ledger/tests/properties.rs`).
- Every `scripts/*.sh` starts with `set -euo pipefail`, is executable, fails when it finds nothing to check, and has an exit-contract test against a broken fixture (`crates/hw-crypto/tests/repo_scripts.rs`, `crates/hw-cli/tests/*_script.rs`).
- Every vector file has a `SOURCE.toml` entry and matches its SHA-256 (`crates/hw-crypto/tests/vector_provenance.rs`; `./scripts/check-vectors.sh` re-fetches and re-extracts).
- Every `Expect:` line of `docs/scenarios.md` has an assertion id, a negative control and a golden transcript line (`crates/hw-cli/tests/coverage.rs`, `negative_controls.rs`, `golden.rs`).
- Every claim's evidence exists, and every number in `README.md` carries a claim id (`crates/hw-cli/tests/claims.rs`, `readme.rs`). The guide agrees with the code (`crates/hw-cli/tests/guide.rs`); every Mermaid block parses (`./scripts/check-docs.sh`).
- The workflow's only check is `./scripts/preflight.sh` (`crates/hw-crypto/tests/repo_docs.rs`).

Reviewer checks by reading (structural, no pattern possible):

- `hw_ledger::apply` is the only place a validity decision is made; the sequencer and participant call it and re-implement no rule.
- Only the participant holds lane seeds and root keys; the adversary gets keys only from the escrow file, and only for public keys it has observed.
- Each rule of PROTO §6.1, §4.2, §4.3, §9 has a test named after it that fails when the rule is removed.
- `NOTICE` is byte-identical to `docs/NOTICE.txt`; no task edits either.
- No hand-written cryptographic primitive anywhere.
- The `PASS`/`FAIL` verdict is computed from the scenario's expectations and nothing else.
- Every binary runs the canonical ledger: no `Applier` other than `hw_ledger::Canonical` exists outside test code.
- No test opens a connection beyond loopback, and a check that cannot run fails instead of passing.
- A file under `docs/transcripts/` changes only through `./scripts/bless-transcripts.sh`, with the reason in the commit body.
- S12 passes by showing the attack succeed: no task changes that scenario, its verdict line or the ordering model.
- The README, the guide, the claims ledger and the narration name no network, company or production ledger (the one exception is the prior-art credit to Canton on `docs/guide/15-prior-art.md`, required by 0.3 SPEC 6.10), cite nothing invented, claim no CPU saving and no novelty for the parts, and state no rule `docs/protocol.md` does not.
- The working name is in no file name, claim id, config key or `tour.json` key added after 0.1.
- No code compares, subtracts or orders record times of two domains; under `crates/hw-ledger/src/` a foreign record time is used only as bytes inside `reassignment_id` (tested by shifting a source clock by a year).
- `Assign` and `Reclaim` verify their evidence inside `apply` with `hw_ledger::evidence::verify_evidence`; nothing trusts a participant's check.
- Ledger state, lanes, keystore lanes, batch logs and HTTP clients are keyed by `domain_id`; the 0.2 single-domain entry points are thin wrappers.
- S21 passes by showing the contract stuck in transit: no task makes that limitation go away. S26 passes by showing a root that cannot follow its party: no task makes that go away either.
- The version-freeze tests (`crates/hw-ledger/tests/version_freeze.rs`, `replay_0_2.rs`, `replay_0_3.rs`, `crates/hw-types/tests/appended_variants.rs`) are not edited after the task that adds them (check with `git log` on each file).
- No literal 32, 33, 49, 64, 96, 1088, 1568, 2420, 3309 or 4627 sizes a key, signature or ciphertext buffer outside `hw-crypto` and `alg.rs` (principle 27).
- No algorithm is reachable through `hw_crypto::registry` before its known-answer tests pass against vectors with a `SOURCE.toml` entry (principle 28).

## Task protocols

**Tuning protocol** (tasks titled "Tuning: …"). For each ⚠️ ASSUMPTION key the task names: measure with the default ("before"), measure with the variants the task lists ("after"), apply the task's decision rule, and write the table to the `docs/tuning/` file the task names. The commit body has a `Measurement:` section with before and after numbers, and the `kukulu_task_done` log entry repeats them. Vary a key only through its `HW_*` environment variable or a `Config` value in an example or sweep file; never write the number anywhere else. Change a default only in `crates/hw-types/src/config.rs` together with `crates/hw-types/tests/config_defaults.rs`, and say in the log that SPEC's table now disagrees. A failed measurement run is reported as failed, not dropped.

**Phase-end protocol** (last task of each phase). Run `kukulu_verify` with no files; fix anything red in the crate where the defect lives. Push the branch if the run's policy says push is on and `origin` exists (otherwise log `Push: skipped (policy)` or `Push: no remote configured`). When the task names a preflight command, run it under the background-run protocol and require its last line to be `preflight: PASS`. Log the manual-check line the task gives: its list followed by `Manual check: NOT VERIFIED (human)`, or `Manual check: none; covered by ./scripts/preflight.sh`. Never wait for the human.

**Spike protocol** (tasks titled "Spike: …"). One task is the time box. The written outcome in `docs/spikes/<name>.md` is required and must answer every question the task lists with a measured value or a version number. If a crate cannot be used, record the substitution and why; never write a primitive by hand.

**Stream protocol** (tasks with a `Stream:` line). Touch only the task's listed files. Do not edit any `lib.rs` unless the task lists it, any `Cargo.toml`, `Cargo.lock`, or a shared helper such as `tests/common/mod.rs`. If a dependency or module declaration is missing, block the task and say which; do not add it.

**Scenario protocol** (tasks adding `crates/hw-cli/src/demo/s<nn>.rs`). A scenario is `run(env: &mut dyn DemoEnv, t: &mut Transcript)` plus `ID`, `TITLE`, `SETTINGS`; register it in `demo/mod.rs`; add `scenario_s<n>_in_process` to `crates/hw-cli/tests/scenarios.rs`. The k-th `Expect:` line of scenario n in `docs/scenarios.md` is assertion id `S<n>-E<k>`, listed in order in the scenario's `ASSERTIONS`; every check made for it is `t.assert_outcome(id, …)` or `t.assert_that(id, …)` with typed `Outcome`/`Reject` values, and a check that matches no `Expect:` line stays `t.expect(…)`. Each id has a test `negative_s<n>_e<k>` in `crates/hw-cli/tests/negative_controls.rs` that alters, through the `Tamper` decorator of `tests/common/mod.rs`, one value the assertion reads and passes only if exactly that assertion fails. Values that vary between runs go through the typed `measured_*` methods so the normalized transcript is stable; a line that differs between in-process and compose runs is wrapped in `env_dependent` and counted in `crates/hw-cli/tests/golden.rs`. Outcomes are read back from the ledger (submission status or batch entry), never assumed. Scenario-specific numbers from scenarios.md are named constants in the scenario file with a comment citing the scenario; `Config` values come from `env.config()`. Environment-variable names live in `crates/hw-cli/src/envnames.rs`. A scenario needing non-default process settings gets `deploy/scenarios/<id>.env`, used by both the in-process environment and `demo.sh`. Scenarios run `p256` lanes, except S22 to S26, which run the algorithms their `Setup` names. Each new scenario also adds its `- **S<n>: <title>**` line to `README.md` and its row to the table of `crates/hw-cli/tests/golden.rs`. A network scenario (S13 onward except S20) is `run(env: &mut dyn NetEnv, t)` with topology `network` or `compose-only`, acts on the domains `coop`, `bank`, `main` of the scenarios.md preamble (links set up by `establish_links` unless the scenario says otherwise), and its controls live in `crates/hw-cli/tests/negative_controls_net.rs` behind `NetTamper` (`tests/common/net.rs`). A `cnsa`-topology scenario (S22 to S25) is a `DemoEnv` scenario on a version-2 domain and reads its genesis with `env.domain_genesis()`; a network scenario with per-domain settings (S26) declares `DOMAIN_SETTINGS`, which must equal `deploy/scenarios/<id>.compose.yaml`.

**Slow signatures.** One SLH-DSA-SHA2-128s signature costs about 160 ms. Tests use `ml-dsa-65` roots unless SLH-DSA is the point of the test, and never sign with SLH-DSA inside a property test.

**Long commands.** Anything that may exceed ten minutes runs through `kukulu_verify` (it carries the timeouts) or, where a task says so, as a background shell command. Always run `docker compose … down -v` after a manual compose run, also after a failure.

**Script protocol** (tasks adding a file under `scripts/`). Bash, `#!/usr/bin/env bash`, first command `set -euo pipefail`, executable. It finds the repository root from its own path (or takes a root argument when the task says so), calls `cargo`, `docker`, `curl`, `gh` and `npx` from `PATH` and the `hw` binary from `HW_BIN` when set, exits non-zero with a message when it finds nothing to check, and tears compose down (`down -v`) in an exit trap after capturing its status, under a project name derived from the checkout path as `demo.sh` does. Its exit contract is tested in `crates/hw-cli/tests/<name>_script.rs` by running a copy in a throwaway checkout with fake programs first on `PATH` (the pattern of `demo_script.rs`), never against real Docker or the network. When the task adds a preflight step, it adds one row to the step table of `scripts/preflight.sh` and one test to `preflight_script.rs`.

**Background-run protocol** (a command that takes more than ten minutes and is not a verify command). Start it with the Bash tool's background mode, sending output to `out/logs/<task id>-<name>.log`; do not sleep or poll, wait for the completion notice; then read the exit status and the end of the log. Never run two compose-using commands at once. A failed run is fixed at its cause and run again, or reported as failed; it is never dropped or retried until it happens to pass. Put the wall time and the last line in the commit body.

**Defect protocol.** When a new check (simulation, recovery, mutation, golden, guide) exposes a defect in existing code, fix it in the same task in the crate where it lives, even outside the task's listed files; add a regression test named for what found it (`sim_seed_<n>_…` for a simulation seed); say so under Interpretation and pass every changed file to `kukulu_verify`. Simulation defects are also listed in `docs/testing/simulation.md`. If the fix needs more than about 400 lines or would change a rule of `docs/protocol.md`, block the task and describe it. Where code and protocol disagree, the code is fixed if the protocol is right; if the protocol looks wrong, report it in the log entry and change neither. The S12 gap is never a defect.

**Golden protocol.** Files under `docs/transcripts/` are written only by `./scripts/bless-transcripts.sh`. A task whose change alters a normalized transcript runs it, reads the diff it prints, and states under Interpretation why each line changed. The S1 to S21 goldens (S1 to S12 since 0.2, S13 to S21 since 0.4) are the regression test and are never blessed again (`--allow-legacy` is never passed); a task that finds one must change stops and reports a spec issue. A new scenario's golden is blessed by naming its id; a compose-only scenario's golden is copied from a compose run with `--from out/transcripts <id>`.

**Vocabulary protocol.** The guide and API tests require every `Reject` code, tag, `Config` key, participant or sequencer route and `hw` subcommand to appear in the guide, and every route in `docs/api.md`. The guide test also requires every `AlgId` name. A task that adds one adds it in the same task: codes to the rejection-code table of `docs/guide/05-submissions.md`, tags and algorithm names to the tag and algorithm tables of `docs/guide/03-cryptography.md`, keys to the `## Configuration` table and routes and subcommands to `docs/guide/11-running-and-operating.md`, routes also under their own heading in `docs/api.md`, each with one plain line from PROTO or the code.

**Guide page protocol** (tasks writing `docs/guide/*.md`). Reference documentation for an engineer who knows what a hash and a signature are and has read nothing else here: complete, plain, ordered for lookup, no selling. A page starts with one `# ` heading and one paragraph saying what it covers and which sections it explains, cited as `PROTO §n`. It states no rule the protocol does not and takes every fact from `docs/protocol.md` and the code as built; a number comes from the code, `docs/bench/thresholds.toml` or `docs/bench/RESULTS.md`, and a measured one cites its claim id (`C-nn`). Rejection codes, tags, config keys, routes (`METHOD /path`), commands (`hw <words>`), file paths and test names are in backticks, spelled as the code has them. A term of art is bold on first use and nothing else is bold. Diagrams are fenced `mermaid` blocks; a required flow is a `sequenceDiagram` directly after `<!-- flow: <id> -->`, its lifelines are names from `## Names used in diagrams` in `02-actors.md`, its HTTP labels are routes of `docs/api.md`. Flow ids: `party-registration`, `chain-delegation`, `submission-end-to-end`, `key-chain-three-submissions`, `pipelining-drop-reanchor`, `revocation-supersession`, `evidence-offline`, `multi-party-authorize`, `treasury-propose-approve-execute`, `quantum-day-cutover`, `moving-the-date`, `adversary-attacks`, `ordering-race-forgery-first`, `ordering-race-honest-first`, `participant-restart-catch-up`. No network, company or production ledger is named ("a production ledger" where one is needed); standards, published papers and the prior-art projects of `15-prior-art.md` may be. Only `14-white-paper-map.md` mentions the white paper; no page mentions the blog. Check the page's diagrams with `./scripts/check-docs.sh <file>` when that script exists.

**CI dispatch protocol.** The workflow is dispatched only by the task that says so, at most three times, with `gh workflow run preflight.yml --ref <branch>` after the branch is pushed; wait with `gh run watch <id> --exit-status` under the background-run protocol and record the run's URL and conclusion in the commit body.

## Flight headwater-0-2 notes

A hardening flight (`docs/SPEC.md` 0.2): no protocol rule, rejection code or canonical encoding changes, and `state_digest` keeps its PROTO §10 definition byte for byte. "0.1 SPEC" and "0.1 SUMMARY" are under `docs/flights/headwater/`. Every task logs `Manual check: none; covered by ./scripts/preflight.sh`.

Principles added by SPEC 3.14 to 3.20:

- [ ] No network in tests: anything that needs the internet is a script `preflight.sh` runs, not a test.
- [ ] A check that cannot run fails: zero files, scenarios, seeds, claims or diagrams is a failure.
- [ ] Goldens change only on purpose, through `bless-transcripts.sh`.
- [ ] Numbers in prose come from `docs/CLAIMS.md`; narration has no digit; README numbers carry `<!-- claim: C-nn -->`.
- [ ] The simulation takes its randomness from one `u64` seed, reads no clock, and prints the seed and the replay command when it fails.
- [ ] Local and CI are the same thing: the workflow runs `./scripts/preflight.sh` and nothing else.
- [ ] The guide cannot drift: every fact it shares with the code is checked by `crates/hw-cli/tests/guide.rs`.

New paths:

| Path | Holds |
|---|---|
| `crates/hw-sim/` | lib + bin `hw-sim`: `rng` (`SimRng`), `world`, `model`, `oracle`, `workload`, `faults`, `invariants`, `runner`, `cli`; may import all |
| `crates/hw-cli/src/` | adds `benchkeys`, `tour/` (`storyboard`, `check`, `build`), `demo/normalize`, `demo/blocks` |
| `crates/hw-bench/src/` | adds `median`, `thresholds`, `check`, `digest_sweep`, `slots`, `evidence` |
| `crates/hw-crypto/tests/vectors/` | `extract.py` and one `SOURCE.toml` per scheme directory |
| `docs/` | `transcripts/<id>.txt`, `CLAIMS.md`, `api.md`, `video/`, `testing/`, `guide/`, `bench/thresholds.toml`, `tuning/` |
| `out/` | also `preflight/`, `logs/`, `mutants/`, `evidence/`, `tour/` (all git-ignored) |

Facts tasks rely on:

- `preflight.sh` steps, in order: `typecheck`, `fmt`, `clippy`, `headers`, `deps`, `test`, `vectors`, `docs`, `figures` (added in 0.3), `demo`, `smoke`, `recovery`, `soak`, `bench`, `bench-check`, `tour`, `mutants`. `bench`, `bench-check` and `tour` run only with `--bench`; `mutants` only with `--full`; `figures` is skipped by `--quick` and `--no-docker`; a skipped step is printed as skipped.
- Repository-rule tests that need no binary crate go in `crates/hw-crypto/tests/` (`repo_docs.rs`, `repo_scripts.rs`); that directory triggers no compose run.
- The one HTTP timeout function is `hw_sequencer::boot::http_timeout`; other names are re-exports of it.
- Transcript lines: `event`, `outcome`, `measured`, `note`, `expect` (un-numbered), `assert <id>`, and the verdict `PASS <title>` or `FAIL <id> <what>`. `hw demo` writes `<id>.txt`, `<id>.json` and `<id>.norm.txt`.
- Benchmark keys are dotted paths over `results.json` (`sizes.<mode>.envelope_bytes`, `e2e.<mode>.tps`, …), resolved by `hw_cli::benchkeys`; `docs/bench/thresholds.toml` has `[sizes]`, `[full]`, `[quick]`, `[timings]`, `[machine]`.
- `CHANGELOG.md` entries are headed `## [x.y.z]` with one `Breaking: yes|no` line; phase-end tasks extend `## [0.2.0]`.
- A restarted participant supersedes its open `Chain` lanes and keeps its `Static` lanes (PROTO §6.2).
- `hw-sim` uses `ml-dsa-65` roots and builds the world with an `Applier`; only its tests install a sabotaged one.

Codebase notes from 0.1:

- `demo.sh` runs the demo container as the host uid; the compose sequencer command makes the demo governance seeds readable (`chmod a+r`), or `schedule_quantum_day` returns `E_MALFORMED`.
- A participant learns that a quantum day is effective only when it applies a batch at or after it; tests and S10 sequence a throwaway registration after the effective time.
- Over compose a quantum day is one-shot per ledger, so each scenario gets a fresh environment; `COMPOSE_PROFILES` in a scenario's `.env` starts the `adversary` service.
- Raising `HW_BATCH_INTERVAL_MS` slows every `HttpEnv::settle`; S12 is the slowest scenario (about 17 s).
- `RefCell<&mut dyn DemoEnv>` is invariant in its lifetime: build such a cell in its own function, or own a `Box`.
- `serde_json` needs `float_roundtrip` for an `f64` results file to round-trip exactly.
- A shell helper that assigns a variable another loop uses silently clobbers it; declare loop variables `local`.
- Edition 2024 clippy demands let-chains and `is_multiple_of`; run `cargo clippy` before `kukulu_verify`.

## Flight headwater-0-3 notes

A protocol flight (`docs/SPEC.md` 0.3): PROTO §14 to §16 (domains, links, reassignment, staggered quantum days) are implemented; `docs/protocol.md` and `docs/scenarios.md` are the owner's and are not edited. Every 0.1 record, rule and rejection code keeps its encoding and meaning; `BatchHeader` and `state_digest` are unchanged; a 0.2 batch log replays to the same digest (`crates/hw-ledger/tests/replay_0_2.rs`). "0.2 SPEC" and "0.2 SUMMARY" are under `docs/flights/headwater-0-2/`. Every task logs `Manual check: none; covered by ./scripts/preflight.sh` except the spike report.

Principles added by SPEC 3.21 to 3.25:

- [ ] No clock crosses a domain: record times of two domains are never compared, subtracted or ordered.
- [ ] A domain is a value, not a global: state, lanes, logs and clients are keyed by `domain_id`.
- [ ] Old goldens are the regression test: S1 to S12 run on the 0.1 topology and are never blessed again.
- [ ] Evidence is verified where it is used: inside `apply`, by the function `hw evidence verify` calls.
- [ ] Spikes do not ship: `spikes/` is outside the workspace and no verify command builds it.

New paths and names:

| Path | Holds |
|---|---|
| `crates/hw-types/` | `ReassignmentId`; `Command::{Unassign, Assign, Reclaim}` (variants 2 to 4); `Envelope::DomainLink` (5); `Inbound`; 28 `Reject` codes (`Outcome::to_u8` 1 to 28); 19 tags |
| `crates/hw-ledger/src/` | `links` (PROTO §14.2), `reassign` (§15: `outbound`, `inbound`, the three commands); `hashes::{contract_digest, reassignment_id, domain_link_hash}` |
| `crates/hw-contracts/src/` | `Template::reassigners`; `swap` (`Swap`: `Settle`, `Cancel`); `Proposal.Renew`; `Ctx::fetch` |
| `crates/hw-participant/src/` | `domains` (`Domains`, `parse_domains`), `reassign/` (orchestrator, `journal`); `Keystore` is a shared handle; `Participant::open` / `open_with_applier` with `NodeParts` |
| `crates/hw-cli/src/` | `network` (new `hw` commands); `demo/net_env` (`NetEnv`, `Domain`, `establish_links`), `demo/net_inproc`, `demo/net_http_env`, `demo/s13`…`s21` |
| `deploy/compose.network.yaml` | `sequencer-coop`, `sequencer-bank`, `sequencer-main`, `participant-a` (coop, main), `participant-b` (bank, main), `participant-c` (main), `demo` |
| `docs/figures/`, `scripts/figures.sh` | standalone Mermaid figures, rendered to `out/figures/` |
| `spikes/daml-lf/` | the Daml-LF spike (Daml sources, DAR, reader with its own `[workspace]`); report `docs/spikes/daml-lf.md` |

Facts tasks rely on:

- Participant routes are under `/v1/`: new `GET /v1/domains`, `GET /v1/links`, `GET /v1/reassignments`, `POST /v1/reassign`, `POST /v1/reclaim`, `GET /v1/parties/{id}/registration`, `POST /v1/registrations`; every 0.2 route takes `?domain=<label or hex>` and answers 400 with the labels when it needs one and several are followed.
- Data directory: `<data>/keystore/`, `<data>/<domain id hex>/batches.log`, `<data>/reassign.journal`; a single-domain participant with `<data>/batches.log` keeps the 0.2 layout.
- Journal states `Started`, `Unassigned`, `Assigned`, `Refused`, `Reclaimed`, `Failed(code)`; appended and fsynced before each submission the next state depends on. `HW_DEBUG_REASSIGN_PAUSE=1` exits the participant with status 75 after an unassign it started; network participants have `restart: on-failure`.
- `hw reassign` exits 0 when the assign is `Accepted`, 3 when the unassign was accepted and the assign is pending or rejected, 1 otherwise.
- Network map: `HW_NETWORK` = `label=url,...` (the `participant.domains` format); governance keys of domain `d` under `<HW_GOVERNANCE_DIR>/<d>/`.
- `hw demo --list` prints `id`, title and topology (`single`, `network`, `compose-only`); in-process runs skip compose-only scenarios (S17) with a note.
- Interim lists with self-checks: `NOT_YET_BUILT` in `crates/hw-cli/tests/coverage.rs` (each scenario task removes its id; S17's task deletes it) and `PENDING_GUIDE_SECTIONS` in `crates/hw-cli/tests/guide.rs` (deleted by P4-01). Never add to them.
- S17's assertions are a pure `judge` over recorded observations; its controls tamper `crates/hw-cli/tests/fixtures/S17.observations.json`.
- `hw-bench thresholds --only <prefix>` rewrites only keys under the prefix; never re-baseline keys a task does not name.
- `hw-sim` multi-domain worlds use one `Participant::open_with_applier` per (node, domain) over the node's `Keystore`; domain `k`'s clock starts `k` years after domain 0; `hw-sim soak` alternates one-domain and multi-domain seeds.
- Guide lifelines added for 0.3: `Party M`, `Party CU`, `Party BK`, `Party K`, `Sequencer coop`, `Sequencer bank`, `Sequencer main`, `Coop governance`, `Bank governance`, `Main governance`. Flow ids added: `link-establishment`, `reassignment`, `reassignment-refused-reclaim`, `cross-domain-settlement`, `accumulating-authorization-round`.
- This host is macOS on Apple silicon with Docker Desktop (start it before any compose verify) and GNU coreutils first on `PATH`; `hw-bench`'s machine description falls back to `sysctl` where `/proc` is absent.
- `CHANGELOG.md` `## [0.3.0]` says `Breaking: yes` and has a `### Breaking changes` subsection; phase-end tasks extend it.

## Flight headwater-0-4 notes

A protocol flight (`docs/SPEC.md` 0.4): the algorithm set becomes a property of each domain (PROTO §3, §4, §9, §11, §12, §14.2, §16): `Genesis2` and `DomainParams`, `E_ALGORITHM`, per-algorithm retirement and the algorithm sunset, `DomainLink2`, `Sealed2`, the `default` and `cnsa` profiles, scenarios S22 to S26. `docs/protocol.md` and `docs/scenarios.md` are the owner's and are not edited. "0.3 SPEC" and "0.3 SUMMARY" are under `docs/flights/headwater-0-3/`; SPEC section 10 records the decisions made before the flight and wins over any reading of the planner's own. A version-1 genesis, a `DomainLink`, a `Sealed`, a 0.2 log and a 0.3 log behave and replay exactly as before; S1 to S21 and their goldens do not change.

Fixed wording: the white paper's title is "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed", fixed; propose no other. "Federated" means independently governed domains that synchronize only through the links their operators choose, never federated Byzantine agreement. A **confluence** is a domain several groups link to and a **watershed** a confluence with its tributary domains (PROTO §14.1); 0.3's "shared domain" becomes a pointer to confluence. The `cnsa` profile "follows the CNSA suites' signature and key-establishment choices"; no file says "CNSA compliant" or "CNSA 2.0 compliant", and `H` stays SHA3-256 under every profile. Prose, comments and commit messages are American English (behavior, normalize, license, honor); names fixed by a standard, such as the SPDX `License-Identifier`, are kept.

Principles added by SPEC 3.26 to 3.29, and one for how the flight runs:

- [ ] No algorithm is named outside its table: under `crates/`, outside `hw-crypto` and `crates/hw-types/src/alg.rs`, no source line names a scheme (`p256`, `p384`, `ed25519`, `mldsa`, `ml-dsa`, `slhdsa`, `slh-dsa`, `mlkem`, `ml-kem`, `x25519`; case-insensitive, `_` and `-` ignored, so `AlgId::P256` counts), except in tests, benchmarks, `crates/hw-cli/src/demo/` and `config.rs` defaults. Code asks a role and an identifier.
- [ ] Sizes come from the algorithm table: no literal 32, 33, 49, 64, 96, 1088, 1568, 2420, 3309 or 4627 sizes a key, signature or ciphertext buffer outside `hw-crypto` and `alg.rs`.
- [ ] A vector before a use: an algorithm is not wired into the ledger until its known-answer tests pass against vectors with a `SOURCE.toml` entry.
- [ ] Version 1 is frozen: bytes committed from the `v0.3.0` tag cover a version-1 genesis, a `DomainLink` and a `Sealed`, and those tests are never edited.
- [ ] Headless: no task leaves work for a human. A choice the spec leaves open is made, written under Decisions in `PLAN.md` and logged; a check that would need eyes is an automated check; a halt is only for what SPEC section 10.5 lists. Every task logs `Manual check: none; covered by ./scripts/preflight.sh`.

New and changed names:

| Path | Holds |
|---|---|
| `crates/hw-types/src/alg.rs` | rows, role-to-rows mapping, sizes, the classical predicate, profiles |
| `crates/hw-types/src/genesis.rs` | `Genesis2`; `DomainParams`, the view both genesis versions produce and the ledger reads |
| `crates/hw-ledger/src/` | `E_ALGORITHM` checks; per-algorithm retirement in `quantum_day`; `DomainLink2` in `links` |
| `crates/hw-crypto/` | P-384 lanes, ML-DSA-87, ML-KEM-1024, AES-256-GCM, P-384 lane key derivation (PROTO §4.5) |
| `deploy/compose.cnsa.yaml` | one `cnsa` domain and three participants (S22 to S24); S25 and S26 use overrides |
| `docs/spikes/P0-crypto-crates-0.4.md` | the crate decision |

Algorithm identifiers (SPEC 10.3 D1; the first nine are unchanged): 0 `slh-dsa-sha2-128s` root, 1 `ml-dsa-65` root, 2 `p256`, 3 `ed25519`, 4 `ml-dsa-44` Static lane, 5 ordering `ml-dsa-65`, 6 governance `ml-dsa-65`, 7 seal `x25519+ml-kem-768`, 8 `fn-dsa-512`, 9 `ml-dsa-87` root, 10 `p384` Chain lane, 11 `ml-dsa-65` Static lane, 12 `ml-dsa-87` Static lane, 13 ordering `ml-dsa-87`, 14 governance `ml-dsa-87`, 15 seal `p384+ml-kem-1024`.

Facts tasks rely on:

- Everything the 0.3 notes say about domains, routes, the journal and `NetEnv` stands; the domains of the network scenarios are `coop`, `bank` and `main`.
- `bench.reassign_count` is 400 in `config.rs`; the code is authoritative where an archived SPEC says 200. `hw-bench thresholds --only <prefix>` rewrites only the keys under the prefix.
- Next free claim id is C-86; the next guide page is `22-`; the glossary is `docs/guide/glossary.md`.
- A genesis never carries its version in its canonical bytes: `GET /v1/genesis` serves version 1, `GET /v1/genesis2` version 2 (SPEC 10.3 D11). A `Sealed` goes to `POST /v1/submit` with content type `application/x-hw-sealed`, a `Sealed2` with `application/x-hw-sealed2`; a domain accepts only the form of its own genesis version (D12). `E_ALGORITHM` comes after decoding and `E_WRONG_DOMAIN` and before `E_BAD_ROOT_SIGNATURE` (D13).
- `hw quantum-day schedule` and `hw governance quantum-day` take `--algs`; the default is every classical algorithm of the target domain. `hw evidence verify` infers the attestation algorithm from the ordering key's length.
- `walkthrough/` is edited only by the explainer-site task (SPEC 6.7), every number in it carries `data-claim="C-nn"`, and no task dispatches `walkthrough.yml`.
- Names (PLAN.md Decisions): `alg::Role`, `AlgId::role()`, `AlgId::by_role(role, name)` (`ml-dsa-65` is row 1 as a root and row 11 as a `Static` lane; `from_name` keeps 0.3's first-match behavior), `alg::V1_ROOT_ALGS`, `V1_CHAIN_ALGS`, `V1_STATIC_ALGS`, `V1_ORDERING`, `V1_GOVERNANCE`, `V1_SEAL`, `alg::Profile`; `hw_types::genesis::DomainGenesis { V1, V2 }` with `params() -> DomainParams`; `hw_crypto::registry::{attestor, verify_attestation, governance_scheme, seal2}`; `hw-crypto` modules `ecdsa_p384` and `seal2`.
- These keep their 0.3 signatures for the whole flight, because the frozen tests call them: `canon::{from_bytes, to_bytes}`, `batch::decode_batches`, `hashes::{domain_id(&Genesis), domain_link_hash}`, `state::genesis_state(&Genesis, &Config)`, `batch::verify_and_replay`, `digest::state_digest`, `registry::seal()` with `Seal` and `SealKeyPair`. New behavior goes beside them (`genesis_state_params`, `domain_id_v2`).
- A version-1 genesis keeps 0.3's quantum-day acceptance (`affected` exactly `p256` and `ed25519`, else `E_MALFORMED`); PROTO §9's per-algorithm conditions apply on version 2. State holds one retirement time per algorithm either way; "quantum day effective" means every accepted classical algorithm is retired.
- The sequencer stores `genesis.bin` or `genesis2.bin`; a participant stores no genesis and asks `/v1/genesis2` before `/v1/genesis`. The wrong sealed form is refused before ordering with HTTP 400 and `E_ALGORITHM`.
- Profiles are applied by `hw_sequencer::boot::load_config_from` before the file and the `HW_*` variables, so an explicit key wins; `Config::default()` is the `default` profile. The in-process demo environments use the same layering.
- Topology `cnsa` runs on `deploy/compose.cnsa.yaml` (S22 to S25; S25 adds `deploy/scenarios/S25.env`); S26 is `network` with `deploy/scenarios/S26.compose.yaml`.
- A benchmark key measured on a `cnsa` domain inserts `cnsa.` after the measurement name (`e2e.cnsa.headwater-p384.tps`); existing keys mean `default`.
- Interim lists with self-checks: `NOT_YET_BUILT` (`crates/hw-cli/tests/coverage.rs`, S22 to S26), `PENDING_LIMITATIONS` (`crates/hw-cli/tests/readme.rs`), `PENDING_ROWS` (`crates/hw-crypto/tests/sizes.rs`). Only the tasks the plan names remove entries; never add to them.
- This file is read when a session starts. If you are a subagent and something here looks missing, read `CLAUDE.md` from disk before you report it missing.

## Commit template

```text
<ID>: <title>

Goal: <one sentence from the task>
Tests: <test files and names added or changed>
Interpretation: <choices made where the task or SPEC allowed two readings, or "none">
Measurement: <before and after numbers; tuning and spike tasks only>
Manual check: <what a human must verify, or "none">
```

SPEC.md wins over PLAN.md wins over code comments. `docs/protocol.md` is normative for protocol behavior; where it and SPEC.md disagree, SPEC.md wins and the disagreement is reported.
