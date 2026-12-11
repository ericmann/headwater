# Headwater 0.4 — Specification

Version: 0.4 Status: ready to fly. 0.3 landed as `v0.3.0`; section 9 question 1 is answered in section 10.1, and section 10 holds the decisions the owner made before the flight. The flight is headless: nothing in it waits for a person.

The Kūkulu planner reads this file in full and derives the build plan from it. `docs/protocol.md` is the normative protocol; this file cites it as `PROTO §n` and does not restate it. `docs/scenarios.md` lists the demo scenarios. Releases 0.1 to 0.3 are tagged; their specs, plans, reviews and summaries are archived under `docs/flights/` and cited here as `0.3 SPEC`, `0.3 SUMMARY` and so on.

This is a protocol flight. `docs/protocol.md` and `docs/scenarios.md` were amended by the owner before the flight started: PROTO §3, §4, §6, §9, §11, §12, §13, §14 and §16 carry additions, and S22 to S26 are new. The flight implements them. It does not edit either file except through section 9, question 2.

## 1. Overview

Headwater 0.3 runs one fixed set of algorithms: P-256 or Ed25519 lanes, ML-DSA-65 attestations, ML-DSA-44 lanes after quantum day, X25519 with ML-KEM-768 for sealing. Headwater 0.4 makes the set a property of each domain. A domain's genesis names the algorithms it accepts; a `cnsa` profile selects P-384 lanes, ML-DSA-87 for roots, attestations, governance and post-cutover lanes, and P-384 with ML-KEM-1024 for sealing; domains on different profiles link and reassign; and the quantum-day record, which already names the algorithms it retires, becomes an **algorithm sunset** that can retire one curve and leave another in service. Done means: `./scripts/demo.sh all` passes S1 to S26 with S1 to S21 unchanged down to their golden transcripts; every new algorithm is tested against published vectors with recorded provenance; every size is gated exactly and every cost is measured for both profiles; and `./scripts/preflight.sh` proves all of it on a clean machine.

The reason for the flight is that readers who know the CNSA suites will ask what the design costs at those parameters, and the honest answer today is arithmetic. This flight replaces it with measurements.

## 2. Goals and non-goals

- Goal: new algorithms in `hw-crypto`, each behind the existing traits: ECDSA P-384 with SHA-384 (`p384`) as a `Chain` lane; ML-DSA-87 as a root, a `Static` lane, an ordering attestation and a governance key; ML-DSA-65 as a `Static` lane; ECDH P-384 and ML-KEM-1024 with AES-256-GCM for sealing (PROTO §3, §11).
- Goal: version-2 genesis (PROTO §12) with accepted-algorithm lists, a governance algorithm and a sealing algorithm; `E_ALGORITHM` for anything a domain does not accept (PROTO §4).
- Goal: per-algorithm retirement and the algorithm sunset (PROTO §9), with "quantum day effective" defined as every accepted classical algorithm retired.
- Goal: `DomainLink2` and mixed-profile networks (PROTO §14.2, §16).
- Goal: profiles in configuration: `algs.profile = default | cnsa`, with the per-role keys still overriding (section 5).
- Goal: scenarios S22 to S26 automated to the 0.2 standard: golden transcript, expectation coverage, one negative control each.
- Goal: vectors with provenance for every new algorithm (section 6.2).
- Goal: benchmark measurements for both profiles, sizes gated exactly, and a profile comparison table in `docs/bench/RESULTS.md` (section 6.5).
- Goal: the simulation runs every seed's workload on a version-2 genesis for half its seeds and checks I1 to I12 plus I13 and I14 (section 6.4).
- Goal: the explainer site in `walkthrough/` catches up with 0.3 and covers 0.4, with every number it shows tied to a claim and checked by a test (section 6.7).
- Goal: claims, guide, README, API reference, changelog and evidence export cover everything above. The glossary and guide adopt **confluence** and **watershed** as PROTO §14.1 now defines them.
- Non-goal: any change to the encoding or meaning of a record, rule or rejection code that 0.1 to 0.3 wrote. A version-1 genesis behaves exactly as in 0.3. Batch logs written by 0.2 and by 0.3 replay to the same digests, and tests prove both against committed logs.
- Non-goal: changing S1 to S21, their `Expect:` lines or their goldens. Principle 23 of 0.3 SPEC now covers S1 to S21.
- Non-goal: changing `H`. It stays SHA3-256 with 32-byte outputs under every profile. The `cnsa` profile is aligned in signatures and key establishment only, PROTO §13 says so, and the README and the guide must say so wherever they name the profile. No task may describe the profile as "CNSA compliant" or "CNSA 2.0 compliant"; the phrase is "follows the CNSA suites' signature and key-establishment choices".
- Non-goal: LMS, XMSS, or any stateful hash-based signature. SLH-DSA stays the default root of the `default` profile.
- Non-goal: Falcon on the ledger. `fn-dsa-512` stays a benchmark baseline.
- Non-goal: changing the `default` profile's defaults. Whether P-384 or Ed25519 should replace P-256 as the default lane is the owner's decision after reading this flight's numbers.
- Non-goal: hardware security modules, FIPS 140 validation of any implementation, side-channel analysis beyond what the chosen crates document.
- Non-goal: migrating a party from one root algorithm to another. `party_id` is the hash of the root key; S26 demonstrates the consequence and no task may make it go away.
- Non-goal: making an algorithm sunset on a target domain inspect which classical algorithm authorized an unassignment on a peer (PROTO §16).
- Non-goal: everything 0.3 SPEC section 2 lists as a non-goal, and the video storyboard. The explainer site's publishing workflow `walkthrough.yml` is not changed and is not dispatched by any task.

## 3. Engineering principles

Principles 1 to 25 of the earlier specs stand, and every constraint in `docs/flights/headwater-0-3/kukulu.json` carries over with its fixtures. New rules:

26. **No algorithm is named outside its table.** Under `crates/`, outside `hw-crypto` and `crates/hw-types/src/alg.rs`, no source line matches a scheme name as a string or identifier fragment (`p256`, `p384`, `ed25519`, `mldsa`, `ml-dsa`, `slhdsa`, `slh-dsa`, `mlkem`, `ml-kem`, `x25519`; matched case-insensitively with `_` and `-` ignored, so `AlgId::P256` and `MlDsa` count), except in tests, benchmarks, scenario code under `crates/hw-cli/src/demo/`, and `config.rs` defaults. Code asks a role and an identifier for a size, a verifier or a signer. A constraint enforces it, with fixtures. If 0.3 code violates this, the first task of Phase 1 fixes it without changing behavior.
27. **Sizes come from the algorithm table.** No literal 32, 33, 49, 64, 96, 1088, 1568, 2420, 3309 or 4627 sizes a key, signature or ciphertext buffer outside `hw-crypto` and `alg.rs`. Reviewer-enforced.
28. **A vector before a use.** An algorithm is not wired into the ledger until its known-answer tests pass against vectors committed with a `SOURCE.toml` entry (0.2 SPEC section 6.2).
29. **Version 1 is frozen.** The decoding, identifier and behavior of a version-1 genesis, a `DomainLink` and a `Sealed` are covered by tests against bytes committed from the `v0.3.0` tag, and those tests are not edited in this flight.

## 4. Architecture

The workspace, crate responsibilities and import rules stand. Changes:

| Path | Responsibility |
|---|---|
| `crates/hw-crypto/` | The new schemes behind the existing signer, verifier and KEM traits; AES-256-GCM; P-384 key derivation for lanes (PROTO §4.5) |
| `crates/hw-types/src/alg.rs` | New rows, the role-to-rows mapping, sizes, the classical predicate, profiles |
| `crates/hw-types/src/genesis.rs` | `Genesis2`; one `DomainParams` view that both genesis versions produce and the ledger reads |
| `crates/hw-ledger/` | `E_ALGORITHM` checks; per-algorithm retirement in `quantum_day.rs`; `DomainLink2` in `links.rs` |
| `crates/hw-sequencer/` | Writes a version-1 or version-2 genesis according to configuration; opens `Sealed` or `Sealed2` and refuses the wrong one |
| `crates/hw-participant/`, `crates/hw-cli/` | Read `DomainParams` from the domain they talk to instead of from local configuration when choosing how to sign and seal; `hw status` shows accepted algorithms and retirements; scenarios S22 to S26 |
| `crates/hw-bench/` | Profile as a benchmark dimension (section 6.5) |
| `deploy/compose.cnsa.yaml` | One `cnsa` domain and three participants, for S22 to S24. S25 and S26 use overrides of this file and of `compose.network.yaml` |
| `docs/spikes/P0-crypto-crates-0.4.md` | The crate decision of Phase 0 |

The rule that makes the rest simple: a participant never assumes a domain's algorithms. It fetches the genesis, derives `DomainParams`, and signs, verifies and seals by that. Local `algs.*` configuration decides only what a party chooses among what the domain accepts.

Separable units for parallel work: each new scheme in `hw-crypto` with its vectors, after the crate decision; the retirement change in `quantum_day.rs`; the benchmark dimension. Shared wiring that stays serial: `Cargo.toml` and `Cargo.lock`, `alg.rs`, `config.rs`, `reject.rs`, `genesis.rs`, the compose files, `preflight.sh`, `demo.sh`, `docs/CLAIMS.md`, `CHANGELOG.md`.

## 5. Data and configuration

Existing keys stand. `algs.root`, `algs.lane` and `algs.static_lane` accept the new identifiers. New keys, each with a default in `config.rs` and an `HW_*` name forwarded by every compose file:

| Key | Default | Note |
|---|---|---|
| `algs.profile` | `default` | `default` or `cnsa`. Sets the default of every `algs.*` key below and above to the profile's row in PROTO §3; a key set explicitly wins |
| `algs.ordering` | by profile | Sequencer: `ml-dsa-65` or `ml-dsa-87` |
| `algs.governance` | by profile | Sequencer: `ml-dsa-65` or `ml-dsa-87` |
| `algs.seal` | by profile | Sequencer: `x25519+ml-kem-768` or `p384+ml-kem-1024` |
| `genesis.version` | `1` under `default`, `2` under `cnsa` | Sequencer: `1` or `2`. Must be `2` when any chosen algorithm is not available to a version-1 genesis; the sequencer refuses to start otherwise, with a message naming the key |
| `genesis.root_algs`, `genesis.chain_algs`, `genesis.static_algs` | by profile | Sequencer, version 2 only: comma-separated identifiers. `default`: the lists PROTO §12 gives for version 1. `cnsa`: `ml-dsa-87`; `p384`; `ml-dsa-87` |

`limits.max_record_bytes` must admit the largest record under the `cnsa` profile: a `Reclaim` on an `ml-dsa-87` lane nesting two evidence bundles attested with ML-DSA-87. Measure it and apply the rule 0.3 SPEC section 5 gave.

Committed data files: vectors and `SOURCE.toml` entries for the new schemes; `crates/hw-ledger/tests/fixtures/batches-0.3.log` with its expected digests per domain, produced from the `v0.3.0` tag running S1, S15 and S19; bytes of a version-1 genesis, a `DomainLink` and a `Sealed` from the same tag; `docs/transcripts/S22.txt` to `S26.txt`; new rows in `docs/bench/thresholds.toml`.

## 6. Interfaces

### 6.1 Crate decision

Phase 0 opens with a spike in the manner of 0.1's `P0-crypto-crates.md`: for ECDSA and ECDH on P-384, ML-DSA-87, ML-KEM-1024 and AES-256-GCM, name the crate and exact version, confirm it builds under the workspace toolchain with `--locked`, passes one published vector, has no `unsafe` the workspace rules forbid, and is license-compatible with Apache-2.0 under `check-deps.sh`. ⚠️ ASSUMPTION: the crate families 0.1 chose already provide ML-DSA-87 and ML-KEM-1024 as parameter sets, and a sibling crate of the P-256 one provides P-384. If a scheme has no acceptable crate, the spike says so, that scheme's tasks are marked blocked, and the flight continues with the rest; do not vendor or write an implementation.

Record in the spike which of these implementations document constant-time behavior and which do not. That table goes into the guide's cryptography page verbatim.

### 6.2 Vectors

Known-answer tests from published sources, with `SOURCE.toml` provenance and `check-vectors.sh` coverage as 0.2 established: ECDSA P-384 with SHA-384 signature verification and deterministic signing; ECDH P-384; ML-DSA-87 key generation, signing and verification; ML-KEM-1024 key generation, encapsulation and decapsulation; AES-256-GCM. Use the sources 0.2 pinned (the ACVP server repository at a pinned commit, RFC Editor texts) wherever they carry the scheme.

Lane key derivation for `p384` (PROTO §4.5) has no published vector. Give it known-answer tests computed by a second implementation written in the test from PROTO §1 and §4.5 without calling the code under test, and a test that `sk` is in range and non-zero for 10,000 consecutive indexes.

### 6.3 Ledger

Tests, each named for its rule:

- `E_ALGORITHM`: a registration, a `Chain` delegation and a `Static` delegation each with an algorithm the genesis does not list; on a version-1 genesis, each identifier added in 0.4.
- Retirement: each acceptance condition of PROTO §9; replacement of a pending time in both directions; `E_DUPLICATE` once retired; a record naming two algorithms of which one is already retired is rejected whole and changes nothing.
- "Quantum day effective" is false while any accepted classical algorithm is not retired, and true on a version-2 genesis whose `chain_algs` is empty from genesis.
- PROTO §15.2 step 6 fires on a full quantum day and does not fire on a sunset that leaves one classical algorithm in service.
- Version freeze (principle 29): the three byte fixtures; the 0.2 and 0.3 logs replay.
- `domain_id` of a `Genesis2` has a known-answer test by a second implementation, and differs from the version-1 identifier of a genesis with the same shared fields.
- Canonical lists: a `Genesis2` with an unsorted or duplicated algorithm list fails to decode (`E_MALFORMED` where an envelope carries it, a start-up error at the sequencer).
- The `Reject` enum has 29 codes; the pinning test is updated in the task that adds `E_ALGORITHM` and nowhere else.

### 6.4 Simulation

Half of every run's seeds build their domains on version-2 genesis with a seed-chosen subset of algorithms; the model learns `DomainParams` the way a participant does. New workload kinds: sunset one algorithm, reschedule a pending sunset, delegate on each accepted algorithm, attempt a delegation on an algorithm the domain does not accept. New invariants:

| Id | Invariant |
|---|---|
| I13 | Nothing a domain accepts is authorized, rooted or attested under an algorithm its genesis does not list |
| I14 | After an algorithm's retirement time no accepted entry is authorized on a lane of that algorithm, and every entry accepted before it stays accepted on replay |

I5 is restated in terms of retirement and keeps its id. Sabotage tests: an `Applier` that skips the `E_ALGORITHM` check trips I13; one that treats a sunset of one algorithm as retiring all trips I7; one that ignores retirement trips I14.

### 6.5 Benchmarks

Profile becomes a dimension of the existing measurements. `bench.sh` runs each measurement for `default` and for `cnsa`; `hw-bench median`, `check` and `evidence` carry the profile in the key (`sizes.cnsa.envelope`, `e2e.cnsa.p384.tps`). Existing keys keep their names and mean `default`.

- Sizes, gated exactly: for `p384` lanes the core (177), authorization and envelope; for `ml-dsa-87` `Static` lanes the same three; a delegation under an `ml-dsa-87` root; a batch attestation; a `Sealed2` overhead; an evidence bundle; `Unassign`, `Assign` and `Reclaim` envelopes on the `cnsa` profile; a `Genesis2`.
- Primitive cost: sign and verify for P-384 and ML-DSA-87; encapsulate and decapsulate for both sealing sets; single-use key derivation for P-384.
- In-process validation and end-to-end throughput and latency for `p384` lanes and for `ml-dsa-87` `Static` lanes, through the single load driver 0.3 established.
- `docs/bench/RESULTS.md` gains one comparison table: for each of `default` (P-256), `default` with Ed25519 lanes, `cnsa` (P-384), direct ML-DSA-44, direct ML-DSA-87 and direct Falcon-512: envelope bytes, envelope relative to `default`, storage per day at 10,000 transactions per second, in-process validations per second, lane sign and verify time. It states the machine, the commit and that each cell is a median of three runs.
- A second table for after quantum day: authorization and envelope bytes on `ml-dsa-44`, `ml-dsa-65` and `ml-dsa-87` lanes.

`evidence.sh` exports both tables to `out/evidence/` as Markdown and as CSV.

### 6.6 Claims, README, guide, changelog

Claims from the next free id for every new property and number. New limitation claims for each PROTO §13 addition. The README gains a "Profiles" section with the comparison table's headline rows and the sentence about `H` from section 2. Guide: the cryptography, identity-and-lanes, quantum-day, limitations and running pages are updated; one new page on profiles and algorithm sunset, with a `sequenceDiagram` for a sunset; the glossary gains profile, algorithm sunset, retirement time, confluence and watershed, and "shared domain" becomes a pointer to confluence. `docs/figures/` gains `algorithm-sunset.mmd`, and `network-topology.mmd` relabels the shared domain as a confluence. `CHANGELOG.md` gets `## [0.4.0]` with `Breaking: no` if a 0.3 deployment runs unchanged on 0.4 binaries and `Breaking: yes` otherwise, with the reason. Workspace version `0.4.0`.

### 6.7 The explainer site

`walkthrough/` (`index.html`, `app.js`, `style.css`) is a static page published by hand through `walkthrough.yml`. It was not updated for 0.3. This flight edits only those three files and one test, and keeps the page's plain voice, its scroll scenes, its phone layout and its accessibility labels.

- Catch-up for 0.3: one scene in which independently governed domains link and a contract moves from one to another, using "federated" as PROTO §14.1 and the guide define it.
- For 0.4: the signature-size bars gain P-384 and ML-DSA-87; one scene says that each domain chooses its own algorithms, that a profile is only a convenience of configuration, that `H` does not change, and that a domain can retire one curve and keep another. The profile is described only as following the CNSA suites' signature and key-establishment choices.
- Every number the new or changed parts show comes from `docs/CLAIMS.md` or `docs/bench/RESULTS.md` and sits in an element carrying `data-claim="C-nn"`. A test in `crates/hw-crypto/tests/repo_docs.rs` (a directory that triggers no compose run) fails when a `data-claim` names a claim that does not exist, when the number shown is not in that claim's text, when the page holds the retired working title or the word "contemporary", or when it names a network, a company or a production ledger.
- American English throughout.
- The page is published only by the owner after the merge, with `gh workflow run walkthrough.yml --ref main`.

## 7. Commands

The commands of 0.3 SPEC section 7 stand unchanged. Additions:

- `demo.sh` chooses among three compose topologies by scenario id; `demo.sh all` runs S1 to S26.
- `hw quantum-day schedule` and `hw governance quantum-day` gain `--algs <list>` (names such as `p256,ed25519`, or identifiers). Its default is every classical algorithm in the target domain's `DomainParams`, which on a version-1 genesis is `p256` and `ed25519`, so 0.3 invocations behave as before.
- `hw evidence verify` takes the ordering public key as before and infers the attestation algorithm from its length (1,952 bytes is `ml-dsa-65`, 2,592 bytes is `ml-dsa-87`); `--ordering-alg <name>` overrides it.
- `smoke.sh` also brings up `compose.cnsa.yaml` and checks that `hw status` on each participant reports the `cnsa` algorithms read from genesis.
- `recovery.sh` repeats its participant-restart case on the `cnsa` domain.
- `bench.sh --quick` runs both profiles; `hw-bench check` gates both.
- The mutation pass is re-run over the files this flight changes in `hw-ledger`, and `docs/testing/mutants.md` gains a 0.4 section.

Exit contracts with a broken-fixture test each: the sequencer's refusal to start on an inconsistent `genesis.version`; `hw-bench check` failing on a missing profile.

Host requirements as 0.3.

## 8. Phases

### Phase 0: crates, vectors, fixtures

The crate spike. The 0.3 fixtures (batch log, version-1 bytes), produced from the `v0.3.0` tag before anything else changes. Version, changelog entry, `CLAUDE.md` flight notes. Each new scheme in `hw-crypto` with its vectors.

Ends with: `./scripts/preflight.sh --quick` green; `docs/spikes/P0-crypto-crates-0.4.md` committed.

### Phase 1: the algorithm table and the ledger

Principle 26 clean-up if needed. `alg.rs` rows, roles and profiles. `Genesis2` and `DomainParams`. `E_ALGORITHM`. Per-algorithm retirement. `DomainLink2`. `Sealed2`. Every test of section 6.3. The simulation changes of section 6.4. The mutation pass.

Ends with: `./scripts/preflight.sh --quick` green and `./scripts/soak.sh` green.

### Phase 2: the network shell and scenarios

Configuration keys and profiles. Sequencer genesis selection. Participant and CLI reading `DomainParams`. `compose.cnsa.yaml` and overrides. S22 to S26 in process and in compose with goldens, coverage and negative controls. `smoke.sh` and `recovery.sh` additions.

Ends with: `./scripts/preflight.sh` green; S1 to S21 goldens untouched.

### Phase 3: numbers, claims, guide

The measurements of section 6.5, thresholds, one evidence run. Claims, README, guide, figures, `docs/api.md`, the explainer site (section 6.7). Then `fresh-clone.sh` and one CI dispatch.

Ends with: `./scripts/preflight.sh --bench` green, `./scripts/fresh-clone.sh` green and the dispatched run green, recorded in the last task's commit.

Where the planner's format asks for a manual check line, write `Manual check: none; covered by ./scripts/preflight.sh`.

### Later flights (not this one)

A wider hash, which changes every identifier. Root migration between algorithms, with root pre-rotation. Hardware security modules. A Daml-LF interpreter. A fault-tolerant ordering group with encrypt-then-order.

## 9. Open questions

1. **This spec was written before 0.3 landed.** Before planning, read `docs/flights/headwater-0-3/SUMMARY.md` and its Decisions. Where 0.3 settled something differently from what this spec assumes (file names, the reassignment journal, the load driver, config keys, the number of rejection codes), follow 0.3 as built and record the difference under Decisions. If 0.3 changed a protocol rule through its own question 1, stop and report before planning: `docs/protocol.md` here was amended from the 0.3 draft and may need the same change.
2. **A protocol rule turns out to be wrong or ambiguous.** As 0.3 SPEC question 1: do not edit `docs/protocol.md`; implement the reading that keeps PROTO §15.4 and the version freeze true, record it, and list it as a spec issue.
3. **Low-S for P-384.** PROTO §3 requires low-S signatures as for P-256. If the chosen crate does not normalize, normalize in `hw-crypto` and reject high-S on verification, with tests for both.
4. **`to_scalar` for P-384.** PROTO §4.5 expands the hash to 48 bytes and retries on an out-of-range value. If the chosen crate offers a documented wide reduction that is easier to get right, keep the PROTO method anyway, since participants on other implementations must derive the same keys only for their own lanes and the method is already fixed in the protocol.
5. **AES-256-GCM nonce.** `Sealed2` carries a random 12-byte nonce under a key that is fresh per submission, so nonce reuse cannot occur across submissions. Do not add a counter.
6. **Benchmark run time.** Two profiles roughly double `bench.sh`. If the full run exceeds the 0.3 time budget by more than half, halve `bench.duration_secs` for the `cnsa` profile through its config key in `bench.sh`, record it, and state it under the results table.
7. **A version-2 genesis with an empty `chain_algs`.** Allowed: a domain that never accepts a classical lane. The quantum day is effective from genesis and no quantum-day record is ever valid on it (`E_BAD_ARGS`). Add a test; no scenario.

## 10. Decisions made before the flight

Made by the owner after 0.3 landed. The planner records each under Decisions in `PLAN.md`, does not reopen them, and writes no task that leaves one for a person.

### 10.1 0.3 as built (answers question 1)

- 0.3 changed no protocol rule. Its fifteen spec issues were readings, and it did not edit `docs/protocol.md`. The stop condition of question 1 does not apply.
- Where this spec assumed otherwise, 0.3 as built wins: 28 `Reject` codes before `E_ALGORITHM` (29 after); `Scenario` topologies `single`, `network` and `compose-only`; domains `coop`, `bank` and `main`; `NetEnv` and `NetTamper`; the reassignment journal states `Started`, `Unassigned`, `Assigned`, `Refused`, `Reclaimed`, `Failed`; `hw-bench thresholds --only <prefix>`; the `figures` row of `preflight.sh`; claims up to C-85, so the next is C-86; guide pages up to 21, so the profiles page is `22-…`; `bench.reassign_count` is 400 in `config.rs`.

### 10.2 Corrections made to the two owner documents

The copies of `docs/protocol.md` and `docs/scenarios.md` that this spec was written against had dropped a few lines 0.3 settled late. They were restored before the flight, and only 0.4 additions differ from 0.3 as built: the paragraph after rule 12 that exempts the authorizations of an `Assign` from rule 11; the clause of §15.2 step 6 that covers the `Assign` submission's own authorizations; the last sentence of §15.3 step 2; the first bullet of §16; the setup of S14, the actor of the second action of S15, and the two actions and expectations of S19 about the refused assign and the reclaim. If any code, test or golden of 0.3 disagrees with the documents, 0.3 as built wins (principle 29).

### 10.3 Decisions

- **D1. Algorithm identifiers.** `u8(alg)` appears in hashed bytes, so the numbers are fixed here. The nine rows of 0.3 keep 0 to 8. The new rows take the next unused index in the order the new rows appear in PROTO §3, left to right where a cell lists two: 9 `ml-dsa-87` party root; 10 `p384` Chain lane; 11 `ml-dsa-65` Static lane; 12 `ml-dsa-87` Static lane; 13 `ml-dsa-87` ordering attestation; 14 `ml-dsa-87` governance; 15 `p384+ml-kem-1024` sealing. The identifier names a (role, scheme) row, as the existing 5, 6 and 7 do, so the same scheme has one identifier per role it can play. The table lives in `alg.rs` and the guide's cryptography page; a known-answer test pins each number.
- **D2. An algorithm sunset and `Assign` (question 2 applies; `docs/protocol.md` is not edited).** PROTO §6.1 exempts the authorizations of an `Assign` from rule 11, and §15.2 step 6 refuses only on a `PqOnly` link or an effective quantum day. With per-algorithm retirement, an `Assign` authorized on a lane of a retired algorithm would be accepted whenever the quantum day is not effective, which breaks I14 and breaks the claim that an `E_QUANTUM_DAY` outcome on an `Assign` proves the target recorded `Refused`. Implement this reading: step 6's gate also fires when any authorization of the `Assign` submission is on a lane whose algorithm is retired on this domain at `t`; it then records `Refused` and the outcome is `E_QUANTUM_DAY`, exactly as for an effective quantum day. Tests named `rule_15_2_06_…` cover an `Assign` on a retired lane while another classical algorithm stays in service (refused, reclaimable) and on the surviving lane (accepted); the simulation's I14 covers it too. List it as a spec issue for the owner, who either amends §15.2 step 6 or keeps the reading.
- **D3. A rejected assign is not resent.** The orchestrator's behavior for an assign rejected with a code other than `E_UNKNOWN_PARTY` or `E_QUANTUM_DAY` stays as 0.3 built it, because changing it would change the S21 golden. The guide's page on reassignment already states it; add one limitation claim if none covers it.
- **D4. Canton.** `docs/guide/15-prior-art.md` credits Canton, as 0.3 SPEC 6.10 required. `CLAUDE.md` states the exception. A reviewer does not raise it.
- **D5. Benchmark hosts.** The first task of Phase 3 re-baselines every threshold key (`[sizes]`, `[full]`, `[quick]`, `[timings]`, `[machine]`) on the build host with the full `bench.sh`, records the machine in `docs/bench/RESULTS.md` (replacing "Machine: unknown") and in `thresholds.toml`, and says in its commit body which claims keep their older host's numbers. Every table that compares profiles uses one host's numbers only.
- **D6. The explainer site.** This flight updates it (section 6.7) and does not publish it. Publishing is a one-line step for the owner after the merge.
- **D7. Golden protection.** The first task of Phase 0 after the spike extends the refusal list of `bless-transcripts.sh` from S1 to S12 to S1 to S21, with its exit-contract test updated.
- **D8. `CLAUDE.md`.** The 0.4 notes and the corrections of the stale 0.3 lines are already committed. The "`CLAUDE.md` flight notes" of Phase 0 are met; the planner reads the file from disk, extends it only where this spec adds a rule, and never rewrites what is there.
- **D10. `main` is red when the flight starts.** As in 0.3, the amended documents break tests that compare them with the code: the scenario coverage test (S22 to S26 have no code), the guide test (new codes, tags and §13 limitations the guide does not yet cover), the README limitation table (PROTO §13 has two new entries), and the `Reject` vocabulary test (PROTO lists 29 codes, the enum has 28). The first task makes the baseline green with interim lists that carry a self-check which fails once an entry is no longer needed, in the manner of 0.3's `NOT_YET_BUILT` and `PENDING_GUIDE_SECTIONS`, and the tasks that build each thing remove its entry. It adds nothing else and weakens no test.
- **D9. Owed checks from 0.3.** Reading `docs/spikes/daml-lf.md` and looking at the figures are not carried into 0.4. The figures are covered by `./scripts/figures.sh` and `check-docs.sh`.
- **D11. How a genesis says which version it is.** Never inside its canonical bytes, because a version-1 genesis is frozen. `GET /v1/genesis` serves a version-1 genesis and answers 404 on a version-2 domain; `GET /v1/genesis2` serves a `Genesis2` and answers 404 on a version-1 domain. A client asks `/v1/genesis2` first and falls back to `/v1/genesis`. Wherever a genesis is stored or exported on its own (sequencer and participant data directories, `hw` export commands), a version-2 genesis has its own file name, and the planner applies the rule to every such place. `state_digest` does not include retirement times or any other algorithm state; I14 is checked by replay.
- **D12. Which sealed form a domain accepts.** A `Sealed` is posted to `POST /v1/submit` with content type `application/x-hw-sealed`, as today; a `Sealed2` with `application/x-hw-sealed2`. The ordering service accepts exactly the form that matches its genesis version, a `Sealed` on version 1 and a `Sealed2` on version 2, and refuses the other before ordering, with the same refusal as a `Sealed2` whose `alg` is not the genesis `seal_alg`. A `Sealed2` for `x25519+ml-kem-768` uses ChaCha20-Poly1305 with its 12-byte nonce and the version-2 key derivation; one for `p384+ml-kem-1024` uses AES-256-GCM.
- **D13. Where `E_ALGORITHM` sits in the order of checks.** For a registration: after decoding and `E_WRONG_DOMAIN`, before `E_BAD_ROOT_SIGNATURE` and `E_DUPLICATE_PARTY`. For a delegation: after `E_UNKNOWN_PARTY` and `E_WRONG_DOMAIN`, before `E_BAD_ROOT_SIGNATURE`. Each has a test named for the order.
- **D14. Link state keeps the peer's ordering algorithm** beside its key, taken from the peer genesis at link time; for a `DomainLink` written by 0.3 it is `ml-dsa-65`. Evidence from a peer is verified under that algorithm.
- **D15. A participant never changes a configured algorithm silently.** If `algs.root` (or a lane algorithm) is not one the domain accepts, the registration or delegation is sent as configured and the ledger answers `E_ALGORITHM`, as S23 expects.
- **D16. American English** in every sentence, comment, commit message and document this flight writes (behavior, normalize, license, honor). Names fixed by a standard, such as the SPDX `License-Identifier`, are kept.

### 10.4 Planning guidance for the length of the flight

A task's verification takes about fifteen minutes whatever its size, and 0.3's 75 tasks ran about 24 hours, almost all of it waiting on commands. So:

- Aim for 40 to 50 tasks. Combine a type, its tests and its guide line into one task wherever a single verify can cover them; the rule that tests ship with the code stands.
- Use streams. After one serial task that adds the dependencies, module declarations and registry entries, run the P-384, ML-DSA-87 and ML-KEM-1024 with AES-256-GCM schemes as parallel streams touching only `hw-crypto` files and vector directories. Run the guide pages, figures and spike report as a stream in Phase 3.
- Give a compose-based `extraVerify` a `from` task so it starts when a task can change scenario behavior, not before. Do not weaken a phase-end gate.

### 10.5 Halts, and what stays human

A task blocks only when: no acceptable crate exists for a scheme (section 6.1); a protocol conflict cannot be settled by question 2 or D2; Docker is not running; the push fails because the signing agent is locked, which is logged and not worked around. Nothing else halts. The summary's list of what a human still owes holds only the merge, the tag and the release, publishing the explainer site, the paper's own text, and the owner's decision under D2.

## Appendix: mockups and fixtures

- `docs/protocol.md`: the normative protocol, version 0.4. Amended before the flight; unchanged by it.
- `docs/scenarios.md`: scenarios S1 to S26. S22 to S26 were added before the flight; unchanged by it.
- `docs/flights/headwater-0-3/`: the 0.3 spec, plan, constraints and summary this flight builds on.
