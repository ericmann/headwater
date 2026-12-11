# Headwater 0.4 handoff

Branch: `build/2026-12-09`
Base: `c287a90282ab039045e073b078383d706e708e74` (`main`)
Head: `ceadadc081fff3cf0e1eb4846cfeb209a4cd9439` (before the commit that adds this file)
Tasks: 50 in total: 44 done, 3 blocked, 3 skipped, 0 open

## Round 2

Read this section first, then Round 1.

Branch `build/2026-12-09`, base `c287a90282ab`, head `476a27e` (before the commit that adds this section). Tasks: 56, all done; 0 blocked, 0 skipped, 0 open.

### Built since round 1

- R2-01: `hw-sim` has public `check_batch` (I13, I5, I14) and `check_replay` (I14 on replay, then I4) in `runner.rs`; the runner calls them and the targeted sabotage tests go through them. A new sabotage test covers I14 on replay. Order of checks and RNG draws are unchanged.
- R2-02: `sim_a_lane_of_a_sunset_algorithm_is_not_reanchored` in `crates/hw-participant/tests/params.rs`. Test only.

Each new or changed test was seen to fail with the call or filter it covers removed (`check_i13`, `check_i14`, `check_i14_replay` in `runner.rs`; both `!self.retired` filters in `lanes.rs`), and the source was then restored.

### Interpretation choices

- R2-01: the factored form was used, not whole runs, because the oracle reports I7 before a run reaches I13 or I14. The replay sabotage is stateful, so its live run is clean and only the replay differs.
- R2-02: a lane wrongly stopped is not visible through the public API while its algorithm is retired, so the test then lifts the retirement through `state_mut_for_test` and asserts that only the lane stopped by the holder rule is re-anchored.

### Verification and manual checks

- `kukulu_verify` with no files at `476a27e`: constraints, check, fmt, clippy, headers, deps and workspace tests green.
- `soak.sh`: 10 seeds, 0 failed (R2-01). `demo.sh all` (26 of 26), `smoke.sh` and `recovery.sh` passed in R2-02's verify.
- `preflight.sh` and the CI workflow were not run again for the R2 tasks.
- Human checks: none.

### Codebase notes

- `entropy` in `crates/hw-participant/tests/params.rs` repeats within a few draws, so two submissions can get one id and one pending entry overwrites the other. Use `counted_entropy` where ids matter.
- Editing a source file in `hw-participant`, even to restore it, relinks many test binaries. The next `cargo test --workspace` then ran past the 40 minute cap once; a launch of one new binary took 36 s for 4 s of tests. The re-run passed.

## Round 1

Read this section after Round 2. It supersedes the task counts and head above, and the sections "What is not built", "Blocked and skipped tasks" and the P0-08 interpretation below, which describe the end of round 0.

Branch `build/2026-12-09`, base `c287a90282ab`, head `9a4dd25` (before the commit that adds this section). Tasks: 54, all done; 0 blocked, 0 skipped, 0 open.

### Built since round 0

- Version-2 simulation worlds with I13, I14, I5 by retirement and three sabotage tests (P1-07, P1-08, P1-09, P1-11).
- Scenario S26, with per-domain settings in both network environments and `deploy/scenarios/S26.compose.yaml` (P2-12).
- `docs/figures/algorithm-sunset.mmd` and the "confluence" label (P3-12).
- R1-01: the ML-DSA-87 signing known-answer test now regenerates each signature byte for byte.
- R1-02: the participant API test fails if `root_alg` is ignored.
- R1-03: `CHANGELOG.md` 0.4.0 says `Breaking: yes` and states the `E_MALFORMED` to `E_ALGORITHM` change.
- R1-04: claim C-157, and the guide and changelog describe S26, the version-2 simulation and the figure.

### Interpretation choices

- P1-07: all domains of a simulation run share one accepted root row; version-2 step choices use RNG stream 1000004; files beyond the task's list changed.
- R1-01: the expanded key is read with `ml_dsa::ExpandedSigningKey::from_expanded` under a local `allow(deprecated)`.
- R1-03: the "unchanged" clause was reworded, not deleted.
- R1-04: one line of `docs/guide/README.md`, outside Files touched, said S1 to S25 are automated and was corrected.

### Defect fixed

P1-08: the participant, choosing a lane itself, still picked or re-anchored one whose algorithm a sunset had retired (`sim_a_lane_of_a_sunset_algorithm_is_not_picked`).

### Verification and manual checks

- `kukulu_verify` with no files at `9a4dd25`: constraints, check, fmt, clippy, headers, deps and workspace tests green.
- `demo.sh all` over compose: 26 of 26 passed in R1-02 and R1-04. `smoke.sh` and `recovery.sh` passed in R1-02.
- `preflight.sh`, `soak.sh` and the CI workflow were not run again for the R1 tasks.
- Human checks: none.

### Codebase notes

- A debug `cargo test --workspace --locked` takes about 30 minutes on this host. `kukulu_verify` hit its 40 minute cap once in R1-02 when a rebuild preceded the tests, and passed unchanged on re-run. Raise `timeoutMs` in `docs/kukulu.json`.
- `SimLink` must forward `genesis_versioned` and `submit_form` (P1-07).
- `sim.steps` is 2000, so a soak beyond about 30 seeds is slow (P1-08).
- The scripts' `sed` is GNU on this host: `sed -i ''` fails, use `sed -i`.

## What is not built

Read this first. The release is missing three things the plan asked for.

1. The simulation has no version-2 worlds (P1-07; P1-08, P1-09 and P1-11 skipped). No I13 or I14, no restated I5, no algorithm workload, no sabotage tests for them. The ledger side it needs is done and the participant support it was waiting for (P2-04) has since landed, so it can be reopened as written with P2-04 in its dependencies.
2. Scenario S26 is not built (P2-12). `NOT_YET_BUILT` in `crates/hw-cli/tests/coverage.rs` still holds it. Mixed-profile domains are covered only at ledger level (`links_v2.rs::assign_verifies_evidence_attested_with_ml_dsa_87`); no end-to-end run moves a contract between a `default` and a `cnsa` domain.
3. The `algorithm-sunset.mmd` figure and the "confluence" relabel of `docs/figures/network-topology.mmd` are not done (P3-12). The block reason in PROGRESS.md holds the exact lines to apply.

## Blocked and skipped tasks (verbatim)

### P1-07

BLOCKED: Tried: read the task against the code. Fails: it requires the simulated world's Sequencer and Participant to open a version-2 genesis through DomainGenesis/DomainParams ("participants open on it through the same calls a participant uses"), but Sequencer (core.rs, boot.rs) and Participant (node.rs, domains.rs, link.rs) hold a version-1 Genesis and decode genesis bytes as Genesis; version-2 support for both is P2-02 (sequencer holds DomainGenesis, genesis2.bin, make_genesis) and P2-04 (participant holds DomainGenesis, link returns version with bytes, root algorithm per party), which come later and are not in this task's Depends on (P1-04, P1-05). Doing it here would duplicate and conflict with those tasks. Fix: reopen P1-07 (and its dependents P1-08, P1-09, P1-11) after P2-04 lands, or add P2-04 to its Depends on; everything it needs on the ledger side (Genesis2, DomainParams, genesis_state_params, per-algorithm retirement, DomainLink2, E_ALGORITHM) is done and logged in P1-02 to P1-06.

### P1-08

SKIPPED: depends on P1-07

### P1-09

SKIPPED: depends on P1-08

### P1-11

SKIPPED: depends on P1-09

### P2-12

BLOCKED: Tried: read the task against the network environments. Fails: S26 needs per-domain settings (DOMAIN_SETTINGS: main on the cnsa profile, coop on a version-2 genesis with its own lists, bank on version 1) that NetInProcEnv, NetHttpEnv and the NetTamper harness do not have; P2-07 deferred them (its log says so) and this task's file list omits net_inproc.rs, net_http_env.rs and net_env.rs, so the work is unplanned: site() in net_inproc.rs must build each domain from its own layered config through with_domain, the HTTP network environment must read /v1/genesis2 per domain, the scenario needs DomainLink2/DomainLink between coop, bank and main, relayed ml-dsa-87 registrations, an Unassign/Assign across a p256 and a p384 lane and the E_ALGORITHM on a relayed registration, plus the repo_docs comparison of DOMAIN_SETTINGS with deploy/scenarios/S26.compose.yaml. I judged it better to leave S26 and NOT_YET_BUILT (which keeps S26) than to land a partial scenario. Fix: reopen it with net_inproc.rs, net_http_env.rs, net_env.rs, demo/mod.rs (a domain_settings field on Scenario, or a constant per scenario module) and tests/common/net.rs added to Files touched; S22 to S25 and the DemoEnv additions (domain_genesis, submit_sealed_raw, schedule_quantum_day_for, create_party_with) are done and logged.

### P3-12

BLOCKED: Tried: wrote algorithm-sunset.mmd, relabelled main as "confluence", added the README row. Fails: the acceptance test figure_sources_respect_the_print_rules asserts the .mmd names equal `const FIGURES: [&str; 6]` in crates/hw-cli/tests/check_docs_script.rs (line 345), which is not in Files touched and which the stream protocol forbids editing, so any new figure fails it. Fix: add check_docs_script.rs to Files touched (or run without Stream:) and then: (1) FIGURES becomes [&str; 7] with "algorithm-sunset" after "accumulating-authorization"; (2) network-topology.mmd: `subgraph main["main: shared domain"]` -> `subgraph main["main: confluence"]`; (3) README.md row before identity-and-lanes: | `algorithm-sunset.mmd` | One domain retiring `p256` while `p384` stays in service | `22-profiles-and-algorithm-sunset.md` |; (4) algorithm-sunset.mmd, verified with that edit (test ok, check-docs.sh ok), lines: `%% One domain retires p256 and keeps p384 (PROTO 9).` / `sequenceDiagram` / `participant G as Governance members` / `participant S as Sequencer` / `participant A as Party on p256` / `participant B as Party on p384` / `G->>S: QuantumDay naming p256 only` / `S-->>G: accepted, p256 date pending` / `A->>S: Submission before the date` / `S-->>A: accepted` / `Note over S: record time passes date` / `A->>S: Submission after the date` / `S-->>A: E_QUANTUM_DAY` / `B->>S: Submission after the date` / `S-->>B: accepted`.
Separately, pre-existing on the build branch (not from this task): kukulu_verify constraints are red: honest-transcript at crates/hw-cli/src/demo/s25.rs:107 (the pattern spans from the "S25-E1" quote to Outcome::Accepted) and no-algorithm-names-outside-table at crates/hw-cli/src/governance.rs:230 and 320, crates/hw-ledger/src/build.rs:315, crates/hw-participant/src/api.rs:253 (comments). All verify commands, including figures.sh, passed.

## Spec issues for the owner

- D2 (P1-04): step 6 of `Assign` also gates when any authorization of the submission is on a lane whose algorithm is retired. Implemented as written; listed under Spec issues in PLAN.md.
- P3-09: a version-1 quantum-day record naming one algorithm is `E_MALFORMED` as built (0.3 behavior kept); PROTO §9 does not say so.
- Guide glossary entries "classical", "post-quantum", "ML-DSA", "genesis", "sealed submission", "static lane" and "root key" still use 0.3 wording (P3-09).

## Interpretation choices

- P0-05: `AlgId::by_role` accepts `name()` and the PROTO bare identifier; the 0.4 spike report's per-crate table is under `## Crate facts`; `vocab.rs` uses `include_str!`.
- P0-07: the P-384 lane signs the 32-byte `H` output with SHA-384 inside, as the P-256 lane does.
- P0-08: the ML-DSA-87 siggen vectors hold expanded keys, so the test verifies the vector signature and a tampered negative instead of regenerating it.
- P0-10: P-384 is sized through `keypair_from_candidate`.
- P1-01: `SealKeyPair` fields keep their names (the frozen test reads them); accessors added.
- P1-02: registration filters on `alg::V1_ROOT_ALGS` so version-1 domains do not accept ML-DSA-87 roots; `Profile::row(Baseline)` is `fn-dsa-512`.
- P1-03: `genesis_state_params` takes the `DomainId` first; governance signers choose the scheme from the key size; an unlisted `Static` algorithm, including a classical one without the allow flag, is `E_ALGORITHM`.
- P1-04: ledger tests of D2 on a version-1 target set the retirement directly, since a version-1 record cannot name one algorithm.
- P1-05: other `verify_evidence` callers pass `alg::V1_ORDERING`.
- P2-01: only keys written in the file beat the profile; an empty list is allowed from a file only.
- P3-09: the mixed-profile scenario is described without its id; D2 is marked as the build's reading.
- P3-13: numbers on the explainer site are written as the claim writes them; the retired-name list leaves out "R3" and linked hosts.
- P3-14: five constraint hits left by earlier tasks (verdict word beside a string in `demo/s25.rs`, scheme names in four comments) were fixed here; `Breaking: no` kept.

## Configuration

The 0.4 SPEC marks one assumption (⚠️), on crate families, resolved by `docs/spikes/P0-crypto-crates-0.4.md`; it marks no config key.

New keys, none tuned: `algs.profile` (`default`), `algs.ordering` (`ml-dsa-65`), `algs.governance` (`ml-dsa-65`), `algs.seal` (`x25519+ml-kem-768`), `genesis.version` (1), `genesis.root_algs`, `genesis.chain_algs`, `genesis.static_algs` (the version-1 lists).

`limits.max_record_bytes` stays 65536: the largest `cnsa` `Reclaim` is 24302 bytes (`docs/tuning/record-bytes.md`).

## What a human must check by hand

Nothing, in every phase: each task logs `Manual check: none; covered by ./scripts/preflight.sh`.

## Verification of the final state

- `kukulu_verify` with no files: all constraints and all commands green on the sources of `fb35f8b` (only `docs/PROGRESS.md` and an empty record commit came after).
- `./scripts/preflight.sh --bench`: `preflight: PASS`, 1959 s (`out/logs/P3-14-preflight.log`).
- `./scripts/fresh-clone.sh`: `preflight: PASS`, 1554 s (`out/logs/P3-14-fresh-clone.log`).
- CI: https://github.com/ericmann/headwater/actions/runs/48521747543, success on `fb35f8b`.
- `mutants` is skipped without `--full`; the 0.4 mutation pass ran in P1-10.

## Codebase notes

- The workspace test run takes about 16 to 25 minutes under `preflight.sh` on this host (`hw-sim` and `hw-cli` dominate) and has several times passed the 40 minute cap of `kukulu_verify`, including twice in P3-14 before a third run passed. Raise the `timeoutMs` in `docs/kukulu.json` before the next flight.
- Many 0.4 tasks recorded targeted tests only for that reason; preflight at P2-14 and P3-14 is what covered the whole suite.
- The `no-algorithm-names-outside-table` and `honest-transcript` constraints are line patterns that match comments and span from any string quote to `Outcome::Accepted` on the same line. Tasks that skipped the full verify left five such hits for P3-14.
- The P-384 signer of `p384` 0.14 is not low-S and its verifier accepts high-S: the lane normalizes on sign and rejects on verify.
- P-384 lane keys take 48-byte candidates; `keypair_from_bytes` returns `None`, and a loop retrying it never ends (use `keypair_from_candidate`).
- A figure added under `docs/figures/` also needs the fixed list in `crates/hw-cli/tests/check_docs_script.rs`.
- `README.md` text such as "version-1" is read by the readme test as an unclaimed number.

## For the reviewer

- Version 1 is frozen: `crates/hw-ledger/tests/replay_0_3.rs` and `version_freeze.rs` pin it, and `docs/transcripts/S1` to `S21` are unchanged from `v0.3.0`.
- Look at `crates/hw-ledger/src/quantum_day.rs` (per-algorithm retirement), `links.rs` (`DomainLink2`) and `reassign.rs` step 6.
- `walkthrough/` changed (P3-13); `walkthrough.yml` was not dispatched.
