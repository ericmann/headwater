# Headwater

A proof-of-concept ledger: post-quantum root keys, single-use classical keys behind hash commitments, validity decided by attested record time. `docs/SPEC.md` says how to build it, `docs/protocol.md` (PROTO) is the normative protocol, `docs/scenarios.md` lists scenarios S1 to S12.

## Principles

- [ ] Cryptography lives in `crates/hw-crypto/` only; every other crate reaches a scheme through its traits and registry.
- [ ] The ledger crates (`hw-types`, `hw-ledger`, `hw-contracts`) are pure: time is a `u64` argument, randomness is bytes from the caller.
- [ ] Deterministic iteration: `BTreeMap`/`BTreeSet` in the pure crates.
- [ ] No `unsafe`; every crate root has `#![forbid(unsafe_code)]`.
- [ ] One encoder for hashed or signed bytes: `hw_types::canon`. JSON only at the HTTP and CLI boundary.
- [ ] Every tunable is a `Config` key; SPEC section 5 numbers appear only in `crates/hw-types/src/config.rs`.
- [ ] Rejections are values: `hw_ledger::apply` never panics on any input.
- [ ] The `Reject` enum is closed: exactly the 25 codes of PROTO §6.3, printed exactly.
- [ ] Dependency direction: `hw-types` ← `hw-crypto`, `hw-contracts` ← `hw-ledger` ← binaries.
- [ ] Every numbered rule in PROTO §6.1, §4.2, §4.3 and §9 has a test named after it (`rule_6_1_05_…`, `rule_4_2_…`, `rule_9_…`) that fails if the rule is deleted.
- [ ] Every `.rs` file starts with `// SPDX-License-Identifier: Apache-2.0`; `NOTICE` is never edited after P0-01.
- [ ] Honest output: transcripts print what the ledger produced; verdicts come from assertions only.
- [ ] No skipped tests. A test that cannot run is fixed or deleted.
- [ ] Tests are written in the same task as the code, in `tests/` directories (no inline `#[cfg(test)]` modules holding tunable literals).

## Commands

- typecheck: `cargo check --workspace --all-targets --locked`
- lint: `cargo fmt --all -- --check`
- lint: `cargo clippy --workspace --all-targets --locked -- -D warnings`
- lint: `./scripts/check-headers.sh` and `./scripts/check-deps.sh` (from P0-02)
- test: `cargo test --workspace --locked`
- one filter: `bash -o pipefail -c "cargo test --workspace --locked -- <filter> 2>&1 | tee /dev/stderr | grep -Ec 'test result: ok\. [1-9]' >/dev/null"` (cargo exits zero when a filter matches nothing)
- build: `docker compose -f deploy/compose.yaml build` (from P2-16)
- scenarios over compose: `./scripts/demo.sh <ids|all>` (extra verify from P2-18 when `deploy/`, `scripts/`, `crates/hw-sequencer/`, `crates/hw-participant/`, `crates/hw-cli/` or `crates/hw-adversary/` is touched; exclusive, up to 30 minutes)
- scenarios in process: `cargo run -p hw-cli --bin hw -- demo all --in-process`
- bench: `./scripts/bench.sh` (about ten minutes, never a verify command); `./scripts/bench.sh --quick` (extra verify for `crates/hw-bench/` from P4-09)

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

Fixed names: algorithm ids are the 0-based rows of PROTO §3 (0 slh-dsa-sha2-128s, 1 ml-dsa-65, 2 p256, 3 ed25519, 4 ml-dsa-44, 5 ordering, 6 governance, 7 seal, 8 fn-dsa-512). Hash inputs are the listed fields `canon`-encoded in order (fixed arrays raw, `bytes`/`string` length-prefixed); signatures sign the 32-byte `H` output. `Outcome::to_u8` is 0 for `Accepted`, else `Reject::index()` (1 to 25 in PROTO §6.3 order). Environment names: `HW_<KEY>` with dots as underscores (`batch.interval_ms` → `HW_BATCH_INTERVAL_MS`); empty values are ignored.

## Constraints

Checked by `docs/kukulu.json` `constraints` (ids in brackets). The patterns are line-based and also match comments, doc comments, string literals and test files.

- No line outside `crates/hw-crypto/` matches `\b(ml_dsa|slh_dsa|ml_kem|p256|ed25519_dalek|x25519_dalek|fn_dsa|sha3|sha2|chacha20poly1305)::`; `crates/hw-bench/` may name `fn_dsa` only. [crypto-crates-only-in-hw-crypto, bench-names-only-fn-dsa]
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

Checked by scripts and tests, not by a line pattern:

- Every `.rs` under `crates/` starts with the SPDX line (`./scripts/check-headers.sh`).
- Dependency direction and "no cryptographic crate in any `Cargo.toml` outside `crates/hw-crypto/`" (`./scripts/check-deps.sh`, `crates/hw-crypto/tests/dep_direction.rs`); every crate root has `#![forbid(unsafe_code)]` (same test).
- Every SPEC section 5 key exists in `Config` with its default (`crates/hw-types/tests/config_defaults.rs`).
- `Reject` strings equal PROTO §6.3 (`crates/hw-types/tests/vocab.rs`); `apply` never panics (`crates/hw-ledger/tests/properties.rs`).

Reviewer checks by reading (structural, no pattern possible):

- `hw_ledger::apply` is the only place a validity decision is made; the sequencer and participant call it and re-implement no rule.
- Only the participant holds lane seeds and root keys; the adversary gets keys only from the escrow file, and only for public keys it has observed.
- Each rule of PROTO §6.1, §4.2, §4.3, §9 has a test named after it that fails when the rule is removed.
- `NOTICE` is byte-identical to `docs/NOTICE.txt`; no task after P0-01 edits it.
- No hand-written cryptographic primitive anywhere.
- The `PASS`/`FAIL` verdict is computed from the scenario's expectations and nothing else.

## Task protocols

**Tuning protocol** (tasks titled "Tuning: …"). For each ⚠️ ASSUMPTION key the task names: measure with the default ("before"), measure with the variants the task lists ("after"), apply the task's decision rule, and write the table to the `docs/tuning/` file the task names. The commit body has a `Measurement:` section with before and after numbers, and the `kukulu_task_done` log entry repeats them. Vary a key only through its `HW_*` environment variable or a `Config` value in an example or sweep file; never write the number anywhere else. Change a default only in `crates/hw-types/src/config.rs` together with `crates/hw-types/tests/config_defaults.rs`, and say in the log that SPEC's table now disagrees. A failed measurement run is reported as failed, not dropped.

**Phase-end protocol** (last task of each phase). Run `kukulu_verify` with no files; fix anything red in the crate where the defect lives. Push the branch if the run's policy says push is on and `origin` exists (otherwise log `Push: skipped (policy)` or `Push: no remote configured`). Copy the task's manual-check list into the log entry and add `Manual check: NOT VERIFIED (human)`. Never wait for the human.

**Spike protocol** (P0-03). One task is the time box. The written outcome in `docs/spikes/<name>.md` is required and must answer every question the task lists with a measured value or a version number. If a crate cannot be used, record the substitution and why; never write a primitive by hand.

**Stream protocol** (tasks with a `Stream:` line). Touch only the task's listed files. Do not edit any `lib.rs` unless the task lists it, any `Cargo.toml`, `Cargo.lock`, or a shared helper such as `tests/common/mod.rs`. If a dependency or module declaration is missing, block the task and say which; do not add it.

**Scenario protocol** (tasks adding `crates/hw-cli/src/demo/s<nn>.rs`). A scenario is `run(env: &mut dyn DemoEnv, t: &mut Transcript)` plus `ID`, `TITLE`, `SETTINGS`; register it in `demo/mod.rs`; add `scenario_s<n>_in_process` to `crates/hw-cli/tests/scenarios.rs`. Every "Expect" in `docs/scenarios.md` is one `t.expect_outcome(…)` or `t.expect(…)` with typed `Outcome`/`Reject` values and measured numbers. Outcomes are read back from the ledger (submission status or batch entry), never assumed. Scenario-specific numbers from scenarios.md are named constants in the scenario file with a comment citing the scenario; `Config` values come from `env.config()`. Environment-variable names live in `crates/hw-cli/src/envnames.rs`. A scenario needing non-default process settings gets `deploy/scenarios/<id>.env`, used by both the in-process environment and `demo.sh`. Scenarios run `p256` lanes.

**Slow signatures.** One SLH-DSA-SHA2-128s signature costs about 160 ms. Tests use `ml-dsa-65` roots unless SLH-DSA is the point of the test, and never sign with SLH-DSA inside a property test.

**Long commands.** Anything that may exceed ten minutes runs through `kukulu_verify` (it carries the timeouts) or, where a task says so, as a background shell command. Always run `docker compose … down -v` after a manual compose run, also after a failure.

## Commit template

```text
<ID>: <title>

Goal: <one sentence from the task>
Tests: <test files and names added or changed>
Interpretation: <choices made where the task or SPEC allowed two readings, or "none">
Measurement: <before and after numbers; tuning and spike tasks only>
Manual check: <what a human must verify, or "none">
```

SPEC.md wins over PLAN.md wins over code comments. `docs/protocol.md` is normative for protocol behaviour; where it and SPEC.md disagree, SPEC.md wins and the disagreement is reported.
