# Changelog

## [0.4.0]

Breaking: yes

- Protocol flight: each domain's genesis names its algorithms (PROTO §3, §4, §9, §11, §12, §14.2, §16); every 0.1 to 0.3 record keeps its encoding; on a version-1 genesis an unlisted algorithm now has a different outcome (see Breaking changes)
- `scripts/bless-transcripts.sh` refuses S1 to S21 without `--allow-legacy`; the goldens of S13 to S21 are now part of the regression test.
- Crate decision for the new schemes: `docs/spikes/P0-crypto-crates-0.4.md`.
- New schemes with known-answer vectors (each with a `SOURCE.toml` entry): P-384 chain lanes, ML-DSA-87 roots, static lanes and attestation, ML-KEM-1024 with AES-256-GCM sealing, and the P-384 lane key derivation of PROTO §4.5.
- Algorithm rows 9 to 15 in `hw_types::alg` and the `hw_crypto::registry` accessors by role and identifier (`governance_scheme`, `attestor`, `verify_attestation`, `seal2`).
- Fixtures from the `v0.3.0` tag cover a version-1 genesis, a `DomainLink` and a `Sealed`; those tests are never edited.
- The goldens of S1 to S21 are protected: the bless script refuses them.
- Eight configuration keys and profiles: `algs.profile`, `algs.ordering`, `algs.governance`, `algs.seal`, `genesis.version` and the three `genesis.*_algs` lists; the profile is applied first, a key set explicitly wins, and every compose file forwards them.
- The ordering service writes a version-1 or version-2 genesis from configuration: `genesis2.bin` beside `genesis.bin`, `GET /v1/genesis2`, and a start-up refusal, before it listens, naming the key when the choices cannot be written at the version asked for.
- `Sealed2` and the refusal of the wrong sealed form: the content types `application/x-hw-sealed` and `application/x-hw-sealed2` are matched exactly and the other form is `E_ALGORITHM`.
- The participant reads `DomainParams` from either genesis version, seals in the form of that version, and takes a root algorithm per party (`root_alg` on `POST /v1/parties`, `hw party create --root-alg`); lane names resolve in the lane's role.
- `hw status` prints the genesis version, the accepted algorithms, each retirement and whether the quantum day is effective, and `hw links` prints each peer's ordering algorithm; `GET /v1/health` and `GET /v1/links` carry the same.
- `hw quantum-day schedule` and `hw governance quantum-day` take `--algs`; `hw evidence verify` infers the attestation algorithm from the key length and takes `--ordering-alg`; `hw link` writes a `DomainLink2` for a version-2 peer.
- `deploy/compose.cnsa.yaml` and the `cnsa` topology of `scripts/demo.sh`, with `deploy/scenarios/<id>.compose.yaml` overrides.
- Scenarios S22 to S26, each with assertions, negative controls and a golden transcript; S26 is the mixed-profile network (`deploy/scenarios/S26.compose.yaml`).
- `scripts/smoke.sh` and `scripts/recovery.sh` also run on the cnsa domain.
- Measurements of the `cnsa` profile: signature, key-establishment and key-derivation primitives, record and reassignment sizes (gated exactly), in-process validation and end-to-end runs under `inprocess.cnsa.*`, `e2e.cnsa.*` and `sizes.cnsa.*`; two comparison tables (the profiles side by side, and each lane after the quantum day), printed by `hw-bench profiles` and exported by `scripts/evidence.sh`.
- Re-baseline on the host of this flight (`docs/bench/thresholds.toml`, `docs/bench/RESULTS.md`): three full and three quick runs; the processor name now comes from the host.
- A `Static` lane asked for by a classical algorithm name resolves again in the participant API (found by the benchmark's classical baseline).
- Claims C-86 to C-157 cover the 0.4 properties, limitations, sizes and timings; the README gains a Profiles section.
- API reference and guide: both sealed content types and the `E_ALGORITHM` refusal; a new page on profiles and the algorithm sunset with its flow diagram; the cryptography, identity, quantum-day, limitations, running, verification, code map, paper map and rationale pages and the glossary updated, with confluence and watershed.
- A standalone figure of the algorithm sunset (`docs/figures/algorithm-sunset.mmd`); the network topology figure labels `main` a confluence.
- The explainer site under `walkthrough/` catches up with 0.3 and covers 0.4.
- Mutation pass over the 0.4 ledger and type code (`MUTANTS_SCOPE=algorithms`, `docs/testing/mutants.md`).
- No algorithm is named outside `hw-crypto` and the algorithm table (a constraint enforces it): code asks for a role, and the version-1 rows are the role-named constants `alg::V1_*`.
- `Genesis2` states a domain's accepted root, chain and static lane, ordering, governance and sealing rows; both genesis versions are read through one view, `DomainParams`.
- A new rejection code, `E_ALGORITHM`, the twenty-ninth, appended: an algorithm the genesis does not list, or the wrong sealed form.
- Each classical algorithm a domain accepts has its own retirement time: a quantum-day record may name one of them (an algorithm sunset). A quantum day is effective once every one is retired. An `Assign` authorized on a lane of a retired algorithm is refused and can be reclaimed.
- `DomainLink2` links a peer with a version-2 genesis, and evidence from that peer is verified under its ordering algorithm.
- The simulation runs version-2 worlds with seed-chosen algorithm sets, four new step kinds, invariants I13 and I14 with three sabotaged ledgers, and a third list of 32 seeds (`docs/testing/simulation.md`).
- A participant no longer picks or re-anchors a lane whose algorithm a sunset has retired.

### Breaking changes

- A registration with a `root_alg` the genesis does not accept, a delegation with an `alg` the genesis does not accept for its kind, and a classical `Static` lane without `bench.allow_classical_static` were `E_MALFORMED` in 0.3 and are `E_ALGORITHM` in 0.4, on a version-1 genesis too.
- `verify_and_replay` compares recorded outcomes, so a 0.3 batch log that holds such a rejected entry diverges on replay, and the ordering service refuses to restart on it.

## [0.3.0]

Breaking: yes

- Protocol flight: domains, links and reassignment (PROTO §14 to §16); 0.1 records and rules unchanged byte for byte
- The ledger becomes a federated network: independently governed domains that synchronize only through the links their operators choose.
- The white paper the project implements is cited by its final title.
- New types for the network: the `Unassign`, `Assign` and `Reclaim` commands, the `DomainLink` envelope, `ReassignmentId`, three domain-separation tags and the rejection codes `E_UNKNOWN_DOMAIN`, `E_NOT_REASSIGNABLE` and `E_BAD_EVIDENCE`, all appended; the decoder bounds how deeply evidence may nest.
- `Proposal.Renew` returns a lapsed proposal to the unsigned state, and scenario S20 shows accumulating authorization.
- End-to-end benchmark parity: one load generator for every mode, its parameters on every result row, a fresh ledger per mode, and re-baselined `e2e.*` keys (`docs/bench/e2e-parity.md`). `hw-bench thresholds --only <prefix>`.
- `scripts/bless-transcripts.sh` takes scenario ids, copies from an earlier run with `--from`, and refuses S1 to S12 without `--allow-legacy`.
- Fixtures from the `v0.2.0` tag: a batch log that must replay to its digest, and the bytes of every 0.1 variant.
- Domain links: governance records a peer domain's genesis, whether it is active and whether it accepts post-quantum moves only (`DomainLink`).
- Reassignment: `Unassign` on the source, `Assign` on the target against attested evidence (seven ordered steps, a recorded `Refused` decision), and `Reclaim` on the source against that refusal.
- `Template::reassigners` says who may move a contract, and the new `Swap` template settles two `Iou` transfers or neither.
- Seven config keys: `domain.label`, `participant.domains`, `link.inbound`, `reassign.wait_ms`, `bench.domain_sweep`, `bench.reassign_count` and `sim.domains`.
- A participant keeps one keystore for all its domains and relays a party's registration to another domain without signing it again.
- The simulation runs several domains with clocks a year apart, ten new step kinds and six assign faults, checks invariants I9 to I12 with a sabotaged ledger for each of three, adds 32 multi-domain seeds and runs half of a soak multi-domain (`docs/testing/simulation.md`).
- Mutation pass over the 0.3 ledger and contract code (`MUTANTS_SCOPE=reassign`): 125 mutants, every survivor killed (`docs/testing/mutants.md`).
- A participant follows several domains (`participant.domains`): one node each over a shared keystore, with `<data>/<domain id>/batches.log` per domain; a 0.2 data directory is read as it is.
- Participant routes take `?domain=`; new ones list domains and links, export and relay a registration, start a reassignment, reclaim one and show what left or arrived (`docs/api.md`).
- New `hw` commands: `domains`, `links`, `link`, `reassign`, `reclaim`, `reassignments`, `register --relay`, `party registration` and `governance quantum-day --domains`.
- The reassignment orchestrator keeps a journal, resumes what a restart interrupted, never reclaims unasked and retries a missing-registration refusal only when asked again.
- `deploy/compose.network.yaml`: three domains and three participants; `scripts/demo.sh` brings up the topology each scenario needs.
- Network scenarios S13 to S19 and S21, each with numbered assertions, negative controls and a golden transcript; S17 runs over compose only, S21 shows a known limitation.
- The adversary reuses a key revealed on one domain on another, and re-attests a genuine bundle with its own key.
- `scripts/smoke.sh` checks the network topology; `scripts/recovery.sh` finishes a reassignment across a participant restart and across a restart of the target's sequencer.
- Benchmarks for the network: reassignment record sizes (gated exactly), reassignment round trips and latency, domain scaling over one to three domains on one host, and the bytes and time of an accumulating-authorization round; baselines and `docs/bench/RESULTS.md` from three full runs.
- Tuning (`docs/tuning/`): `bench.reassign_count` is now 400 (the specification's table still says 200); `reassign.wait_ms` stays 5000 and `limits.max_record_bytes` stays 65536 against a largest `Reclaim` of 15045 bytes.
- Claims C-39 to C-85 cover the network; C-36 ("no cross-domain reassignment") is marked superseded; the storyboard's limits sentence says what still holds.
- The README describes the network and how to run S18 by script or by hand; `docs/api.md` states the statuses of the reassignment routes as the handlers answer.
- Guide: five new pages (domains and links, reassignment, the quantum day across domains, accumulating authorization, running the network), five new sequence-diagram flows, and the existing pages, glossary and index updated for the network.
- Figures: six standalone Mermaid sources under `docs/figures/`, parsed by `scripts/check-docs.sh` and rendered to PDF and PNG by `scripts/figures.sh`, a new `preflight.sh` step; `scripts/evidence.sh` exports them.
- Daml-LF spike (`docs/spikes/daml-lf.md`, code under `spikes/daml-lf/`, outside the workspace): the four templates in Daml, the compiled DAR and a Rust reader for it.

### Breaking changes

- The participant data directory gains one subdirectory per domain; a 0.2 directory is still read.
- The participant API and `hw` gain a domain dimension (`?domain=`, `--domain`).

## [0.2.0]

Breaking: no

- Hardening flight: every manual check of 0.1 replaced by an automated one; no protocol rule changed
- `scripts/preflight.sh`: the single verification entry point, with an exit contract tested against stub programs.
- The GitHub workflow is reduced to one `./scripts/preflight.sh` step and stays on-demand only.
- One HTTP timeout function (`hw_sequencer::boot::http_timeout`) replaces four copies of the formula; the adversary retry loop is pinned by a test.
- Three automated checks replace manual ones: spike versions against `Cargo.lock`, PROTO section 3 sizes against `hw-crypto`, PROTO section 13 limitations against the README.
- Vector provenance: every vector directory has a `SOURCE.toml` (upstream URL and SHA-256, ids, hash of the extract); `extract.py` regenerates the files and `scripts/check-vectors.sh` re-fetches and compares them (`preflight.sh` runs it, offline under `--quick`).
- Structured and normalised transcripts: each scenario writes `<id>.json` and `<id>.norm.txt` beside its text, with typed measured values; the normalised in-process and compose transcripts are compared with golden files under `docs/transcripts/`, written only by `scripts/bless-transcripts.sh`.
- Assertion ids and negative controls: every `Expect:` line of `docs/scenarios.md` (44) has an id `S<n>-E<k>` and a test that alters one value behind a `Tamper` environment and checks that exactly that assertion fails.
- Mutation pass: `scripts/mutants.sh` (cargo-mutants 27.1.0) and `docs/testing/mutants.md`; the survivors of the restricted pass are killed by new tests or classified, and `mutants.sh --check` runs under `preflight.sh --full`.
- Simulation: the new crate `hw-sim` (a seeded workload of seventeen step kinds, an oracle and a model written from PROTO, six injected faults, invariants I1 to I8, `hw-sim run` and `hw-sim soak`) with a fixed seed list under `cargo test` and sabotage tests that must catch three deliberately broken ledgers; `docs/testing/simulation.md`. The `Applier` hook lets `hw-sim` install a sabotaged ledger on the sequencer and the participants; nothing else may name it.
- `scripts/soak.sh`, a `soak` step in `preflight.sh`, and `docs/tuning/simulation.md`: the fault rate stays at 20000 ppm and the default soak is 10 seeds.
- Participant restart recovery: a restarted participant rebuilds its lane book from its keystore and replayed log (open `Static` lanes stay usable, open `Chain` lanes are superseded by the holder rule), and adopts lanes whose delegation was sequenced after its replay point.
- `scripts/smoke.sh` and `scripts/recovery.sh`, and their `smoke` and `recovery` steps in `preflight.sh`: the compose stack is brought up and an `Iou` issued and transferred with three equal state digests; participant b and then the sequencer are restarted in the middle of a workload and nothing is lost or doubled.
- New `hw` subcommands `contracts`, `batches` and `submission`, and `--no-wait` on `hw iou issue`, `transfer` and `redeem`.
- Benchmarks as evidence: `hw-bench median` (the median of several runs, flagging keys whose runs disagree by more than ten percent), `hw-bench check` (sizes exact, throughput against a share of the baseline) and `hw-bench evidence` (twenty slots, `machine.json`, `slots.json` and `EVIDENCE.md`); `docs/bench/RESULTS.md` now shows the runs side by side.
- `docs/bench/thresholds.toml`: the sizes, the full-run and quick-run baselines, the timings and the machine, from three full runs and three quick runs; `./scripts/bench.sh --quick` is followed by `hw-bench check` in verification and in `preflight.sh --bench`.
- Tuning: `bench.floor_ratio_ppm` now defaults to 250000 (it was 500000), from the lowest-to-median ratios of the repeated runs (`docs/tuning/bench-floor.md`); SPEC section 5 still says 500000. A cached state digest was measured and not kept (`docs/tuning/state-digest.md`).
- `scripts/evidence.sh`: every scenario over compose, three full benchmarks, their median, the regenerated results table and the evidence slots, in one command (about forty minutes; not a preflight step).
- `docs/api.md`: every route and field of the sequencer, the participant, the adversary and its forwarding tap, checked against the routers by a test.
- `docs/CLAIMS.md`: every claim of the repository with its evidence (a test, a scenario assertion or a benchmark key); each number in the README carries a claim id, and a test checks the ledger against the tests, assertions and thresholds it cites.
- `docs/video/storyboard.toml`, `hw tour check`, `hw tour build` and `scripts/tour.sh`: the narration of a nine-scene tour with no digit in it, checked statically under `cargo test` and resolved against a real run into `out/tour/tour.json` (documented in `docs/video/README.md`); `preflight.sh --bench` ends with a `tour` step.
- Five new configuration keys: `sim.steps`, `sim.parties`, `sim.fault_rate_ppm`, `sim.soak_seeds` and `bench.floor_ratio_ppm`.
- `docs/guide/`: seventeen reference pages (reading order and one-page design, the problem, actors and trust, cryptography, identity and lanes, submissions, ordering and evidence, contracts, the quantum day, the adversary, limitations, running and operating, code map, verification, a paper map, prior art, design rationale) and a glossary, with Mermaid sequence diagrams for fifteen flows; `crates/hw-cli/tests/guide.rs` checks them against the code (links and anchors, glossary, protocol sections, codes, algorithms, tags, config keys and defaults, routes, `hw` subcommands, sizes, both worked examples, rule tests, code map, flows).
- `scripts/check-docs.sh`: parses every Mermaid block of the documentation with a pinned `mermaid-cli`; a `preflight.sh` step.
- `scripts/fresh-clone.sh`: runs `preflight.sh` in a fresh clone of the current commit so nothing untracked can make a run pass.

## [0.1.0]

Breaking: no

- Phase 0: Cargo workspace, canonical encoder, identifiers, records and `Config`; every signature scheme behind a trait in `hw-crypto` (ML-DSA, SLH-DSA, P-256, Ed25519, hybrid seal, Falcon for benchmarks).
- Phase 1: pure `hw-ledger` with state digest, record builders, registration, delegations, batch Merkle tree, evidence bundles and the submission pipeline; scenarios S1 to S5 as in-process tests.
- Phase 2: `hw-contracts` templates, `hw-sequencer` and `hw-participant` services, the `hw` CLI, demo framework with honest transcripts, scenarios S1 to S7, compose topology and `demo.sh`; lane count, lifetime and window tuned.
- Phase 3: quantum day records and rule 11, `Proposal` and `Treasury` templates, static lanes, governance and treasury CLI, scenarios S8 to S10.
- Phase 4: `hw-adversary`, scenarios S11 and S12, `hw-bench` with a committed full run, README and the pipelining spike.
