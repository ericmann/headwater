# Headwater 0.3 — Specification

Version: 0.3 Status: draft

The Kūkulu planner reads this file in full and derives the build plan from it. `docs/protocol.md` is the normative protocol; this file cites it as `PROTO §n` and does not restate it. `docs/scenarios.md` lists the demo scenarios. Releases 0.1 and 0.2 are tagged; their specs, plans, reviews and summaries are archived in `docs/flights/headwater/` and `docs/flights/headwater-0-2/` and cited here as `0.1 SPEC`, `0.2 SPEC`, `0.2 SUMMARY` and so on.

This is a protocol flight. `docs/protocol.md` and `docs/scenarios.md` were amended by the owner before the flight started: PROTO §14 to §16 are new, and §1, §5, §6, §7, §10 and §13 carry additions. The flight implements them. It does not edit either file except through section 9, question 1.

## 1. Overview

Headwater 0.2 is one domain: one ordering service, one record time, one contract store. Headwater 0.3 makes it a network of domains. A group runs a **tributary domain** for its own members; several groups link their domains to a **shared domain**; a party keeps one post-quantum identity across all of them; and a contract moves between linked domains by **reassignment**, proved by the source domain's post-quantum attestation and by nothing classical. Done means: `./scripts/demo.sh all` passes S1 to S21, with S1 to S12 unchanged down to their golden transcripts; a credit-union member on one tributary domain settles atomically against a bank customer from another on the shared domain (S18); domains that reach quantum day at different times neither lose a contract nor accept a classically authorized import (S19); the multi-domain simulation holds the invariants of section 6.6; the benchmark comparison that 0.2 left uneven is made even (section 6.8); and `./scripts/preflight.sh` proves all of it on a clean machine.

Two smaller pieces ride along. The k-of-n pattern that 0.1 built as `Proposal` gets its name, **accumulating authorization**, a `Renew` choice and its own scenario (section 6.4). And a spike establishes what it would take to read Daml-LF packages in Rust (section 6.11), because the network's contract layer is meant to be Daml the format, taken as an upstream dependency, without the JVM, Nix or Canton.

## 2. Goals and non-goals

- Goal: PROTO §14 implemented: `DomainLink` records, per-domain link state, the `hw/domain-link/v1` signing input.
- Goal: PROTO §15 implemented: `Unassign`, `Assign`, `Reclaim`, the `outbound` and `inbound` maps, `reassigners` on every template, the three new rejection codes.
- Goal: PROTO §16 implemented and shown: staggered quantum days (S19) and one command that proposes a single effective time to several domains.
- Goal: PROTO §10 additions implemented: `Proposal.Renew`, the `Swap` template.
- Goal: a participant follows one or more domains, keeps one root per party and separate lanes per domain, and completes a reassignment it started even across a restart (S17).
- Goal: a network topology in compose with three domains and three participants (section 4), beside the 0.1 topology, which stays.
- Goal: scenarios S13 to S21 automated with golden transcripts, expectation coverage and a negative control each, to the standard 0.2 SPEC section 6.4 set.
- Goal: `hw-sim` drives a multi-domain network with reassignment faults and checks invariants I9 to I12 (section 6.6).
- Goal: benchmark measurements for reassignment and for domain scaling, with exact size gates (section 6.7).
- Goal: the end-to-end benchmark drives every mode through one code path, so that its rows can be compared (section 6.8).
- Goal: claims, guide, README, API reference, changelog and evidence export cover everything above (sections 6.9 and 6.10).
- Goal: the guide's diagrams for the network are also exported as standalone figures, PDF and PNG, for the white paper to include (section 6.10).
- Goal: a written answer, with a working reader behind it, to "can Headwater load a Daml-LF package without the JVM" (section 6.11).
- Non-goal: any change to the encoding or meaning of a 0.1 record, rule or rejection code. PROTO §4, §8, §9, §11 and §12 are untouched. `BatchHeader` and `state_digest` keep their definitions byte for byte. A batch log written by 0.2 replays under 0.3 to the same digests, and a test proves it against a committed 0.2 log.
- Non-goal: changing S1 to S12, their `Expect:` lines or their golden transcripts. A task that finds it must change one stops and reports a spec issue.
- Non-goal: a Daml interpreter, a contract language or a VM. Templates stay native Rust in this flight. The spike reads packages; it does not execute them.
- Non-goal: verifying a peer domain's history (PROTO §14.3), recovering a contract from an unlinked target (PROTO §15.5; S21 demonstrates the limitation and no task may make it go away), ordering-key rotation, pruning of `outbound` and `inbound`.
- Non-goal: sub-transaction privacy or any payload confidentiality. Every participant of a domain still sees every contract on it; what 0.3 adds is that a participant sees only the domains it follows.
- Non-goal: closing the S12 gap, a fault-tolerant ordering group, root rotation. As 0.2.
- Non-goal: the validator-side pipelining detection of `docs/spikes/pipelining.md`.
- Non-goal: a network-wide governance body, a domain registry or discovery service, fees, routing across more than the hops a caller names.
- Non-goal: extending the video storyboard or the tour. `hw tour build` keeps working on the 0.2 storyboard.
- Non-goal: reading or writing the white paper or the blog series.
- Non-goal: CI on every push, a web UI.

## 3. Engineering principles

Principles 1 to 20 of 0.1 SPEC section 3 and 0.2 SPEC section 3 stand, and every constraint in `docs/flights/headwater-0-2/kukulu.json` carries over with its fixtures. New rules:

21. **No clock crosses a domain.** No code compares, subtracts or orders record times taken from two different domains. Under `crates/hw-ledger/src/` the only use of a foreign record time is as bytes inside `reassignment_id`. Reviewer-enforced, with a test that the reassignment rules give the same outcomes when the source domain's clock is shifted by a year.
22. **A domain is a value, not a global.** Ledger state, lane state, keystore lanes, batch logs and HTTP clients are keyed by `domain_id`. Under `crates/` no `static` or `OnceLock` holds a domain id, a sequencer URL or a ledger state. The single-domain entry points of 0.2 remain as thin wrappers over the keyed ones.
23. **Old goldens are the regression test.** S1 to S12 run on the 0.1 topology from `deploy/compose.yaml` and in process, and their goldens under `docs/transcripts/` are not blessed again in this flight. `bless-transcripts.sh` refuses ids S1 to S12 unless given `--allow-legacy`, and no task passes that flag.
24. **Evidence is verified where it is used.** `Assign` and `Reclaim` verify their bundles inside `apply`, in the pure ledger crates, with the same function `hw evidence verify` calls. There is no "trusted because the participant checked it" path.
25. **Spikes do not ship.** Code under `spikes/` is outside the Cargo workspace, is not built by any verify command or image, and nothing under `crates/` depends on it. Its findings are a document.

## 4. Architecture

The workspace, crate responsibilities and import rules of 0.1 SPEC section 4 and 0.2 SPEC section 4 stand. Changes:

| Path | Responsibility |
|---|---|
| `crates/hw-types/` | `DomainLink`, the three new `Command` variants, the three new `Reject` codes, the new tags, `Contract` digest. New variants are appended (PROTO §5) |
| `crates/hw-ledger/src/links.rs` | PROTO §14.2: link records and link state |
| `crates/hw-ledger/src/reassign.rs` | PROTO §15: unassign, assign, reclaim, the two maps |
| `crates/hw-contracts/` | `reassigners` on the template trait; `Proposal.Renew`; `Swap` |
| `crates/hw-sequencer/` | Unchanged in behaviour. One process is one domain. Reads its domain label from config |
| `crates/hw-participant/` | Follows the domains in `participant.domains`. One ledger state, batch log and lane set per domain; one keystore of roots. `src/reassign/`: the orchestrator and its journal (section 6.3) |
| `crates/hw-cli/` | `--domain` on every command that touches a ledger; `hw links`, `hw link`, `hw reassign`, `hw reassignments`, `hw reclaim`; `hw governance quantum-day --domains`; scenarios S13 to S21 under `src/demo/` |
| `crates/hw-adversary/` | The cross-domain key reuse attempt of S13 and the forged evidence of S16 |
| `crates/hw-sim/` | Multi-domain model, workload kinds, faults and invariants (section 6.6) |
| `crates/hw-bench/` | Section 6.7 and 6.8 |
| `deploy/compose.network.yaml` | The network topology below |
| `docs/figures/` | Mermaid sources for the exported figures (section 6.10) |
| `scripts/figures.sh` | Renders `docs/figures/*.mmd` to `out/figures/` |
| `spikes/daml-lf/` | Section 6.11. Not a workspace member |
| `docs/spikes/daml-lf.md` | The spike's report |

Network topology (`deploy/compose.network.yaml`), one bridge network:

| Service | Role |
|---|---|
| `sequencer-coop`, `sequencer-bank`, `sequencer-main` | One ordering service per domain. `coop` and `bank` are tributary domains, `main` is the shared domain. Each has its own genesis and its own governance members |
| `participant-a` | Follows `coop` and `main`. Hosts parties CU and M |
| `participant-b` | Follows `bank` and `main`. Hosts parties BK and K |
| `participant-c` | Follows `main` only |
| `demo` | One-shot runner; holds every domain's governance member keys in its volume |

Links are not part of genesis. The demo runner establishes them through governance at the start of each network scenario (S14 starts with none).

Separable units for parallel work: `links.rs` and `reassign.rs` after the type task; `Proposal.Renew` with S20, which touches no network code; the section 6.8 parity work, which touches only `hw-bench`; the Daml-LF spike; the guide pages. Shared wiring that stays serial: the workspace `Cargo.toml` and `Cargo.lock`, `config.rs`, `reject.rs`, `tags.rs`, both compose files, `scripts/preflight.sh`, `scripts/demo.sh`, `docs/CLAIMS.md`, `CHANGELOG.md`.

## 5. Data and configuration

The config tables of 0.1 SPEC and 0.2 SPEC section 5 stand. New keys, each with a default compiled into `config.rs` and an `HW_*` name forwarded by both compose files:

| Key | Default | Note |
|---|---|---|
| `domain.label` | `headwater` | Sequencer: the `domain_label` it writes into genesis. 0.2 hardcodes `"headwater"` in `crates/hw-sequencer/src/core.rs`; this key replaces it |
| `participant.domains` | empty | Comma-separated `label=url` pairs. Empty means one domain at `HW_SEQUENCER_URL`, exactly as 0.2 |
| `link.inbound` | `any` | Policy `hw link` writes when none is given: `any` or `pq-only` |
| `reassign.wait_ms` | 5000 | ⚠️ ASSUMPTION. How long the orchestrator waits for the unassign to appear in a batch before it reports the reassignment as pending. It never abandons one |
| `bench.domain_sweep` | `1,2,3` | Domain counts for the scaling measurement |
| `bench.reassign_count` | 200 | ⚠️ ASSUMPTION. Round trips per reassignment measurement; tune so the full measurement takes about a minute |
| `sim.domains` | 3 | Domains in a simulated network |

`limits.max_record_bytes` must admit a `Reclaim` envelope on an ML-DSA-44 lane, which nests two evidence bundles. The first task that builds one measures it; if the default is too small, raise the default to the next power of two above twice the measured size, record the measurement under Decisions, and add a claim.

Debug switch, read from the environment like `HW_DEBUG_DROP`: `HW_DEBUG_REASSIGN_PAUSE` (S17).

Participant data directory: one subdirectory per `domain_id` (hex) holding that domain's `batches.log` and lane state, plus `reassign.journal` at the top. A 0.2 data directory with a single `batches.log` at the top is read as that domain's directory without migration.

Committed data files: `docs/transcripts/S13.txt` to `S21.txt`; `crates/hw-ledger/tests/fixtures/batches-0.2.log`, a batch log produced by the `v0.2.0` tag running S1, S5 and S10, with its expected final `state_digest`; new rows in `docs/bench/thresholds.toml`; `docs/figures/*.mmd`.

## 6. Interfaces

### 6.1 Ledger (PROTO §14, §15)

The rules are the protocol's. What this section adds is how they are tested.

- One test per numbered step of PROTO §14.2, §15.1, §15.2 and §15.3, named for the rule (`assign_step_3_replay`, `unassign_step_4_not_reassignable`), each asserting the rejection code and that no state changed, except `assign_step_6_refused`, which asserts the one state change the protocol allows.
- Order tests: for each pair of adjacent steps in §15.2, an input that violates both yields the earlier step's code.
- `reassignment_id` and `contract_digest` have known-answer tests with vectors committed beside them, computed by a second implementation written in the test from PROTO §1 and §15 without calling the code under test.
- Round trip: unassign on S, assign on T, unassign on T, assign on S returns a contract equal to the original, and the two reassignment ids differ.
- Appended variants: a test encodes one value of every 0.1 `Command` and `Envelope` variant and compares against bytes committed from the `v0.2.0` tag.
- 0.2 log replay: `batches-0.2.log` replays to its committed digest.
- Quantum-day gate: with a quantum day effective on the target, an `Assign` authorized from a `Chain` lane is rejected `E_QUANTUM_DAY`, records `Refused`, and the owner can then reclaim; no other `E_QUANTUM_DAY` outcome on an `Assign` exists. A test builds an `Assign` rejected by any other code and shows `Reclaim` refuses its evidence.
- Scope: a lane scoped to `templates = ["Iou"]` with `max_amount = 50` cannot unassign, assign or reclaim an `Iou` of 100 (`E_OUT_OF_SCOPE`).
- The `Reject` enum has 28 codes; the test that pins the count and the strings against PROTO §6.3 is updated in the task that adds them, and nowhere else.

### 6.2 Participant API and CLI

Every 0.2 route keeps its path and meaning and acts on the participant's only domain; when the participant follows several, a route that needs a domain and is given none answers 400 with the list of labels. Each such route accepts `?domain=<label or hex id>`. New routes, documented in `docs/api.md` and checked by the guide tests as 0.2 routes are:

| Route | Purpose |
|---|---|
| `GET /domains` | Label, `domain_id`, head height and `state_digest` per followed domain |
| `GET /links?domain=` | Link state of a domain |
| `GET /reassignments?domain=` | `outbound` and `inbound` of a domain, plus this participant's journal entries touching it |
| `POST /reassign` | `{ contract_id, from, to, party }`: starts the orchestrator; answers with the journal entry |
| `POST /reclaim` | `{ reassignment_id, party }` |

CLI: `hw domains`; `hw links --domain`; `hw link --domain <d> --peer <genesis file or sequencer url> [--inbound any|pq-only] [--unlink]`, which collects approvals from the governance keys it is given, as `hw governance quantum-day` does; `hw reassign --contract <id> --from <d> --to <d> --party <p>`; `hw reassignments --domain`; `hw reclaim`; `hw governance quantum-day --domains <d1,d2,...> --effective <t>`, which submits one record per domain, each approved by that domain's members, and prints one line per domain. `hw evidence verify` gains `--ordering-pk <file>` so a bundle can be checked with nothing but a key (S15).

Exit contract: `hw reassign` exits 0 only when the assign is `Accepted`; 3 when the unassign was accepted and the assign is pending or was rejected, printing the reassignment id and the code; 1 otherwise.

### 6.3 Reassignment orchestrator

`hw-participant` drives a reassignment as a small state machine with a journal entry per reassignment: `Started` (unassign submitted), `Unassigned` (accepted at a known height; evidence built and stored in the entry), `Assigned`, `Refused`, `Reclaimed`, `Failed(code)` (the unassign was rejected). The journal is appended and fsynced before each submission that the next state depends on. On start the participant resumes every entry in `Started` or `Unassigned`: for `Started` it looks for the unassign in the source's log before deciding anything; for `Unassigned` it submits the assign. Submitting an assign twice is safe (PROTO §15.2 step 3), and the orchestrator treats `E_REPLAY` on resume as "already done" after confirming the contract is active on the target.

It retries an assign rejected with `E_UNKNOWN_PARTY` only when asked. It never reclaims on its own. The lane it uses on each domain follows the 0.2 holder rule.

`recovery.sh` gains the S17 sequence against compose, and a second case: sequencer `main` restarts between unassign and assign.

### 6.4 Accumulating authorization

PROTO §10 names the pattern and adds `Renew`. The flight renames nothing in code. It adds: the choice, with rule-named tests for both of its conditions; S20; a glossary entry and a guide page (section 6.10) that walks the contract ids of S20 step by step and states what the pattern gives that a threshold signature does not (each approval separately ordered, time-stamped and provable; members on different lane algorithms; no key ceremony) and what it costs (one transaction per approver; the approval set is public to the domain); and a benchmark row for the bytes and wall time of a 2-of-3 and a 5-of-7 round (section 6.7).

### 6.5 Scenarios

S13 to S21 as written in `docs/scenarios.md`. S13 to S19 and S21 run on the network topology, both in process (an in-memory network of three domains built on the 0.2 in-process harness) and in compose; S17 is compose only, and its golden, coverage and negative control run against compose, with no in-process test; S20 runs on the 0.1 topology. Each gets a golden, expectation coverage and one negative control, by the 0.2 machinery. The normaliser gains tokens for domain ids and reassignment ids; domain labels print as written.

`demo.sh` chooses the compose file by scenario id and brings up only one topology at a time. `demo.sh all` runs S1 to S12 then S13 to S21.

### 6.6 Simulation

The `hw-sim` model, still written from PROTO without importing the ledger, gains domains. New workload kinds: link, unlink, relink, unassign, assign, reclaim, swap create, settle, renew, and registration relay. New faults: an assign dropped, duplicated, delayed past an unlink, or delivered to the wrong domain; a participant crash between unassign and assign; a quantum day landing on the target between the two. New invariants:

| Id | Invariant |
|---|---|
| I9 | A contract id is active on at most one domain |
| I10 | For every `reassignment_id` the target's decision, once made, never changes; and the source reactivated the contract only if that decision is `Refused` |
| I11 | Per issuer, `Iou` amounts summed over every domain's contract store and every undecided `outbound` entry equal issued minus redeemed in the model |
| I12 | After a domain's quantum day is effective, nothing it accepts was authorized classically, on that domain or, for an `Assign`, on the source; an `Assign` rejected `E_QUANTUM_DAY` always records `Refused` |

I1 to I8 hold per domain. Sabotage tests in the 0.2 style: an `Applier` that skips §15.2 step 3 trips I9; one that skips step 6 trips I12; one that reclaims on any rejection trips I10. `soak.sh` runs the multi-domain workload for half its seeds. The fixed seed list grows by at least 32 multi-domain seeds.

### 6.7 Benchmarks

New measurements in `docs/bench/RESULTS.md`, each from the median of three runs through `evidence.sh` as 0.2 measurements are:

- Sizes, gated exactly in `thresholds.toml`: canonical `DomainLink` record; `Unassign` envelope; evidence bundle of an unassign at batch sizes 1, 16 and 256; `Assign` envelope; `Reclaim` envelope; each for a P-256 lane and an ML-DSA-44 lane. Print the share of the `Assign` envelope that is the ML-DSA-65 attestation.
- Reassignment: round trips per second and p50 and p99 of unassign-submitted to assign-accepted, `coop` to `main`, for `bench.reassign_count` contracts, at the default batch interval.
- Domain scaling: aggregate accepted transactions per second with 1, 2 and 3 domains each under the 0.2 end-to-end workload, on one host. The results table states the core count and says in words that domains on one host share its cores, so the number is a floor on what separate hosts would give, not a prediction.
- Accumulating authorization: total envelope bytes and wall time for a complete 2-of-3 and 5-of-7 round.

`compose.bench.yaml` gains the extra sequencers behind a profile so the 0.2 measurements run unchanged.

### 6.8 End-to-end parity

0.2 RESULTS shows `e2e.headwater-p256` at several times the throughput of `e2e.direct-ecdsa`, though the in-process numbers for the two are within a few percent. A direct signature does less work than a lane, so the gap is almost certainly the harness. The first task of this unit finds the cause by reading and instrumenting `hw-bench`, and writes it to `docs/bench/e2e-parity.md`: for each mode, the number of client tasks, in-flight submissions per party, lanes per party, how the next submission is scheduled, and where the mode's code path leaves the shared one. Then:

- Every end-to-end mode is driven through one load-generator function with the same concurrency parameters, differing only in how an authorization is built and checked. A test asserts the driver parameters recorded in each mode's result are equal.
- Each `e2e.*` row in RESULTS carries those parameters.
- The measurement is re-run through `evidence.sh` and `thresholds.toml` is re-baselined for the `e2e.*` keys only, with the old and new medians side by side in `e2e-parity.md`.
- Claims that quote an `e2e.*` number are updated, and any claim the new numbers no longer support is rewritten to what they do support. A slower Headwater number is a result, not a defect.

If the cause is not the harness, `e2e-parity.md` says what it is, the rows keep their values, and the comparison claim is worded accordingly.

### 6.9 Claims, README, changelog

`docs/CLAIMS.md` gains a claim for every new property and number, from C-39 on, each tied to a test, a scenario assertion or a measurement. C-36 ("no cross-domain reassignment") is retired by marking it `superseded by C-nn`, not by deleting the row. New limitation claims for each PROTO §13 addition, and the README limitations test follows §13 as before. `README.md` describes the network topology and how to run S18. `CHANGELOG.md` gets `## [0.3.0]` with `Breaking: yes` (the participant data layout and API gain a domain dimension). Workspace version `0.3.0`.

### 6.10 Guide and figures

New guide pages, numbered after the existing ones and held to 0.2 SPEC section 6.11's rules and tests: domains and links; reassignment; quantum day across domains; accumulating authorization; running the network. Existing pages are updated where 0.3 changes a fact (`02-actors`, `05-submissions`, `06-ordering-and-evidence`, `07-contracts`, `08-quantum-day`, `09-adversary`, `10-limitations`, `11-running-and-operating`, `12-code-map`, `13-verification`, `15-prior-art`, `16-design-rationale`, the glossary). `15-prior-art` credits Daml for the signatory, controller and observer model and Canton for the unassign and assign vocabulary and the idea of a network of synchronization domains, and says in one paragraph each how Headwater differs: post-quantum roots with single-use classical lanes; ordering-attested evidence as the cross-domain proof; full replication inside a domain instead of sub-transaction privacy. `14-white-paper-map` maps the new pages.

Flows with a `sequenceDiagram`: link establishment; reassignment; refused reassignment and reclaim; the S18 settlement; an accumulating-authorization round.

Figures. `docs/figures/` holds one Mermaid source per figure, written to stand alone on a printed page: at most twelve nodes or seven participants, labels of at most five words, no colour that carries meaning, no reliance on a dark background. Required: `network-topology` (three domains, their participants and links), `identity-and-lanes` (one root, a lane per domain, a hash-committed key chain), `submission-lifecycle`, `reassignment`, `accumulating-authorization`, `quantum-day-staggered`. `scripts/figures.sh` renders each to `out/figures/<name>.pdf` (vector) and `out/figures/<name>.png` (at least 2000 pixels wide, white background) with the pinned `mermaid-cli` image the guide check uses, and fails if a source yields no output or an output smaller than one kilobyte. `evidence.sh` runs it and copies the results into `out/evidence/figures/`. `check-docs.sh` parses the sources.

### 6.11 Daml-LF spike

Question: can Headwater take Daml the format as an upstream dependency, reading compiled packages in Rust, with no JVM, no Nix and no Canton at build or run time?

Under `spikes/daml-lf/`, outside the workspace:

- `daml/`: Daml source for `Iou`, `Treasury`, `Proposal` (with `Renew`) and `Swap`, written to mirror `hw-contracts` choice for choice.
- A script that compiles them to a DAR inside a container using the upstream compiler release, pinned by version and digest, and commits the DAR with its SHA-256. ⚠️ ASSUMPTION: the compiler binary runs standalone without a JVM. If it does not, the report says so, the DAR is built with whatever the upstream release needs inside the container, and that dependency is the finding.
- A Rust reader that opens the DAR, decodes the Daml-LF archive from the upstream protobuf definitions (vendored at a pinned upstream commit with their licence file, generated at build time), and prints for each template: name, fields, signatory and observer expressions, and each choice with its controllers, consuming flag and the kinds of expression its body uses.
- A table comparing that output with the native templates' declarations.

`docs/spikes/daml-lf.md` reports: the Daml-LF version read and how stable its encoding is across upstream releases; which expression and update forms the four templates use, as a count against the forms the format defines; an estimate, in forms to implement, of an interpreter sufficient for these four templates and of one sufficient for the standard library; what Headwater's ledger would have to add that Daml assumes (contract keys, `fetch`, time, exceptions, interfaces); how `reassigners` and Headwater's authorization rules map onto Daml's; licences of everything vendored; and a recommendation with a proposed scope for a later flight. The report states facts it verified by running the reader, and marks everything else as unverified.

The spike has no verify command. Its acceptance is the report, the committed DAR and a transcript of the reader's output committed beside it.

## 7. Commands

The typecheck, lint, test and build commands of 0.2 SPEC section 7 stand unchanged, including the no-pipe form for a filtered test and for `mutation.targeted.cargo`.

- extra, when `deploy/`, `scripts/`, `crates/hw-sequencer/`, `crates/hw-participant/`, `crates/hw-cli/` or `crates/hw-adversary/` is touched: `./scripts/demo.sh all` (exclusive, `timeoutMs` 2700000).
- extra, when `crates/hw-ledger/`, `crates/hw-contracts/` or `crates/hw-types/` is touched: `./scripts/demo.sh --in-process all`, if 0.2 `demo.sh` has an in-process mode; otherwise the in-process scenario tests are already in `cargo test` and this line is dropped.
- extra, when `crates/hw-bench/` is touched: `./scripts/bench.sh --quick` then `hw-bench check`.
- extra, when `crates/hw-sim/` is touched: `./scripts/soak.sh`.
- extra, when `deploy/`, `crates/hw-sequencer/` or `crates/hw-participant/` is touched: `./scripts/smoke.sh` and `./scripts/recovery.sh`, each exclusive.
- extra, when `docs/figures/` or `scripts/figures.sh` is touched: `./scripts/figures.sh`, from the task that creates it.
- not in verify: `./scripts/bench.sh` (full), `./scripts/mutants.sh`, `./scripts/check-vectors.sh` without `--offline`, `./scripts/fresh-clone.sh`, `./scripts/preflight.sh`, `./scripts/evidence.sh`, anything under `spikes/`.

`preflight.sh` gains two rows in its step table: `figures.sh` after `check-docs.sh`, and nothing else new, because the network scenarios, the multi-domain soak and the new recovery cases run inside steps it already has. `smoke.sh` brings up the network topology after the 0.1 one and checks `GET /domains` on each participant.

The mutation pass (`mutants.sh`) is re-run over `hw-ledger/src/links.rs`, `reassign.rs` and the changed parts of `hw-contracts`, and `docs/testing/mutants.md` gains a 0.3 section with every survivor killed or listed as equivalent with a reason.

Exit contracts, each with a test against a broken fixture: `figures.sh`; `hw reassign` (section 6.2); `bless-transcripts.sh` refusing legacy ids (principle 23).

Host requirements as 0.2. The spike additionally needs to pull the upstream compiler release once.

## 8. Phases

### Phase 0: housekeeping and the independent pieces

Version, changelog entry, `CLAUDE.md` flight notes. The types task: tags, `Reject` codes, `Command` and `Envelope` variants, `DomainLink`, contract digest, with the appended-variant and 0.2-log-replay tests (which need the fixture produced from the `v0.2.0` tag first). `Proposal.Renew` and S20. The end-to-end parity work of section 6.8 up to the re-baseline.

Ends with: `./scripts/preflight.sh --bench` green; S1 to S12 goldens untouched.

### Phase 1: the ledger

`reassigners`; `links.rs`; `reassign.rs`; `Swap`; every test of section 6.1; the `hw-sim` multi-domain model, workload, faults, invariants I9 to I12 and sabotage tests; the mutation pass over the new files.

Ends with: `./scripts/preflight.sh --quick` green and `./scripts/soak.sh` green.

### Phase 2: the network

Config keys; participant keyed by domain; data directory layout; API routes; CLI; the orchestrator and journal; `compose.network.yaml`; S13 to S19 and S21 in process and in compose with goldens, coverage and negative controls; the adversary additions; `smoke.sh` and `recovery.sh` additions.

Ends with: `./scripts/preflight.sh` green.

### Phase 3: numbers and claims

The measurements of section 6.7; thresholds; the `limits.max_record_bytes` and `reassign.wait_ms` tuning tasks; one evidence run; claims; README; `docs/api.md`.

Ends with: `./scripts/preflight.sh --bench` green.

### Phase 4: guide, figures, spike

Guide pages and updates, figures and `figures.sh`, the Daml-LF spike. The three are separable. Then `fresh-clone.sh` and one CI dispatch under the 0.2 CI dispatch protocol.

Ends with: `./scripts/fresh-clone.sh` green and the dispatched run green, both recorded in the last task's commit; `docs/spikes/daml-lf.md` committed.

Phase-end tasks push the branch as Kūkulu requires. Where the planner's format asks for a manual check line, write `Manual check: none; covered by ./scripts/preflight.sh`, except the spike's task, which writes `Manual check: owner reads docs/spikes/daml-lf.md`.

### Later flights (not this one)

A Daml-LF interpreter sized by the spike. View encryption and per-stakeholder visibility inside a domain. A fault-tolerant ordering group with encrypt-then-order (closes S12). Root pre-rotation. Auditing a peer domain's history. Ordering-key rotation and link renewal.

## 9. Open questions

1. **A protocol rule turns out to be wrong or ambiguous.** `docs/protocol.md` is the owner's. Do not edit it to match the code. Implement the reading that keeps PROTO §15.4's argument true, record the reading under Decisions with the section number, and list it in the summary as a spec issue. If no reading keeps §15.4 true, stop that task as blocked and continue with the rest.
2. **Does `demo.sh` have an in-process mode?** Section 7 covers both answers. Do not add one.
3. **Where the three network genesis files come from.** Default: each sequencer generates its genesis on first start as 0.2 does, and the demo runner fetches each peer's genesis over the sequencer's existing genesis route to build link records.
4. **Who relays a registration.** Default: `hw register --domain <d> --relay <registration file>`; the participant that hosts the party exports the file.
5. **`Assign` when the contract's template is unknown to the target build.** Cannot happen in this flight, where every domain runs the same binary. Reject with `E_UNKNOWN_TEMPLATE` and add a test.
6. **Runner limits.** As 0.2 question 4: shorten through existing config keys in the workflow environment, never by removing a step, and record the values. The network scenarios may run in CI with `HW_BATCH_INTERVAL_MS` at its default only.
7. **Mermaid to PDF.** If the pinned `mermaid-cli` cannot write PDF in the container, render SVG and convert with a tool already in the image; if none is, write PNG only at 3000 pixels wide, record that under Decisions, and keep the `.pdf` requirement out of the exit contract.
8. **The upstream Daml compiler cannot be fetched or run on the host.** Write the Daml sources, vendor the protobuf definitions, build the reader against a DAR fixture if the upstream repository publishes one, and report plainly which parts of section 6.11 were not exercised. Do not approximate the reader's output by hand.
9. **The e2e gap has more than one cause.** Fix what is in the harness, report the rest, and do not tune any mode's parameters to make the rows closer.

## Appendix: mockups and fixtures

- `docs/protocol.md`: the normative protocol, version 0.3. Amended before the flight; unchanged by it.
- `docs/scenarios.md`: scenarios S1 to S21. S13 to S21 were added before the flight; unchanged by it.
- `docs/flights/headwater-0-2/`: the 0.2 spec, plan, constraints and summary this flight builds on.
- `docs/spikes/pipelining.md`: context only; out of scope.
