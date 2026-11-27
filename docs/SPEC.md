# Headwater — Specification

Version: 0.1 Status: draft

The Kūkulu planner reads this file in full and derives the build plan from it. `docs/protocol.md` is the normative protocol; this file cites it as `PROTO §n` and does not restate it. `docs/scenarios.md` lists the demo scenarios this build must pass.

"Headwater" is a working name. It appears in crate names (`hw-*`), the binary name (`hw`) and the compose project name, and nowhere else that would be hard to change.

## 1. Overview

Headwater is a proof-of-concept ledger in which every party's identity is a post-quantum root key, day-to-day transactions are signed with single-use classical keys hidden behind hash commitments, and every validity decision is made against record time attested by a post-quantum ordering signature. It is for engineers and reviewers who want to run the design from the accompanying white paper, see each claimed property pass or fail on their own machine, and reproduce the size and throughput numbers. Done means `docker compose up` starts one ordering service and three participants, `./scripts/demo.sh all` passes scenarios S1 to S12 with a readable transcript, and `./scripts/bench.sh` writes a results file comparing this design with ML-DSA-44, Falcon-512 and plain ECDSA baselines.

## 2. Goals and non-goals

- Goal: implement PROTO §4 to §12 exactly, as a deterministic state machine with a thin network shell around it.
- Goal: every scenario in `docs/scenarios.md` is an automated test that exits non-zero on failure and writes a transcript a human can read.
- Goal: a quantum-day cutover drill that shows the contract store is byte-identical across the cutover.
- Goal: k-of-n control expressed as contracts (PROTO §10), with no threshold signature anywhere.
- Goal: a simulated quantum adversary that is handed classical private keys after a delay, so each defence is shown against an attacker who really has the key.
- Goal: benchmarks with a fixed method and machine-readable output.
- Goal: the whole thing builds and runs in Docker with no host toolchain.
- Non-goal: fault-tolerant or decentralised ordering. There is one ordering operator. It is trusted for liveness and, as scenario S12 shows, not defended against for key theft.
- Non-goal: more than one domain, cross-domain reassignment, or any "tributary" topology. That is a later flight.
- Non-goal: payload confidentiality. Every participant receives every contract. Sealed submissions (PROTO §11) are the only encryption.
- Non-goal: root key rotation, recovery or guardians.
- Non-goal: a contract language, interpreter or VM. Templates are Rust.
- Non-goal: HSM integration. Keys live in files inside the containers.
- Non-goal: a web UI. The CLI and transcripts are the interface.
- Non-goal: production hardening: authentication on the HTTP APIs, rate limiting, constant-time review of dependencies, persistence beyond an append-only batch log.
- Non-goal: a Merkle-tree delegation variant. It is discussed in the paper and measured only as arithmetic in the benchmark report, not built.
- Non-goal: any network access at runtime beyond the compose network.

## 3. Engineering principles

Each rule is checkable by a pattern or a test. Paths are relative to the repository root.

1. **Cryptography lives in one crate.** Only `crates/hw-crypto/` may name a cryptographic dependency. No line outside it matches `\b(ml_dsa|slh_dsa|ml_kem|p256|ed25519_dalek|x25519_dalek|fn_dsa|sha3|sha2|chacha20poly1305)::` and no `Cargo.toml` outside it lists one of those crates. Exception: `crates/hw-bench/` may name `fn_dsa`.
2. **The ledger is pure.** Under `crates/hw-types/`, `crates/hw-ledger/` and `crates/hw-contracts/` no line matches `SystemTime|Instant::|std::time::|rand::|thread_rng|OsRng|getrandom|std::env|std::fs|std::net|tokio`. Time arrives as a `u64` argument. Randomness arrives as bytes from the caller.
3. **Deterministic iteration.** Under the same three crates no line matches `\bHash(Map|Set)\b`. Use `BTreeMap` and `BTreeSet`.
4. **No unsafe.** No line in `crates/` matches `\bunsafe\b`, and every crate root contains `#![forbid(unsafe_code)]`.
5. **One encoder for signed bytes.** No line under `crates/hw-ledger/`, `crates/hw-contracts/` or `crates/hw-crypto/` matches `serde_json::|bincode::|postcard::`. Bytes that are hashed or signed come from `hw_types::canon` only (PROTO §2).
6. **Every tunable is a config key.** Every number in section 5 is read from `hw_types::config::Config`. No numeric literal for a duration, size limit, count or threshold appears outside `crates/hw-types/src/config.rs`, test files and benchmark sweep definitions. This one is not a line pattern: the reviewer checks it by reading, and a test asserts that every key in the section 5 table exists in `Config` with the default shown.
7. **Rejections are values.** `hw_ledger::apply` never panics on any input. A property test feeds it arbitrary bytes and arbitrary well-formed envelopes and asserts it returns.
8. **Rejection codes are closed.** The `Reject` enum has exactly the codes in PROTO §6.3, and a test asserts the printed strings match that list.
9. **Dependency direction.** `hw-types` imports no workspace crate. `hw-crypto` imports `hw-types` only. `hw-contracts` imports `hw-types` only. `hw-ledger` imports `hw-types`, `hw-crypto`, `hw-contracts`. Binaries import anything. A test parses each `Cargo.toml` and asserts this.
10. **Every validation rule has a killing test.** For each numbered rule in PROTO §6.1, §4.2, §4.3 and §9 there is a test named after it that fails if the rule is deleted.
11. **License hygiene.** Every `.rs` file starts with `// SPDX-License-Identifier: Apache-2.0`. `scripts/check-headers.sh` exits non-zero otherwise. `NOTICE` exists and is not edited by any task after the scaffold task.
12. **Honest output.** Scenario transcripts print the rejection code or measured value the ledger actually produced. Every transcript line is written by `crates/hw-cli/src/demo/transcript.rs`, whose functions take `Outcome`, `Reject` and measured values as typed arguments. No line under `crates/hw-cli/src/demo/` outside that file matches `"[^"]*(PASS|FAIL|Accepted|E_[A-Z_]+)`. The `PASS`/`FAIL` verdict is computed from the scenario's assertions and nothing else.
13. **No skipped tests.** No line in `crates/` matches `#\[ignore`. A test that cannot run is deleted or fixed, never ignored.

## 4. Architecture

A Cargo workspace, Rust edition 2024, toolchain pinned in `rust-toolchain.toml` to the stable release current when the scaffold task runs.

| Directory | Responsibility | May import |
|---|---|---|
| `crates/hw-types/` | Canonical encoding, record and envelope types, ids, rejection codes, `Config` | nothing in the workspace |
| `crates/hw-crypto/` | `H`, the `RootScheme`, `LaneScheme`, `Attestor` and `Seal` traits and their implementations, lane key derivation, known-answer tests | `hw-types` |
| `crates/hw-contracts/` | Template trait, registry, the authority-set interpreter, `Iou`, `Treasury`, `Proposal` | `hw-types` |
| `crates/hw-ledger/` | `State`, `apply`, lane state, quantum-day state, batch building and verification, Merkle tree, evidence | `hw-types`, `hw-crypto`, `hw-contracts` |
| `crates/hw-sequencer/` | Binary. HTTP intake, unsealing, batching on a timer, record-time assignment, attestation, append-only batch log, batch feed | all |
| `crates/hw-participant/` | Binary. Keystore, lanes and pipelining, the holder rule (PROTO §6.2), batch verification and replay, HTTP control API | all |
| `crates/hw-cli/` | Binary `hw`. Operator and demo commands, evidence verification, governance signing | all |
| `crates/hw-adversary/` | Binary. The simulated quantum adversary | all |
| `crates/hw-bench/` | Binary. Benchmarks and report generation | all |
| `scripts/` | `demo.sh`, `bench.sh`, `check-headers.sh`, `check-deps.sh` | n/a |
| `deploy/` | `Dockerfile` (multi-stage, one image holding all binaries), `compose.yaml`, `compose.bench.yaml` | n/a |
| `docs/` | This spec, the protocol, scenarios, `bench/RESULTS.md` (generated) | n/a |
| `out/` | Git-ignored. Transcripts and raw benchmark output | n/a |

Boundaries the reviewer enforces:

- `hw-ledger::apply` is the only place a validity decision is made. The sequencer and the participant both call it; neither re-implements a rule.
- The sequencer is the only process that reads a clock for record time, through a `Clock` trait with a test double.
- The participant is the only process that holds lane seeds and root keys.
- `hw-adversary` obtains private keys only through the escrow mechanism in section 6.5, never by importing a keystore.

Separable units for parallel work, once `hw-types` and the `hw-crypto` traits exist: the implementations inside `hw-crypto` (one file per scheme), `hw-contracts`, and `hw-ledger`'s Merkle/evidence module. Shared wiring that stays serial: the workspace `Cargo.toml` and `Cargo.lock`, `crates/hw-types/src/config.rs`, the template registry, `deploy/compose.yaml`, `scripts/demo.sh`.

Compose topology: `sequencer`, `participant-a`, `participant-b`, `participant-c`, and a one-shot `demo` service that runs `hw demo`. Governance keys and the treasury party live in the `demo` service's volume. All services share one internal network with no published ports except the sequencer's and participants' HTTP ports bound to `127.0.0.1`.

## 5. Data and configuration

`Config` is loaded from a TOML file (`HW_CONFIG`, default `/etc/headwater/config.toml`), with `HW_`-prefixed environment overrides. Every key below has a default compiled into `config.rs`.

| Key | Default | Note |
|---|---|---|
| `algs.root` | `slh-dsa-sha2-128s` | Alternative `ml-dsa-65` |
| `algs.lane` | `p256` | Alternative `ed25519` |
| `algs.static_lane` | `ml-dsa-44` | |
| `batch.interval_ms` | 50 | ⚠️ ASSUMPTION |
| `batch.max_entries` | 2000 | ⚠️ ASSUMPTION |
| `lane.pipeline_depth` | 8 | ⚠️ ASSUMPTION |
| `lane.max_uses` | 10000 | ⚠️ ASSUMPTION |
| `lane.ttl_secs` | 3600 | ⚠️ ASSUMPTION. `not_after - not_before` for new delegations |
| `lane.lanes_per_party` | 4 | ⚠️ ASSUMPTION |
| `submit.max_sequencing_ms` | 2000 | ⚠️ ASSUMPTION |
| `submit.sealed` | true | Seal submissions to the sequencer (PROTO §11) |
| `governance.members` | 3 | |
| `governance.threshold` | 2 | |
| `quantum_day.min_notice_ms` | 3000 | ⚠️ ASSUMPTION. Short so the drill fits a demo |
| `limits.max_record_bytes` | 65536 | |
| `limits.max_authorizations` | 8 | |
| `demo.max_scenario_secs` | 60 | ⚠️ ASSUMPTION. Wall-time budget per scenario; used by open question 2 |
| `adversary.tau_ms` | 200 | ⚠️ ASSUMPTION. Delay before the adversary is handed a key |
| `adversary.escrow` | false | Section 6.5. Must be `false` unless a scenario sets it |
| `bench.duration_secs` | 30 | |
| `bench.warmup_secs` | 5 | |
| `bench.parties` | 3 | |
| `bench.lane_sweep` | `[1, 2, 4, 8, 16]` | |
| `bench.target_tps` | 10000 | ⚠️ ASSUMPTION. Used only for the storage arithmetic in the report |

Each ⚠️ key gets a tuning task where it first matters. The tuning task for `batch.interval_ms`, `batch.max_entries` and `lane.pipeline_depth` runs after the benchmark harness exists and records before and after numbers.

Files written at runtime, all under a per-service data directory:

- Sequencer: `genesis.bin`, `ordering.key`, `seal.key`, `batches.log` (length-prefixed canonical batches, append-only, fsync per batch).
- Participant: `keystore/` (one file per root and per lane seed, mode 0600), `batches.log` (verified copy).
- Demo: `governance/` (member keys), transcripts copied to `out/transcripts/`.

## 6. Interfaces

### 6.1 Protocol types

Exactly PROTO §4 to §12. `hw-types` exposes one Rust type per record there, with `encode`/`decode` through `canon`.

### 6.2 Ledger API (`hw-ledger`)

```rust
pub fn genesis_state(genesis: &Genesis, config: &Config) -> State;
pub fn apply(state: &mut State, record_time: u64, envelope: &Envelope) -> Outcome;
pub fn build_batch(state: &mut State, prev: Option<&BatchHeader>, entries: Vec<(u64, Envelope)>, attestor: &dyn Attestor) -> Batch;
pub fn verify_and_replay(state: &mut State, prev: Option<&BatchHeader>, batch: &Batch, ordering_pk: &[u8]) -> Result<(), Divergence>;
pub fn evidence(batch: &Batch, index: u32) -> Evidence;
pub fn verify_evidence(evidence: &Evidence, ordering_pk: &[u8]) -> Result<(), EvidenceError>;
pub fn state_digest(state: &State) -> [u8; 32];
```

`apply` on a rejected envelope leaves `State` changed only as PROTO §6.1 says (consumed links, closed lanes).

### 6.3 Sequencer HTTP

| Method and path | Body | Response |
|---|---|---|
| `GET /v1/genesis` | none | canonical `Genesis`, `application/octet-stream` |
| `POST /v1/submit` | canonical `Envelope`, or `Sealed` when `Content-Type: application/x-hw-sealed` | `202` with a 16-byte receipt id; `400` with `E_MALFORMED` if it cannot be decoded |
| `GET /v1/batches?from=<height>&wait_ms=<n>` | none | zero or more length-prefixed canonical `Batch` values; long-polls up to `wait_ms` |
| `GET /v1/health` | none | `200` and the current height as JSON |

Debug endpoints, compiled in but served only when `HW_DEBUG_QUEUE=1` (scenario S12 sets it; nothing else may): `GET /debug/queue` returns the envelopes received and not yet batched, after unsealing; `POST /debug/insert-front` places an envelope ahead of everything in that queue. With the variable unset both return `404`, and a test asserts that.

The sequencer orders envelopes in arrival order. It does not validate before ordering beyond decoding; validation is `apply` during batch building.

### 6.4 Participant HTTP (JSON, for the CLI)

| Method and path | Purpose |
|---|---|
| `POST /v1/parties` `{label}` | Generate a root, submit a `PartyRegistration`, return `party_id` |
| `POST /v1/parties/{id}/lanes` `{kind, count, scope?}` | Create and submit delegations |
| `GET /v1/parties/{id}/lanes` | Lane ids, status, uses, in-flight count, re-anchor count |
| `POST /v1/commands` `{party, command, co_authorizations?}` | Sign with the least-loaded open lane and submit; returns `submission_id` |
| `POST /v1/authorize` `{party, signing_input}` | Produce one `Authorization` for a multi-party submission assembled by the CLI |
| `GET /v1/submissions/{id}` | `pending`, or record time, outcome code and batch height |
| `GET /v1/contracts?template=&party=` | Active contracts |
| `GET /v1/evidence/{submission_id}` | Canonical `Evidence` |
| `POST /v1/parties/{id}/revoke` `{delegation_id}` | Submit a `Revocation` |
| `GET /v1/health` | Height replayed and `state_digest` hex |

Debug hook, honoured only when set in the environment (scenario S7 sets it): `HW_DEBUG_DROP=<lane-id-hex>:<index>` makes the participant sign that submission, hold it back from the sequencer, and expose it at `GET /debug/held` so the demo can deliver it late.

### 6.5 Adversary escrow

When `adversary.escrow` is `true`, a participant appends `{pk_hex, sk_hex, lane, index}` to `escrow.jsonl` in a volume shared with the `hw-adversary` container at the moment it derives each single-use key. `hw-adversary` watches the sequencer's batch feed (and, in scenario S12, the sequencer's pre-ordering queue through a debug endpoint enabled only by `HW_DEBUG_QUEUE=1`). When it observes a public key, it waits `adversary.tau_ms`, reads the matching private key from escrow, and attempts the forgery the scenario asks for. This stands in for a machine that derives a private key from a public key in time τ. The adversary never receives a key whose public half it has not observed on the wire or in the log.

### 6.6 CLI (`hw`)

```text
hw party create --participant <url> --label <s>
hw lane create --participant <url> --party <id> [--kind chain|static] [--count n]
hw iou issue|transfer|redeem ...
hw treasury create|propose|approve|execute|expire ...
hw governance init --members n --threshold k
hw quantum-day schedule --at <record-time|+ms> --sign <member>...
hw evidence fetch <submission-id> --participant <url> -o <file>
hw evidence verify <file> --ordering-pk <file>
hw status --participant <url>
hw demo <scenario-id>|all [--transcripts <dir>]
```

`hw demo` exits 0 only if every assertion in the scenario held. Each scenario writes `out/transcripts/<id>.txt`.

### 6.7 Benchmark output

`hw-bench` writes `out/bench/results.json` and regenerates `docs/bench/RESULTS.md` from it. Modes:

| Mode | What signs each transaction |
|---|---|
| `headwater-p256` | Chain lane, P-256 |
| `headwater-ed25519` | Chain lane, Ed25519 |
| `direct-ecdsa` | A registered long-lived P-256 key (classical baseline) |
| `direct-mldsa44` | A `Static` ML-DSA-44 lane |
| `direct-falcon512` | Falcon-512, measured for size and sign/verify cost only; not wired into the ledger |

Measurements, each with the machine description (CPU model, core count, memory, kernel, container limits) and the commit hash:

1. Bytes per transaction on the wire and in the batch log, per mode: authorization bytes and whole-envelope bytes.
2. Sign and verify time per operation, per scheme, single thread: median and p99 over at least 10,000 operations (1,000 for SLH-DSA signing).
3. In-process throughput: `apply` calls per second through `build_batch`, per mode, single thread.
4. End-to-end throughput and latency through compose: accepted transactions per second, p50 and p99 submit-to-batch latency, per mode.
5. Lane sweep: end-to-end throughput per party against `bench.lane_sweep`.
6. Single-use key derivation rate (keys per second) for both lane algorithms.
7. Delegation cost: bytes and verify time for one delegation, per root algorithm; re-anchor count observed during measurement 5.
8. Storage arithmetic: bytes per day at `bench.target_tps` per mode, computed from measurement 1 and labelled as arithmetic.
9. Merkle-variant arithmetic: `32 * log2(N)` extra bytes for N in {2^10, 2^16, 2^20}, labelled as arithmetic.

The report states plainly that this is one machine, one ordering node and Rust reference implementations.

## 7. Commands

- typecheck: `cargo check --workspace --all-targets --locked`
- lint: `cargo fmt --all -- --check`
- lint: `cargo clippy --workspace --all-targets --locked -- -D warnings`
- lint: `./scripts/check-headers.sh`
- lint: `./scripts/check-deps.sh`
- test: `cargo test --workspace --locked`
- test, one filter: `cargo test --workspace --locked -- {filter}`. Cargo exits zero when a filter matches nothing, so a task's targeted verify command must pair it with a count check: `bash -o pipefail -c "cargo test --workspace --locked -- {filter} 2>&1 | tee /dev/stderr | grep -Eq 'test result: ok\. [1-9]'"`. The `pipefail` keeps a failing test run from being masked by another test binary's passing line.
- build: `docker compose -f deploy/compose.yaml build`. `deploy/compose.yaml` is created in Phase 2; the planner gives this command a `from` naming the task that creates it.
- extra, when `deploy/`, `scripts/`, `crates/hw-sequencer/`, `crates/hw-participant/`, `crates/hw-cli/` or `crates/hw-adversary/` is touched: `./scripts/demo.sh all`. This starts a compose environment: mark it `exclusive`, give it `timeoutMs` 1800000, and keep every task that triggers it out of parallel waves.
- not in verify: `./scripts/bench.sh` (runs measurement 1 to 9; about ten minutes at defaults).

`./scripts/demo.sh <ids|all>` runs `docker compose up -d --wait`, runs `hw demo` in the `demo` service, copies transcripts to `out/transcripts/`, runs `docker compose down -v` in a trap, and exits with the demo's status. It uses a compose project name derived from the checkout path so two checkouts do not collide.

Exit contracts, each covered by a test that runs the script against a deliberately broken fixture:

- `./scripts/check-headers.sh` exits non-zero if any `.rs` file under `crates/` lacks the header, and non-zero if it finds no `.rs` files at all.
- `./scripts/check-deps.sh` enforces principle 9 and the `Cargo.toml` half of principle 1. It exits non-zero on any violation, and non-zero if it finds fewer `Cargo.toml` files than the workspace lists members.
- `./scripts/demo.sh` starts with `set -euo pipefail`, captures the demo's exit status before its cleanup trap runs and exits with that status, exits non-zero if `up --wait` fails, exits non-zero for an unknown scenario id, and exits non-zero if zero scenarios ran.
- `hw demo` exits non-zero for an unknown scenario id and prints the count of scenarios run and passed as its last line.

The `timeoutMs` above is a Kūkulu verify-command option, not an application setting, so it is not a `Config` key.

`./scripts/check-headers.sh`, `./scripts/check-deps.sh` and `./scripts/demo.sh` are created by tasks. The planner gives each lint or extra command that depends on one of them a `from` naming the task that creates it. `./scripts/demo.sh all` becomes active from the last task of Phase 2; before that, each phase's scenarios run as in-process tests under `cargo test`.

Every scenario also exists as an in-process integration test in `crates/hw-ledger/tests/` or `crates/hw-cli/tests/` using an in-memory sequencer, so `cargo test` covers the protocol without Docker. The compose run proves the same scenarios over the network.

The flight must run on a host where `docker compose` works for the user running Claude Code.

## 8. Phases

### Phase 0: scaffold and primitives

Workspace, toolchain pin, `LICENSE` (Apache-2.0), `NOTICE` (copied from `docs/NOTICE.txt` unchanged), header and dependency checks, `hw-types` with `canon` and round-trip property tests, `hw-crypto` with every scheme behind its trait and known-answer tests from the published FIPS 204, FIPS 205 and FIPS 203 vectors (a small committed subset; record the source file and vector ids), lane key derivation, `Config`.

The first task after the workspace exists is a spike, time-boxed to one task: confirm that the `ml-dsa`, `slh-dsa`, `ml-kem`, `p256`, `ed25519-dalek`, `x25519-dalek`, `fn-dsa` and `chacha20poly1305` crates at their current releases build together on the pinned toolchain and pass one sign/verify (or encapsulate/decapsulate) round trip each; write the chosen versions and any substitution to `docs/spikes/P0-crypto-crates.md`. If a crate's stable release cannot be used, a release candidate is acceptable and is recorded there. No hand-written implementation of any primitive is acceptable. Known going in (preflight, 2026-11-26, rustc 1.99.1): stable `slh-dsa` 0.1.0 does not build without pinning `signature` to a pre-release, and `slh-dsa` 0.2.0-rc.5 builds cleanly beside `ml-dsa` 0.1.2, `ml-kem` 0.3.4 and `p256` 0.14.0 on `signature` 3.0.0. Use the release candidate, pinned exactly (`=0.2.0-rc.5`), unless a stable 0.2 exists when the task runs. Do not pin `signature` backwards. Two `sha3` versions in the tree are acceptable. One SLH-DSA-SHA2-128s signature measured about 160 ms.

Ends with: `cargo test` green. Manual check: read `docs/spikes/P0-crypto-crates.md` and the printed signature and key sizes from `cargo test -- sizes --nocapture`; they should match PROTO §3.

### Phase 1: the ledger

Party registration, delegations, lane state, revocation, the full submission pipeline of PROTO §6.1 with a stub interpreter that accepts every command, record time, batches, Merkle tree, attestation, `verify_and_replay`, evidence. Scenarios S1 to S5 as in-process tests. The property test of principle 7.

Ends with: manual check: run `cargo test -p hw-ledger -- scenario --nocapture` and read the five transcripts.

### Phase 2: contracts and the network

`hw-contracts` with the authority-set interpreter and `Iou`; replace the stub. Sequencer and participant binaries, sealed submissions, the keystore, lanes with pipelining and the holder rule, the CLI, `deploy/`, `scripts/demo.sh`. Scenarios S6 and S7, and S1 to S5 over compose.

Ends with: manual check: `docker compose -f deploy/compose.yaml up`, then in another terminal issue an `Iou` from party A to party B and transfer it to party C with `hw`, and watch `hw status` on all three participants report the same `state_digest`.

### Phase 3: quantum day and multi-party control

Governance keys, `QuantumDay` records, rule 11, `Static` lanes, the participant's automatic switch to a `Static` lane when a quantum day becomes effective. `Treasury` and `Proposal`, multi-party submissions through `POST /v1/authorize`. Scenarios S8, S9 and S10.

Ends with: manual check: run `./scripts/demo.sh S8` and read the transcript. It should show the same contract id exercised before and after the cutover and identical state digests on either side of the effective time.

### Phase 4: adversary, benchmarks, documentation

`hw-adversary` and the escrow, scenarios S11 and S12. `hw-bench`, `scripts/bench.sh`, the tuning tasks, `docs/bench/RESULTS.md`. `README.md` (replacing any file of that name already present): what this is, the five-minute run, each scenario in one line with its expected verdict, the limitations of PROTO §13 verbatim in substance, how to cite.

Ends with: manual check: run `./scripts/bench.sh` on the target machine and read `docs/bench/RESULTS.md`; run `./scripts/demo.sh all` from a fresh clone on a second machine.

### Later flights (not this one)

Two domains with reassignment carrying the source domain's attestation; root pre-rotation; view encryption with a hybrid KEM per stakeholder; a fault-tolerant ordering group with encrypt-then-order.

## 9. Open questions

1. **Does the existing multisig prototype change the `Treasury`/`Proposal` shape?** If `docs/prior/multisig/` exists when the plan is made, the planner reads it and maps its template and choice names onto PROTO §10, recording every difference under Decisions. If the directory is absent, PROTO §10 stands as written. The planner does not ask.
2. **SLH-DSA parameter set.** Default `slh-dsa-sha2-128s` (small signatures, slow signing). Decide in the Phase 0 spike whether signing time (about 160 ms measured in preflight) makes the demo scenarios uncomfortably slow; if a scenario's wall time exceeds `demo.max_scenario_secs` because of it, switch the demo default to `ml-dsa-65` roots through config, keep SLH-DSA in the test suite and the benchmark, and record the measurement.
3. **Batch log format versus a database.** Default: the append-only file in section 5. Do not add a database.
4. **HTTP framework.** Default `axum` on `tokio`. The planner may choose otherwise only if the spike finds a build conflict.
5. **Ed25519 lanes.** Built and tested in Phase 0 and Phase 1; included in the benchmark. Scenarios run with `p256` only.
6. **Pipelining leak (PROTO §6.2).** This flight implements the holder rule and measures re-anchors. Do not attempt a validator-side fix; record any idea for one in `docs/spikes/pipelining.md` without building it.
7. **Receipt of rejected envelopes.** Decided: rejected envelopes stay in the batch with their code (PROTO §6). Do not filter them.

## Appendix: mockups and fixtures

- `docs/protocol.md`: the normative protocol. Every task that implements a rule cites its section.
- `docs/scenarios.md`: scenarios S1 to S12 with setup, action and the exact expected outcome.
- `docs/NOTICE.txt`: the text of the `NOTICE` file.
- `docs/prior/multisig/` (optional, may be absent): the owner's earlier multisig contract prototype, for open question 1.
