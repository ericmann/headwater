# Headwater 0.2 — Specification

Version: 0.2 Status: draft

The Kūkulu planner reads this file in full and derives the build plan from it. `docs/protocol.md` is the normative protocol; this file cites it as `PROTO §n` and does not restate it. `docs/scenarios.md` lists the demo scenarios. Release 0.1 is tagged `v0.1.0`; its spec, plan, review and summary are archived in `docs/flights/headwater/` and cited here as `0.1 SPEC`, `0.1 SUMMARY` and so on.

This is a hardening flight. It changes no protocol rule. It replaces every check that 0.1 left to a human with a check a machine runs, and it produces the material a demo video is cut from.

## 1. Overview

Headwater 0.1 built the ledger, the network shell, scenarios S1 to S12 and the benchmarks, and was approved with every manual check still `NOT VERIFIED (human)`. The owner has no capacity for manual checks, so nothing in 0.1 has been validated by anything except the pipeline that wrote it. Headwater 0.2 closes that gap. Done means one command, `./scripts/preflight.sh`, proves on a clean machine everything the 0.1 manual checks asked a human to look at; the same command is what the on-demand GitHub workflow runs; a seeded simulation with fault injection holds the ledger's invariants; every public claim in the README and the demo narration is tied to a test, a scenario assertion or a measured value; and `./scripts/tour.sh` writes a self-contained `out/tour/tour.json` from a real run, from which the demo video is cut in a later session.

## 2. Goals and non-goals

- Goal: every item under "Manual checks owed" in 0.1 SUMMARY is replaced by an automated check named in section 6.1. No task in this flight ends with a manual check that gates anything.
- Goal: one entry point, `./scripts/preflight.sh`, runs the whole verification locally and in CI, with the same result in both.
- Goal: a deterministic simulation (`hw-sim`) drives randomised workloads with injected faults against an in-memory network and checks the invariants in section 6.3.
- Goal: test vectors are provably the published ones: each committed vector file has a recorded source URL and SHA-256, and a script re-fetches and compares.
- Goal: scenario transcripts are checked, not read: golden transcripts, expectation coverage against `docs/scenarios.md`, and a negative control per scenario.
- Goal: a mutation-testing pass over the pure crates with every survivor either killed or listed as equivalent with a reason.
- Goal: restart and recovery are tested: a participant and the sequencer each restart from their `batches.log` and reach the same `state_digest`.
- Goal: benchmark results are gated: sizes exactly, throughput against a committed floor.
- Goal: a claims ledger (`docs/CLAIMS.md`) that the README and the narration draw every number and every property claim from.
- Goal: a guided tour and its narration script, resolved against real run output.
- Goal: a documentation set under `docs/guide/` from which someone new to the repository understands the actors, the cryptography, every protocol flow and the code layout without reading the white paper or the blog series (section 6.11). It is reference documentation, exhaustive rather than narrative, with Mermaid sequence diagrams, and it is checked against the code and `docs/protocol.md` by tests.
- Goal: one command exports everything the owner's blog series and white paper quote from this repository: transcripts, medians of three benchmark runs and the machine they ran on (section 6.12).
- Goal: the spec issues 0.1 left open are settled (section 6.7).
- Non-goal: any change to PROTO §4 to §12, to a rejection code, or to the canonical encoding. `state_digest` keeps its PROTO §10 definition byte for byte.
- Non-goal: everything 0.1 SPEC section 2 lists as a non-goal, and everything under its "Later flights".
- Non-goal: rendering the video. This flight produces `out/tour/tour.json`, `docs/video/storyboard.toml` and the narration text. The cut (HyperFrames, ElevenLabs narration) is done afterwards by the owner in an interactive session, because the agents that run a flight cannot judge a video.
- Non-goal: writing the white paper or the blog series. The guide is their technical source and says where each will go further (section 6.11), but it does not depend on either existing.
- Non-goal: closing the S12 gap. S12 passes by showing the attack succeed. A review finding or a simulation result that amounts to "a dishonest ordering operator can front-run a revealed key" is the documented limitation, not a defect, and no task may change the scenario, its verdict line or the ordering model to make it go away. `hw-sim` models an honest ordering service.
- Non-goal: CI on every commit or every push. The workflow has a `workflow_dispatch` trigger and no other.
- Non-goal: a web UI.

## 3. Engineering principles

Principles 1 to 13 of 0.1 SPEC section 3 stand unchanged and their constraints carry over into this flight's `docs/kukulu.json`, together with `no-literal-durations` added in 0.1 review round 1. Carry over every constraint in `docs/flights/headwater/kukulu.json` with its fixtures. New rules:

14. **No network in tests.** `cargo test` never opens a connection beyond loopback. Anything that needs the internet (`scripts/check-vectors.sh`) is a script that `preflight.sh` runs and `cargo test` does not.
15. **A check that cannot run fails.** Every script in `scripts/` starts with `set -euo pipefail` and exits non-zero when it finds nothing to check (zero files, zero scenarios, zero seeds, zero claims). Each has an exit-contract test against a deliberately broken fixture, as in 0.1 SPEC section 7.
16. **Goldens change only on purpose.** Files under `docs/transcripts/` are written only by `./scripts/bless-transcripts.sh`. No test and no other script writes there. A task that changes a golden file states why in its commit body under `Interpretation`.
17. **Numbers in prose come from the ledger of claims.** No digit appears in the narration text in `docs/video/storyboard.toml`; numbers are `{placeholder}` references that `hw tour build` resolves. In `README.md`, every line that states a measured number carries a claim id (`<!-- claim: C-nn -->`) that exists in `docs/CLAIMS.md`.
18. **The simulation is reproducible.** `hw-sim` takes its randomness from one `u64` seed and reads no clock; under `crates/hw-sim/src/` no line matches `SystemTime|Instant::|thread_rng|OsRng|getrandom`. A failing run prints the seed and the exact command that replays it.
19. **Local and CI are the same thing.** `.github/workflows/preflight.yml` contains no verification logic of its own: after checkout, toolchain and cache steps its only verification step runs `./scripts/preflight.sh`.
20. **The guide cannot drift.** `docs/protocol.md` stays the only normative text; the guide explains it and cites it by section, and never states a rule the protocol does not. Every fact in the guide that the code also knows (a byte size, a rejection code, an endpoint, a config key and its default, an algorithm identifier, a domain-separation tag) is checked against the code by the tests of section 6.11. Every Mermaid block parses.

## 4. Architecture

The workspace, crate responsibilities, import rules and reviewer-enforced boundaries of 0.1 SPEC section 4 stand, with this correction: the treasury party T lives on participant a (as built), and only governance member keys live in the `demo` service's volume. Additions:

| Path | Responsibility | May import |
|---|---|---|
| `crates/hw-sim/` | Library and binary `hw-sim`. Seeded workload generator, in-memory network with fault injection, invariant checks | all |
| `crates/hw-cli/src/tour/` | `hw tour build`: resolves the storyboard against transcripts, benchmark results and claims | all |
| `scripts/preflight.sh` | The single verification entry point | n/a |
| `scripts/check-vectors.sh`, `smoke.sh`, `recovery.sh`, `soak.sh`, `mutants.sh`, `tour.sh`, `bless-transcripts.sh`, `fresh-clone.sh` | Section 7 | n/a |
| `docs/transcripts/` | Golden normalised transcripts, one per scenario | n/a |
| `docs/CLAIMS.md` | The claims ledger | n/a |
| `docs/video/` | `storyboard.toml` and `README.md` (how the video is cut from `tour.json`) | n/a |
| `docs/testing/` | `mutants.md`, `simulation.md` | n/a |
| `docs/guide/` | The documentation set of section 6.11 | n/a |
| `scripts/evidence.sh`, `out/evidence/` | The evidence export of section 6.12 | n/a |
| `crates/hw-cli/tests/guide.rs` | The offline guide checks of section 6.11 | all |
| `docs/bench/thresholds.toml` | Benchmark gates | n/a |
| `CHANGELOG.md` | Release notes | n/a |
| `.github/workflows/preflight.yml` | Exists on `main` already; this flight reduces it to a call of `preflight.sh` | n/a |

`hw-sim` reuses the in-memory sequencer and in-process participant that the 0.1 in-process scenarios use. If those live in test-only code, the first `hw-sim` task moves them into library code without changing behaviour.

Separable units for parallel work: `hw-sim` (after its harness task), the vector provenance work under `crates/hw-crypto/tests/vectors/`, and the transcript golden work under `crates/hw-cli/src/demo/`. Shared wiring that stays serial: the workspace `Cargo.toml` and `Cargo.lock`, `config.rs`, `scripts/preflight.sh`, `scripts/demo.sh`, `deploy/compose.yaml`, `docs/CLAIMS.md`, `CHANGELOG.md`, the workflow file.

## 5. Data and configuration

The 0.1 SPEC section 5 table stands with one correction: `quantum_day.min_notice_ms` defaults to **1000** (tuned in 0.1 P3-11; the code is right and the old table was stale). `bench.allow_classical_static` (default `false`) is part of the table. New keys, each with a default compiled into `config.rs`:

| Key | Default | Note |
|---|---|---|
| `sim.steps` | 2000 | Workload steps per seed |
| `sim.parties` | 4 | |
| `sim.fault_rate_ppm` | 20000 | ⚠️ ASSUMPTION. Chance per step of an injected fault, in parts per million |
| `sim.soak_seeds` | 200 | ⚠️ ASSUMPTION. Seeds `soak.sh` runs by default; tune so a soak takes about two minutes on the development machine |
| `bench.floor_ratio_ppm` | 500000 | ⚠️ ASSUMPTION. A throughput measurement passes if it is at least this fraction of its committed baseline |

The fixed seed list that `cargo test` runs is a test-file constant (at least 32 seeds), not a config key.

Committed data files:

- `crates/hw-crypto/tests/vectors/<scheme>/SOURCE.toml`: one entry per vector file with `url`, `sha256` of the upstream file, the vector ids taken from it, and `sha256` of the committed extract. It replaces the 0.1 `SOURCE.md` files.
- `docs/transcripts/<id>.txt`: the normalised transcript of scenario `<id>`.
- `docs/bench/thresholds.toml`: exact byte sizes per mode and scheme, and a baseline per throughput measurement.
- `docs/CLAIMS.md`: section 6.5.
- `docs/video/storyboard.toml`: section 6.6.

## 6. Interfaces

### 6.1 The manual checks and what replaces them

Each row is a requirement. The right-hand column is a test or script that must exist and must fail when the property is false.

| 0.1 manual check | Automated replacement |
|---|---|
| Read `docs/spikes/P0-crypto-crates.md` | A test asserts every crate and exact version named in the spike file matches `Cargo.lock` |
| Compare printed sizes with PROTO §3 | A test parses the PROTO §3 table in `docs/protocol.md` and asserts each key and signature size equals what `hw-crypto` reports for that scheme |
| Confirm vector provenance | `SOURCE.toml` and `./scripts/check-vectors.sh` (section 6.2) |
| Read the five Phase 1 transcripts | Golden transcripts, expectation coverage and negative controls for all twelve scenarios (section 6.4) |
| Compose up, issue and transfer an `Iou` by hand, compare digests | `./scripts/smoke.sh`: starts compose, drives exactly that flow through the `hw` CLI against the published ports, asserts the three `state_digest` values are equal and non-empty, tears down |
| Read the S8 transcript (same contract id across the cutover, D1 equals D2) | Named assertions in S8, present in its golden transcript, each with a negative control |
| S10: T's lane uses are 1 after the create and still 1 after the execute | Named assertions in S10, same treatment |
| Run `bench.sh` on the target machine and read the report | `hw-bench check` (section 6.8), run by `preflight.sh` after `bench.sh --quick` |
| `demo.sh all` from a fresh clone on a second machine | `./scripts/fresh-clone.sh` locally, and the GitHub runner, which is a second machine and a fresh clone |
| Read `README.md` against PROTO §13 | A test asserts each limitation in PROTO §13 appears in the README's Limitations section; the mapping is a table in the test |
| Human check of the review-fix mutants | The mutation pass (section 6.9) |

### 6.2 Vector provenance

`./scripts/check-vectors.sh` reads every `SOURCE.toml`, downloads each `url`, checks the upstream `sha256`, re-extracts the listed vector ids with the same extraction the task used (a committed script or `hw-crypto` test helper, not a hand copy), and compares with the committed file byte for byte. `--offline` skips the download and checks only that every vector file has an entry and matches its committed `sha256`; `cargo test` runs the equivalent of `--offline` as a test.

Every vector must come from its published source: NIST ACVP-Server for FIPS 203, 204 and 205, RFC 6979 for P-256 and RFC 8032 for Ed25519. 0.1 recorded that the second Ed25519 signature was written from memory and completed from the library's own output (0.1 SUMMARY, P0-12). That vector proves nothing. Replace it and audit every other vector file the same way; any value that cannot be traced to its source is deleted and re-extracted.

### 6.3 Simulation (`hw-sim`)

```text
hw-sim run --seed <u64> [--steps n] [--parties n] [--fault-rate-ppm n]
hw-sim soak --seeds <n> [--from <u64>]
```

A run builds a genesis, an in-memory sequencer and one in-process participant per party, then executes `sim.steps` steps chosen by the seed. Step kinds: register a party, create lanes, `Iou` issue, transfer and redeem, treasury create, propose, approve and execute, revoke a lane, schedule a quantum day (at most once per run, in a seeded fraction of runs), and deliberately invalid submissions (wrong party, spent key, expired window, malformed bytes).

Faults, each injected with probability `sim.fault_rate_ppm`: drop a submission before the sequencer; deliver a submission twice; deliver a held submission late; delay one participant's batch feed by a seeded number of batches; restart a participant (discard its memory, rebuild from its batch log); restart the sequencer (rebuild from its batch log).

Invariants, checked after every batch unless stated:

- I1: every participant that has replayed height `h` reports the `state_digest` in the header at `h`.
- I2: no lane has two accepted submissions with the same index, and accepted indexes on a lane are strictly increasing.
- I3: the sum of `Iou` amounts per issuer equals issued minus redeemed, computed by an independent model in `hw-sim` that does not call `hw-ledger`.
- I4: every outcome in a batch equals the outcome a fresh `State` produces when the whole log is replayed from genesis (checked at the end of the run).
- I5: after an effective quantum day no accepted entry is authorised by a classical lane.
- I6: every accepted entry's evidence bundle verifies, and a single flipped bit in it does not (sampled: one entry per batch).
- I7: after the run drains, every command the workload expected to succeed is either accepted exactly once or was dropped by an injected fault and recorded as such; none is accepted twice.
- I8: no step panics.

The independent model in I3 and the expected-outcome oracle in I7 are the point of the crate: they are written from PROTO, not derived from `hw-ledger`'s code. A deliberately broken ledger must be caught: a test builds `hw-sim` against at least three sabotaged behaviours (a decorator around `apply` that accepts a spent key, one that skips a revocation, one that mis-reports a digest) and asserts each is detected within the fixed seed list.

`docs/testing/simulation.md` records what the simulation covers, what it does not, and any defect it found. A defect found in `hw-ledger`, `hw-participant` or `hw-sequencer` is fixed in this flight with a regression test named after the seed.

### 6.4 Transcripts

`transcript.rs` gains two sinks beside the text one: a structured sink writing `out/transcripts/<id>.json` (one object per event with a `kind`, the scenario id, an assertion id where the line is an assertion, and typed fields for the outcome code and every measured value), and a normaliser producing the text transcript with record times, ids, nonces, hex and measured durations replaced by stable tokens (`<t0>`, `<lane-1>`, and so on, numbered by first appearance).

- **Golden.** For each scenario the normalised in-process transcript equals `docs/transcripts/<id>.txt` exactly (a `cargo test`). `./scripts/demo.sh` normalises each compose transcript and compares it with the same golden file; a difference fails that scenario. If a line legitimately differs between in-process and compose runs, it is marked in the scenario as environment-dependent and the normaliser drops it from both; the count of such lines per scenario is asserted in a test so it cannot grow unnoticed.
- **Expectation coverage.** Every `Expect:` line in `docs/scenarios.md` has an assertion id in the scenario's code. A test parses `docs/scenarios.md` and asserts each scenario registers exactly as many assertions as it has `Expect:` lines, in order, and that each appears in the structured transcript of a passing run.
- **Negative controls.** For every assertion id there is a test that runs the scenario in process behind a `DemoEnv` decorator altering the one outcome or value that assertion reads, and asserts the scenario returns `FAIL` and names that assertion id. A scenario that still passes under its decorator has an assertion that checks nothing; fix the assertion.

`./scripts/bless-transcripts.sh` regenerates the golden files from an in-process run and prints the diff.

### 6.5 Claims ledger

`docs/CLAIMS.md` is a table: claim id (`C-01`…), the claim in one sentence, kind (`property`, `size`, `measurement`, `limitation`), and evidence. Evidence is one of: a test path and name; a scenario assertion id; a key into `out/bench/results.json` or `docs/bench/thresholds.toml`. A test parses the table and asserts every referenced test exists by name in the source tree, every assertion id is registered, every size claim equals the value in `thresholds.toml`, and every claim id used in `README.md` or `storyboard.toml` exists. Limitations are claims too: the five items of PROTO §13 and the S12 gap each have one.

At least these are claimed and evidenced: post-quantum root identity; single-use classical keys behind commitments and the per-transaction authorization size; record time, not the submitter, decides validity; offline evidence verification with only the ordering public key; authority from contracts rather than keys; k-of-n control with no threshold signature; the quantum-day cutover with an identical state digest either side; the adversary with a recovered key failing in S11; the S12 gap; bytes per transaction against the ML-DSA-44, Falcon-512 and ECDSA baselines; measured throughput with its machine.

Rules the claims follow, decided by the owner before 0.1 and binding on the README, the guide and the narration:

- **Honest byte accounting.** The per-transaction authorization figure (revealed key, signature, next commitment) is key material only. Every place that states it also states the whole-envelope bytes for the same mode, from the same measurement. A test asserts that each claim of kind `size` about authorization bytes names its whole-envelope companion claim.
- **The saving is bytes, not CPU.** No claim says or implies this design signs or verifies faster than a post-quantum scheme. Sign and verify times are reported as measured, for every scheme including SLH-DSA, with how often each runs (the root once per lane, a lane key once per transaction).
- **Compare by ratio.** Measurements come from one machine, one ordering node and reference implementations. A comparison between modes is stated as a ratio or as a table of all modes; an absolute throughput figure always carries its machine and the words that it is not a production number.
- **No novelty claim for the parts.** Hash-committed pre-rotation, commit-reveal against quantum attackers, short-lived delegated keys under a long-lived root and the party-based authorization model all have prior art, named in the guide (section 6.11). What is claimed is the combination and the argument for why it holds together.
- **Measured, not expected.** No number is taken from this spec, the protocol's arithmetic or a scenario's expected value. A number is the median of the runs section 6.12 prescribes, stated to at most three significant figures.

### 6.6 Tour and storyboard

`./scripts/tour.sh` runs the tour scenarios over compose (S1, S2, S6, S10, S8, S11, S12, in that order), runs `./scripts/bench.sh --quick` unless `out/bench/results.json` from a full run of the current commit exists, then runs `hw tour build`.

```text
hw tour build --storyboard docs/video/storyboard.toml --transcripts out/transcripts \
              --bench <results.json> --claims docs/CLAIMS.md -o out/tour/tour.json
hw tour check --storyboard docs/video/storyboard.toml --claims docs/CLAIMS.md
```

`storyboard.toml` is an ordered list of scenes. Each scene has an `id`, a `title`, `narration` (plain prose, placeholders in braces, no digits), a list of `claims` it relies on, and a list of `shows`: references to transcript events (scenario and assertion id), benchmark keys, or files (`docs/protocol.md` sections by number). `hw tour build` resolves every placeholder and reference to the real value from this run and writes `tour.json`: scenes in order, resolved narration, and for each `shows` entry the actual transcript lines and values. It fails on an unresolved reference, an unknown claim, a digit in narration, or a referenced assertion that did not pass. `hw tour check` does the static half without a run and is a `cargo test`.

The scenes, in order, with the narration written by this flight to this outline (total 450 to 600 words when resolved; a test counts):

1. **The problem.** A ledger's identities are long-lived, its signatures are evidence years later, and its volume makes every byte a standing cost; post-quantum signatures are many times larger than the elliptic-curve ones they replace. State the measured bytes for ML-DSA-44 and Falcon-512 against ECDSA as ratios. No date for a quantum computer and no qubit estimate appears anywhere in the narration.
2. **The idea.** A post-quantum root key signs rarely; each transaction is signed by a classical key used once and hidden behind a hash commitment until it is spent. Show S1, the per-transaction authorization bytes, and the whole-envelope bytes beside them.
3. **A key is good once.** S2.
4. **Time belongs to the ledger.** Record time attested by a post-quantum signature decides validity; evidence verifies offline. S3 and S5 by reference, S5's tamper results shown.
5. **Authority is a contract, not a key.** S6, then two-of-three control without threshold signatures, S10.
6. **Quantum day.** The cutover drill and the identical digest, S8.
7. **An attacker who has the key.** S11.
8. **What it does not do.** The S12 gap and the PROTO §13 limitations, stated as plainly as the strengths.
9. **Run it yourself.** The two commands, the measured throughput with its machine, where the paper and the code are.

The narration sells the design by showing it pass and by naming its limits. It does not use a claim that is not in `docs/CLAIMS.md`, and scene 8 is not optional. It is first person and plain, in short sentences, in the voice of an engineer showing work rather than a vendor. The title is "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed" and is fixed. Scene 6 shows the authorization bytes before and after the cutover that S8 prints: the design buys years of small signatures and hands them back on a known date, and the narration says so. Scene 9 says the saving is bytes and that at low volume a plain post-quantum signature on every transaction is the simpler choice.

`docs/video/README.md` documents `tour.json`'s schema and how a video tool consumes it.

### 6.7 Spec issues settled

- The twenty resolutions listed under "Spec issues" in 0.1 SUMMARY are adopted as the specification. Where 0.1 SPEC and the build disagree on any of them, the build is right.
- `quantum_day.min_notice_ms` is 1000 (section 5). The treasury party is on participant a (section 4).
- The targeted test command no longer pipes through `tee` (section 7).
- 0.1's optional API fields on `POST /v1/parties/{id}/lanes` and `POST /v1/commands` are part of the interface. This flight writes `docs/api.md` listing every HTTP endpoint and field of the sequencer, participant and adversary as built, and a test asserts each route in the routers appears in it.
- The advisory mutation survivor at `crates/hw-cli/src/demo/adversary_api.rs:169` is killed by a test, and the HTTP timeout formula repeated in four places becomes one function.

### 6.8 Benchmark gates

```text
hw-bench check --results <results.json> --thresholds docs/bench/thresholds.toml
```

Sizes (measurement 1, 7 and the scheme sizes) must equal the thresholds exactly. Each throughput figure (measurements 3, 4, 5, 6) must be at least `bench.floor_ratio_ppm` of its baseline. Baselines are the medians of the three full runs of section 6.12 on the development machine; quick runs are checked against a separate `[quick]` baseline table. The check prints every comparison and exits non-zero on the first class of failure after printing all of them.

0.1 measured that end-to-end throughput falls during a long run because `state_digest` is recomputed over every active contract in each batch (305.5 tps in the full run against about 418 in quick runs). One tuning task measures this with a contract-count sweep, then removes avoidable cost without changing the digest's value (for example by caching each contract's canonical encoding), and records before and after numbers in `docs/tuning/state-digest.md`. A property test asserts the optimised digest equals a naive recomputation. If no change yields at least a 20% gain in the full run, keep the code as it was and record the result.

### 6.9 Mutation pass

`./scripts/mutants.sh` runs `cargo-mutants` (installed by the script at a pinned version if absent) over `hw-types`, `hw-ledger` and `hw-contracts`, and over `crates/hw-crypto/src/lane_key.rs`, with a per-mutant timeout. It is not a verify command and not part of `preflight.sh`. One task runs it to completion in the background and commits `docs/testing/mutants.md`: totals, and every survivor with either the test that now kills it or the reason it is equivalent. A survivor that changes observable behaviour gets a test. `mutants.sh --check` re-runs only the mutants listed as killed-by-new-test and is cheap enough to run in `preflight.sh --full`.

### 6.10 Recovery

`./scripts/recovery.sh` starts compose, runs a workload through the CLI, stops and starts participant b mid-workload, then stops and starts the sequencer, lets the workload finish, and asserts: all three participants report the same height and `state_digest`; participant b's digest equals the others at every height it replayed; the sequencer's height after restart continues from its log with no gap and no duplicate height; no accepted submission is lost. Commands in flight when the sequencer stopped may be rejected or dropped, and the participant's holder rule must recover them; the script asserts the final contract count the workload expects. The same properties are covered in process by `hw-sim`'s restart faults. If a restart exposes a defect, fix it in this flight.

### 6.11 The guide

`docs/guide/` is written for an engineer who knows what a signature and a hash are and has read nothing else about this project. It is reference documentation: complete, plain and ordered for lookup, with no selling. Each page opens with one paragraph saying what it covers and which `PROTO` sections it explains. `README.md` links to `docs/guide/README.md` in its first screen.

Pages, each a file under `docs/guide/`:

| File | Content |
|---|---|
| `README.md` | Reading order, a one-page summary of the whole design, and the map of what lives where in the repository |
| `01-problem.md` | The threat: recorded classical signatures against a future quantum computer, why post-quantum signatures cannot simply replace them (sizes from `docs/bench/thresholds.toml`, timings from `docs/bench/RESULTS.md`), and the design's answer in one page |
| `02-actors.md` | Every actor and what it holds, signs, sees and is trusted for: party, participant, ordering service (sequencer), governance member, treasury member, the evidence verifier, the simulated adversary. A trust table: for each actor, what breaks if it is dishonest and which scenario shows it |
| `03-cryptography.md` | Every primitive in PROTO §3: what it is, which standard defines it, where it is used, its key and signature sizes, and why that scheme was chosen for that role. `H` and every domain-separation tag. The canonical encoding (PROTO §2) with a worked byte-level example. Hash commitments and the single-use key chain (PROTO §4.5) with a worked example of three links. The hybrid seal (PROTO §11) |
| `04-identity-and-lanes.md` | Registration, delegation, `Chain` and `Static` lanes, supersession, revocation, lane state (PROTO §4) |
| `05-submissions.md` | Commands, authorizations and the submission rules of PROTO §6.1 one by one, in order: what each checks, the rejection code it yields, why it exists, and the test named after it. Pipelining and the holder rule (PROTO §6.2). Every rejection code of PROTO §6.3 with its causes |
| `06-ordering-and-evidence.md` | Record time (PROTO §7), batches, the Merkle tree, attestation, replay and divergence, evidence bundles and offline verification (PROTO §8), genesis (PROTO §12) |
| `07-contracts.md` | The template trait, the authority-set interpreter, `Iou`, `Treasury` and `Proposal`, and how k-of-n control works with no threshold signature (PROTO §10) |
| `08-quantum-day.md` | Governance, scheduling, moving the date, what changes at the effective time and what provably does not (PROTO §9) |
| `09-adversary.md` | The adversary model and the escrow that simulates it, what each attack in S11 tries and why it fails, and the S12 gap: what it is, why this design does not close it, what would |
| `10-limitations.md` | PROTO §13 item by item, plus the 0.1 non-goals, each with what a production system would need |
| `11-running-and-operating.md` | Compose topology, every config key with its default and meaning, the HTTP APIs by reference to `docs/api.md`, the CLI, files on disk, the scripts |
| `12-code-map.md` | Each crate: responsibility, entry points, what it may import, where each PROTO section is implemented (file and function) |
| `13-verification.md` | How the project knows it works: test layers, scenarios, the simulation and its invariants, mutation testing, benchmark gates, the claims ledger, `preflight.sh` |
| `14-white-paper-map.md` | The outline of the white paper as this repository supports it: for each planned section, the guide pages, PROTO sections, scenarios and claims that are its source, and the open items the paper must argue that code cannot show (the formal security argument, the fault-tolerant ordering design, cross-domain reassignment, root rotation). It states that the paper is not yet written |
| `15-prior-art.md` | Each element of the design against its closest prior work, as a table: hash-committed key pre-rotation (KERI, 2019); pay-to-public-key-hash and commit-reveal for quantum resistance on public chains; short-lived delegated keys under a long-lived key (TLS delegated credentials); the party, signatory and controller authorization model (Daml); detection-triggered algorithm switches, which this design deliberately does not use; threshold signatures, which it deliberately does not use. For each: what is borrowed, what differs, and a citation. It ends with what the combination adds |
| `16-design-rationale.md` | The decisions a reader would otherwise question, each with the alternative that was rejected and why: a link is consumed when it is sequenced, whatever the outcome; a matching key with a bad signature closes the lane; there is no grace policy at the cutover because record time leaves nothing for one to do; the cutover is scheduled rather than triggered by detection, movable while pending and permanent once effective; governance is k individual signatures, counted; a delegation names its domain so lanes cannot be replayed elsewhere; no contract may contain a key, a key hash or a delegation id; the Merkle-tree delegation variant and its byte cost; SLH-DSA as the default root. Each entry cites the PROTO section and the scenario or test that shows the rule |
| `glossary.md` | Every term of art used in the guide or in `docs/protocol.md`, one definition each |

Sequence diagrams are Mermaid `sequenceDiagram` blocks in the page that explains the flow. Participants in a diagram are actors from `02-actors.md`, named identically. At least these flows have one: party registration; delegation of a `Chain` lane; one submission from signing through sealing, ordering, batch attestation, replay on three participants and the receipt; the single-use key chain across three consecutive submissions (showing which key and commitment is revealed when); pipelined submissions with a dropped one and the holder rule's re-anchor (S7); revocation and supersession; evidence fetch and offline verification; a multi-party submission through `POST /v1/authorize`; the treasury propose, approve, execute flow (S10); quantum-day scheduling, the cutover and the switch to `Static` lanes (S8); moving the date (S9); the S11 attacks; the S12 race, in both orderings; participant restart and catch-up. Other Mermaid diagram kinds are used where they fit better: a flowchart for the PROTO §6.1 rule order, a state diagram for lane state, a diagram of the crate dependency graph, the compose topology.

Checks. `crates/hw-cli/tests/guide.rs` runs under `cargo test` and asserts:

- every file in the table exists, and every relative link and anchor in `docs/guide/`, `README.md`, `docs/CLAIMS.md` and `docs/api.md` resolves;
- every numbered section and subsection heading of `docs/protocol.md` is cited (`PROTO §n`) by at least one guide page, and `12-code-map.md` names a file and function for each that exist in the source tree;
- every rejection code in the `Reject` enum, every algorithm identifier, every domain-separation tag, every config key with its default, every HTTP route and every `hw` subcommand appears in the guide, and none appears there that the code does not have;
- every byte size stated in `03-cryptography.md` equals what `hw-crypto` reports, and the worked examples of the canonical encoding and the key chain are reproduced by the test from the inputs printed in the page;
- every one of the submission rules of PROTO §6.1 has an entry in `05-submissions.md` naming a test that exists;
- every flow listed above has a `sequenceDiagram` block, every participant in every sequence diagram is an actor defined in `02-actors.md`, every HTTP message label in a diagram is a route in `docs/api.md`, and every rejection code in a diagram exists;
- every scenario id and every claim id the guide cites exists; every term in `glossary.md` is used in the guide and every term set in bold on first use in a page is in the glossary;
- no guide page links to the white paper or the blog as a prerequisite, and `14-white-paper-map.md` is the only page that discusses the paper.

`./scripts/check-docs.sh` extracts every Mermaid block under `docs/` and `README.md` and parses each with `@mermaid-js/mermaid-cli` at a pinned version, run from a container image pinned by digest so the host needs no Node or browser. It exits non-zero on any block that fails to render, and non-zero if it finds no blocks. It needs the network for the image and is a `preflight.sh` step, not a `cargo test`.

`10-limitations.md` follows the owner's ranking of what is open, most serious first: the ordering trust model (S12); no formal proof, only a security argument with stated assumptions; no payload confidentiality, with the size of the bill stated (an ML-KEM-768 ciphertext per recipient per view, from the measured seal sizes) and the fact that harvest-now-decrypt-later makes it the more urgent half; no cross-domain guarantees; no root key life cycle; single-use key derivation inside hardware security modules at volume, which nobody has measured; governance, where there is a mechanism and no policy for who holds the keys or picks the date; and scale, since three parties say nothing about a lane table for a million.

`14-white-paper-map.md` uses the owner's outline. The paper is titled "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed" (fixed) and has: the design; the protocol, specified precisely enough to implement; a security argument; a prior-art comparison table; measurements; and a ranked table of what is still open. The page opens with the design in five sentences: a post-quantum root per party that signs rarely; lanes of single-use elliptic-curve keys, each hidden behind a hash until spent; every validity decision on record time attested by a post-quantum ordering signature; a scheduled, governance-signed cutover that changes no contract because contracts name parties and never keys; multi-party control in contracts with no threshold cryptography.

The repository will be public. The guide, the README, the claims ledger and the narration name no network, no company and no production ledger; where a comparison needs one, it says "a production ledger" and nothing more. Standards bodies, standards, published papers and the prior-art projects listed for `15-prior-art.md` may be named. The guide does not cite the blog series or assume it exists. "Headwater" stays a working name: it appears in prose, crate names and the binary name, and in no file name, heading anchor, claim id, config key or `tour.json` key added by this flight. The reviewer checks these three rules by reading.

The guide is written from `docs/protocol.md` and the code as built. Where the two disagree, that is a defect: fix the code if the protocol is right, or record the disagreement under Spec issues for the owner if the protocol looks wrong. Do not paper over it in the guide.

### 6.12 Evidence export

The owner publishes transcript excerpts and benchmark tables from this repository in a blog series and a white paper, both written outside it. A later session fills those documents mechanically, so everything they need must come out of one command in one directory, with nothing estimated.

`./scripts/evidence.sh [--runs n]` (default three runs) runs `./scripts/demo.sh all`, stops if any scenario fails, runs `./scripts/bench.sh` in full `n` times keeping each `results.json`, then runs `hw-bench median` and writes `out/evidence/`:

- `machine.json`: commit hash, `uname -srm`, CPU model, core count, memory, kernel, the Docker server version and container limits. The Docker server version is also added to the machine description in `results.json` and `docs/bench/RESULTS.md`.
- `bench/run-<i>.json` for each run, and `bench/median.json`: for every numeric measurement the median of the runs, the lowest and highest, and a `spread_flag` that is true when the highest and lowest differ by more than 10 percent. The full-run baselines in `docs/bench/thresholds.toml` are copied from `median.json`, and `docs/bench/RESULTS.md` is regenerated from it with the runs shown side by side. The `[quick]` baselines are the medians of three `bench.sh --quick` runs made by the same task.
- `transcripts/<id>.txt` and `<id>.json` for S1 to S12, unnormalised, as the run produced them.
- `slots.json`: one entry per item in the table below, each with the verbatim transcript lines (whole lines only) or the measurement values with units, the source file, the scenario or measurement id and the commit hash.
- `EVIDENCE.md`: the same content for a reader, generated from the JSON files and never edited by hand.

| Slot | Source |
|---|---|
| Machine description | `machine.json` |
| Bytes per transaction per mode, authorization and whole envelope | Measurement 1 |
| Sign and verify time per scheme, median and p99, including SLH-DSA | Measurement 2 |
| In-process throughput per mode | Measurement 3 |
| End-to-end throughput, p50 and p99 latency per mode | Measurement 4 |
| Throughput per party at each lane count | Measurement 5 |
| Single-use key derivation rate, both curves | Measurement 6 |
| Delegation bytes and verify time per root algorithm; re-anchor count during the sweep | Measurement 7 |
| Storage per day per mode, labelled arithmetic | Measurement 8 |
| Merkle-variant extra bytes, labelled arithmetic | Measurement 9 |
| An evidence bundle verifying offline, and failing after a one-bit change | S5 |
| The unauthorized transfer and forged create rejected, then the real transfer with the issuer as signatory | S6 |
| The dropped submission, the mismatches, the re-anchor, the measured gap, the late delivery rejected | S7 |
| One member rejected, two accepted, classical transfers until the effective time, the first rejection, the `Static` lane, the transfer on a pre-cutover contract | S8 |
| The two state digests, equal | S8 |
| Authorization bytes before and after the cutover | S8 |
| Treasury created, execute refused at one approval, double approval refused, execute at two, the resulting `Iou`, the expired proposal | S10 |
| The same sequence after quantum day on the same treasury contract id | S10 |
| Keys seen early by the tap with sealing on and with sealing off | S11 |
| Both runs of the race with both intervals | S12 |

A test asserts every slot resolves against a passing in-process run and a quick benchmark result, so a transcript change that would leave a slot empty fails `cargo test`. `evidence.sh` exits non-zero if any slot is empty. It is not a verify command and not part of `preflight.sh`; one task in Phase 3 runs it once, in the background, and that run supplies the benchmark baselines and the numbers in `docs/CLAIMS.md`.

## 7. Commands

- typecheck: `cargo check --workspace --all-targets --locked`
- lint: `cargo fmt --all -- --check`
- lint: `cargo clippy --workspace --all-targets --locked -- -D warnings`
- lint: `./scripts/check-headers.sh`
- lint: `./scripts/check-deps.sh`
- test: `cargo test --workspace --locked`
- test, one filter: cargo exits zero when a filter matches nothing, and 0.1's `tee /dev/stderr` form fails under `kukulu_mutate`. Use a form with no `tee` and no pipe: `bash -c 'f=$(mktemp); cargo test --workspace --locked -- {filter} >"$f" 2>&1; s=$?; cat "$f"; [ "$s" -eq 0 ] && grep -Eq "test result: ok\. [1-9]" "$f"'`. Use the same form for `mutation.targeted.cargo` in `docs/kukulu.json`.
- build: `docker compose -f deploy/compose.yaml build`
- extra, when `deploy/`, `scripts/`, `crates/hw-sequencer/`, `crates/hw-participant/`, `crates/hw-cli/` or `crates/hw-adversary/` is touched: `./scripts/demo.sh all` (exclusive, `timeoutMs` 1800000). All of these exist from the start of this flight, so none needs a `from` except commands for scripts this flight creates.
- extra, when `crates/hw-bench/` is touched: `./scripts/bench.sh --quick`, and from the task that creates it, `hw-bench check` on the quick results.
- extra, when `crates/hw-sim/` is touched: `./scripts/soak.sh`, from the task that creates it.
- extra, when `deploy/`, `crates/hw-sequencer/` or `crates/hw-participant/` is touched: `./scripts/smoke.sh` and `./scripts/recovery.sh`, each exclusive, each from the task that creates it.
- not in verify: `./scripts/bench.sh` (full), `./scripts/mutants.sh`, `./scripts/check-vectors.sh` without `--offline`, `./scripts/fresh-clone.sh`, `./scripts/preflight.sh`, `./scripts/evidence.sh`.

`./scripts/preflight.sh [--quick] [--full] [--no-docker] [--scenarios "<ids>"] [--bench]` runs, in order and stopping at the first failure: the typecheck, lint and test commands above; `check-vectors.sh`; `check-docs.sh` (from the task that creates it); `demo.sh` (all scenarios, or those named); `smoke.sh`; `recovery.sh`; `soak.sh`; `bench.sh --quick` then `hw-bench check`; `hw tour build` against that run's output. `--quick` stops after the test command and `check-vectors.sh --offline`. `--no-docker` skips every step that needs compose and says so in its summary. `--full` adds `mutants.sh --check`. It prints one summary line per step with its duration, and its last line is `preflight: PASS` or `preflight: FAIL <step>`. A step that was skipped is printed as skipped, never as passed. A step whose script or input this flight creates joins `preflight.sh` in the task that creates it; by the end of the flight every step listed here is present.

`./scripts/fresh-clone.sh` clones the current commit into a temporary directory and runs `./scripts/preflight.sh` there, so nothing untracked or ignored in the working tree can make a run pass.

CI. `.github/workflows/preflight.yml` is on `main` already with a `workflow_dispatch` trigger and inline steps. This flight reduces it to checkout, toolchain, cache and one `./scripts/preflight.sh` step (principle 19), keeps the `scenarios` and `bench` inputs, keeps the artifact upload of `out/`, and adds no trigger. A test parses the workflow file and asserts its `on:` has exactly the key `workflow_dispatch`. The last task of the last phase runs `gh workflow run preflight.yml --ref <build branch>`, waits with `gh run watch --exit-status`, and records the run URL and conclusion in its commit body. If the run fails, that task fixes the cause and dispatches again, at most three times; a third failure blocks the task. That task is the only CI dispatch in the flight.

Exit contracts, each covered by a test against a broken fixture: every new script per principle 15; `hw-sim run` exits non-zero and prints `seed=<n>` on an invariant violation; `hw tour build` and `hw-bench check` as stated in sections 6.6 and 6.8; `demo.sh` exits non-zero on a golden mismatch.

The flight must run on a host where `docker compose` and `gh` work for the user running Claude Code, with network access for `cargo`, image builds, `check-vectors.sh` and `cargo install cargo-mutants`.

## 8. Phases

### Phase 0: housekeeping and the entry point

Workspace version `0.2.0`. `CHANGELOG.md` with an entry for `0.1.0` (from 0.1 SUMMARY) and one for `0.2.0` that later tasks extend; each entry is headed `## <version>` and carries a line `Breaking: yes` or `Breaking: no`. The section 6.7 items. Update `CLAUDE.md` with the additions 0.1 SUMMARY suggests. `scripts/preflight.sh` with the steps that already exist, and the workflow reduced to call it. The three small tests of section 6.1 (spike versions, PROTO §3 sizes, README limitations).

Ends with: `./scripts/preflight.sh` green locally.

### Phase 1: evidence that the tests test

Vector provenance (section 6.2). Structured and normalised transcripts, golden files, expectation coverage, negative controls for all twelve scenarios (section 6.4). The mutation pass (section 6.9).

Ends with: `./scripts/preflight.sh` green; `docs/testing/mutants.md` committed.

### Phase 2: simulation and recovery

`hw-sim` with its model, faults, invariants and sabotage tests; `soak.sh`; the `sim.*` tuning task. `smoke.sh`, `recovery.sh`. Fixes for whatever these find.

Ends with: `./scripts/preflight.sh` green; `docs/testing/simulation.md` committed.

### Phase 3: numbers, claims and the tour

The evidence export and its one execution of three full benchmark runs (section 6.12); benchmark gates and thresholds from its medians; the state-digest tuning task; `docs/CLAIMS.md` and its test; README claim ids; `docs/api.md`; the storyboard, `hw tour`, `tour.sh`, `docs/video/README.md`.

Ends with: `./scripts/preflight.sh` green.

### Phase 4: the guide

`docs/guide/` (section 6.11), `crates/hw-cli/tests/guide.rs`, `scripts/check-docs.sh`. This phase comes last so the guide describes the code, API, claims and verification as they finally are. The guide pages are separable units for parallel work once `02-actors.md`, `glossary.md` and the test file's skeleton exist; `docs/guide/README.md`, `glossary.md` and `guide.rs` stay serial. Then `fresh-clone.sh` and the final CI dispatch.

Ends with: `./scripts/fresh-clone.sh` green and the dispatched workflow run green, both recorded in the last task's commit.

Phase-end tasks push the branch as Kūkulu requires. Where the planner's format asks for a manual check line, write `Manual check: none; covered by ./scripts/preflight.sh`. The one thing left for the owner after this flight is cutting the video from `out/tour/tour.json`.

### Later flights (not this one)

As 0.1 SPEC: two domains with reassignment; root pre-rotation; view encryption; a fault-tolerant ordering group with encrypt-then-order (which closes S12).

## 9. Open questions

1. **Does a legitimate transcript difference between in-process and compose runs exist beyond timing and ids?** Default: no. If one is found, use the environment-dependent marker of section 6.4 and record each use under Decisions.
2. **`cargo-mutants` run time.** If the full pass over the three crates would exceed four hours on the development machine, restrict it to `hw-ledger` and `hw-types/src/canon.rs`, record the restriction in `docs/testing/mutants.md`, and do not ask.
3. **Sequencer restart with submissions in its queue.** Default: the queue is not persisted (0.1 non-goal: no persistence beyond the batch log), queued submissions are lost, and the holder rule recovers them. `recovery.sh` asserts that behaviour. Do not add a persistent queue.
4. **Runner limits.** If `preflight.sh` cannot finish inside the workflow's 75-minute timeout on a GitHub-hosted runner, shorten the soak and quick-benchmark steps through their existing config keys in the workflow's environment, not by removing steps, and record the values.
5. **Vector sources that have moved.** If a NIST or RFC URL no longer serves the file, use the same file at a pinned commit of `usnistgov/ACVP-Server` or the RFC Editor's canonical text, and record it in `SOURCE.toml`.
6. **The white paper's outline.** Decided: section 6.11 gives it. The paper is not in this repository and no task reads or writes it.
7. **Mermaid rendering in a container.** If no pinned `mermaid-cli` image can be pulled or run on the host, `check-docs.sh` falls back to `npx` with the same pinned version, and records which path it used in its output.
8. **`CHANGELOG.md` heading format.** Default as in Phase 0. If `kukulu_pr_finalize` refuses the file, adopt the format its refusal names.

## Appendix: mockups and fixtures

- `docs/protocol.md`: the normative protocol. Unchanged by this flight.
- `docs/scenarios.md`: scenarios S1 to S12. Unchanged by this flight; its `Expect:` lines are the input to expectation coverage.
- `docs/flights/headwater/`: the 0.1 flight's archive. `SUMMARY.md` there is the source for sections 6.1 and 6.7; `kukulu.json` there is the source for carried-over constraints and verify commands.
- `docs/bench/RESULTS.md`: the 0.1 full benchmark run.
- `.github/workflows/preflight.yml`: the workflow as it stands before this flight.
