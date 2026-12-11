# Headwater 0.4 build summary

Merge: `build/2026-12-09`, base `c287a90282ab` → head `9a9d1ae`, 166 commits, 3 reviews, final verdict APPROVED (review 3).

## What was built

**Phase 0: crates, vectors, fixtures (P0-01 to P0-11).** The phase first made the baseline green against the amended PROTO and scenarios. It used three self-checking interim lists for that. A spike then chose the crates for P-384, ML-DSA-87, ML-KEM-1024 and AES-256-GCM (`docs/spikes/P0-crypto-crates-0.4.md`). The version went to 0.4.0, and the bless script now refuses S1 to S21. Fixtures from the `v0.3.0` tag freeze the version-1 genesis, `DomainLink`, `Sealed` and a 0.3 log. Algorithm rows 9 to 15, the new tags and `Sealed2` were added. Vectors with `SOURCE.toml` provenance were committed. Three streams then built the new schemes, each with its known-answer tests: P-384 Chain lanes with low-S and the PROTO §4.5 key derivation; ML-DSA-87 for root, lane, attestor and governance, plus the ML-DSA-65 Static lane; and version-2 sealing. The registry was wired by role and identifier only after those known-answer tests passed.

**Phase 1: the algorithm table and the ledger (P1-01 to P1-11).** The phase removed every scheme name outside `hw-crypto` and `alg.rs`, and a constraint now enforces this. It added roles, profiles, `Genesis2` and the `DomainParams` view. The ledger reads that view and answers `E_ALGORITHM`, the 29th code. Retirement is now per algorithm, which gives the algorithm sunset. `DomainLink2` records each peer's ordering algorithm. Apply properties were extended, and the record size was checked on `cnsa` (65536 stays). `hw-sim` gained version-2 worlds, an algorithm workload, invariants I13 and I14, a restated I5, sabotage tests and seeds. A mutation pass covered the new ledger code. P1-07 to P1-09 and P1-11 were blocked or skipped in round 0 and landed in round 1.

**Phase 2: the network shell and scenarios (P2-01 to P2-14).** The phase added the config keys and profiles. The sequencer writes a version-1 or version-2 genesis from configuration (`GET /v1/genesis2`) and refuses the wrong sealed form by exact content type. The participant reads `DomainParams` from either genesis version, seals in that version's form, and takes a root algorithm per party. `hw status` and `hw links` show the algorithms, the retirements and each link's ordering algorithm. The CLI gained `--algs`, `evidence verify` by key length, and `DomainLink2` in `hw link`. There is a `cnsa` compose topology with per-scenario overrides. Scenarios S22 to S26 were added (S26 is the mixed-profile network, built in round 1). `smoke.sh` and `recovery.sh` also run on the cnsa domain.

**Phase 3: numbers, claims, guide (P3-01 to P3-14).** Every threshold was re-baselined on this host. The phase measured sizes, primitive costs, in-process validation and end-to-end runs for both profiles, and built the profile comparison tables and their export. It added claims C-86 to C-157 and a README Profiles section. It updated the API reference and the guide, with a new page `22-profiles-and-algorithm-sunset.md`, confluence and watershed, and the glossary. It added the algorithm-sunset figure (round 1) and brought the explainer site up to 0.3 and 0.4. The phase ended with preflight including the benchmark, a fresh-clone run and a CI dispatch.

**Review fixes.**
- R1-01: an ML-DSA-87 signing known-answer test.
- R1-02: a `root_alg` API test that can tell a requested root from the default.
- R1-03: the changelog says `Breaking: yes`.
- R1-04: claims, guide and changelog catch up with S26, the version-2 simulation and the figure.
- R2-01: the sim sabotage tests run through the checks the runner itself uses.
- R2-02: a regression test that a lane of a sunset algorithm is neither stopped nor re-anchored.

## Decisions that shaped it

From PLAN.md Decisions:
- (plan) Some pieces moved earlier than SPEC 8 lists them: the `alg.rs` rows, `Sealed2` and the v2 tags went to P0-05; the client sealing builder went to P2-04.
- (P0-01) D10's red set was measured at plan time and differed from D10's list. Three self-checking interim lists were used: `NOT_YET_BUILT`, `PENDING_LIMITATIONS` and `PENDING_ROWS`.
- (P0-01) The green baseline runs before the spike, although SPEC 6.1 puts the spike first.
- (P0-05, P0-06, P0-10) The registry entries land after the scheme streams, so no identifier resolves before its known-answer tests pass. The vectors were committed serially before the streams.
- (P0-05) D1 identifiers 9 to 15. `alg::Role`, `AlgId::by_role`, and the `alg::V1_*` constants for the version-1 sets.
- (P1-01) Version-1 fields named after schemes were renamed to role names (`seal_classical_pk`, `seal_kem_pk`, `classical_ephemeral`, `kem_ct`). The bytes are positional and unchanged. hw-sim picks its roots with `is_slow_to_sign()`.
- (P0-04) Version freeze: `replay_0_3.rs`, `version_freeze.rs`, `replay_0_2.rs` and `appended_variants.rs` are never edited. The frozen APIs keep their 0.3 signatures, and new behavior goes in new functions (`genesis_state_params`, `domain_id_v2`, `seal2`).
- (P2-02, P2-04) D11: everything holds a `DomainGenesis { V1, V2 }`. The sequencer stores `genesis.bin` or `genesis2.bin`. The participant asks `/v1/genesis2` first and falls back on 404.
- (P1-04) On a version-1 genesis, quantum-day acceptance stays exactly as in 0.3: `affected` must be exactly {`p256`, `ed25519`}, else `E_MALFORMED`. PROTO §9's per-algorithm rules apply on version 2 only.
- (P1-04) Check order for a version-2 quantum-day record: `E_WRONG_DOMAIN`, `E_BAD_ARGS`, threshold `E_GOVERNANCE`, notice `E_GOVERNANCE`, `E_DUPLICATE`. With an empty `chain_algs`, every record is `E_BAD_ARGS`.
- (P1-03) D13 check order. Registration: label, `E_ALGORITHM`, `E_BAD_ROOT_SIGNATURE`, `E_DUPLICATE`. Delegation: `E_UNKNOWN_PARTY`, `E_WRONG_DOMAIN`, `E_ALGORITHM`, shape, root signature, retired Chain, duplicate. Any role-mismatched or unknown `alg` byte is `E_ALGORITHM`.
- (P1-04) D2 is implemented as written: §15.2 step 6 also refuses an `Assign` authorized on a lane of a retired algorithm.
- (P1-05) D14: `LinkState.ordering_alg`, and `verify_evidence` takes the algorithm.
- (P1-05) A `DomainLink` keeps 0.3's condition 3 (ordering id 5 only). A `DomainLink2` accepts 5 or 13.
- (P2-02) A version-1 genesis holds only the PROTO §12 version-1 sets plus ordering `ml-dsa-65`. Any other choice needs version 2, and the sequencer refuses to start otherwise.
- (P2-01) Profiles: `Config::default()` is the `default` profile. The loader applies the profile first, then the file, then `HW_*`.
- (P2-04) D15: `POST /v1/parties` takes an optional `root_alg`. Lane names resolve within their role.
- (P2-03) D12: the content type must match exactly. The wrong form, or a `Sealed2` with the wrong `alg`, gets HTTP 400 `E_ALGORITHM` before ordering.
- (P2-05) `hw status` adds fields to `GET /v1/health` and `GET /v1/links`, with no new route.
- (P2-07) A `cnsa` topology. S25's override is an `.env`. S26's is `deploy/scenarios/S26.compose.yaml`, with an in-process `DOMAIN_SETTINGS` twin that a test checks against it.
- (P3-01 to P3-06) Benchmark keys insert `cnsa.` after the measurement name. Only sizes, primitives, in-process and end-to-end measurements have a `cnsa` side.
- (P3-01) D5: every threshold was re-baselined on this host, and the claims and README were brought in line.
- (P0-03, P3-14) `CHANGELOG.md` was planned as `Breaking: no`. R1-03 changed it to `yes`.
- (plan) Compose-based extra verifies start at P1-01, with 60-minute timeouts for `demo.sh all` and `recovery.sh`.
- (P1-07) Simulation: `--genesis 1|2`. The soak alternation covers all four combinations. Version-2 algorithm subsets are drawn from a dedicated RNG stream (no SLH-DSA).
- (plan) Phase 3 ran as a wave of three streams: guide, figures and walkthrough.
- (P3-08) New guide page `22-`, new flow id `algorithm-sunset`, and glossary additions.
- (plan) The operator raised maxRounds from 3 to 6.

From HANDOFF.md Interpretation choices:
- P0-05: `by_role` accepts `name()` and the bare PROTO identifier. `vocab.rs` uses `include_str!`.
- P0-07: the P-384 lane signs the 32-byte `H` output, hashing with SHA-384 inside.
- P0-08: at first the test only verified the vector signatures. R1-01 replaced this with byte-for-byte regeneration, reading the expanded key under a local `allow(deprecated)`.
- P0-10: P-384 keys are sized through `keypair_from_candidate`.
- P1-01: the `SealKeyPair` fields keep their names because the frozen test reads them. Accessors were added.
- P1-02: registration filters on `V1_ROOT_ALGS` on version-1 domains. `Profile::row(Baseline)` is `fn-dsa-512`.
- P1-03: `genesis_state_params` takes `DomainId` first. Governance picks its scheme by key size. An unlisted `Static` algorithm, including a classical one without the allow flag, is `E_ALGORITHM`.
- P1-04: the D2 ledger tests on a version-1 target set the retirement directly.
- P1-05: the other `verify_evidence` callers pass `V1_ORDERING`.
- P1-07: all domains of a sim run share one accepted root row. Version-2 steps use RNG stream 1000004. Files beyond the task's list changed.
- P2-01: only keys written in the config file beat the profile. An empty list is allowed only from a file.
- P3-09: the mixed-profile scenario is described without its id, and D2 is marked as the build's reading.
- P3-13: numbers on the explainer site are written as the claims write them.
- P3-14: fixed five constraint hits that earlier tasks had left.
- R1-03: the "unchanged" clause was reworded, not deleted.
- R1-04: corrected one line of `docs/guide/README.md` that was outside the task's files.
- R2-01: used factored `check_batch` and `check_replay` rather than whole runs, because the oracle reports I7 before a run reaches I13 or I14.
- R2-02: the test lifts the retirement through `state_mut_for_test` to see which lanes get re-anchored.
- Defect fixed (P1-08): the participant still picked or re-anchored a lane of a sunset algorithm.

## Assumptions still in play

SPEC 0.4 marks no config key as ⚠️ ASSUMPTION. Its one ⚠️ item, the crate families, was resolved by the P0-02 spike. None of the new keys was tuned:

| Key | Default |
|---|---|
| `algs.profile` | `default` |
| `algs.ordering` | `ml-dsa-65` |
| `algs.governance` | `ml-dsa-65` |
| `algs.seal` | `x25519+ml-kem-768` |
| `genesis.version` | 1 |
| `genesis.root_algs`, `genesis.chain_algs`, `genesis.static_algs` | the version-1 sets |

`limits.max_record_bytes` stays 65536; it was measured against the largest `cnsa` `Reclaim` (24302 bytes, `docs/tuning/record-bytes.md`).

## Spec issues

From the final REVIEW.md (round 3):
1. **SPEC 2 conflicts with SPEC 6.3 and PROTO §4.** On a version-1 genesis, an unlisted root or lane algorithm is now `E_ALGORITHM`, where 0.3 answered `E_MALFORMED`. A 0.3 log holding such an entry no longer replays. `CHANGELOG.md` says `Breaking: yes`. The owner either accepts this or amends PROTO §4 for version 1.
2. **D2.** §15.2 step 6 also refuses an `Assign` authorized on a lane of a retired algorithm. It is implemented as written, and the oracle follows it. The owner decides.
3. **PROTO §9 on version 1.** A version-1 quantum-day record naming one algorithm stays `E_MALFORMED`. PROTO §9 does not say so; amend §9 or SPEC 2.

From PLAN.md (these stand as written):
1. D10's red list was wrong at plan time.
2. SPEC 6.1 puts the spike before the baseline.
3. SPEC 10.4 puts the registry entries before the streams; they landed after.
4. See item 3 above.
5. D13 names `E_DUPLICATE_PARTY`; the build keeps `E_DUPLICATE`.
6. D2, as above.
7. PROTO §14.2 condition 3 for a version-1 `DomainLink` stays at id 5.
8. PROTO §3 against §12: which choices need version 2.
9. SPEC 5's "a key set explicitly wins" cannot be decided from a `Config` value.
10. The form of the S25 and S26 overrides.
11. The scheme-named version-1 fields were renamed.
12. The SPEC 6.5 key examples do not follow the key grammar.
13. D12 does not name a refusal code.
14. Which measurements have a `cnsa` side.
15. D5's "which claims keep older numbers" can only be "none".

From HANDOFF.md: the glossary entries "classical", "post-quantum", "ML-DSA", "genesis", "sealed submission", "static lane" and "root key" still use 0.3 wording.

The final REVIEW.md has no `Known-gap candidates` section.

## Manual checks owed

- Phases 0 to 3: none from the tasks. Every task logs `Manual check: none; covered by ./scripts/preflight.sh`.
- SPEC 10.5 leaves these with a person:
  - the merge, the tag and the release;
  - publishing the explainer site (`gh workflow run walkthrough.yml --ref main`);
  - the paper's own text;
  - the owner's decision on D2.
- Coverage gap to look at before merging:
  - The last green CI run, `preflight.sh --bench` and `fresh-clone.sh` were all at `fb35f8b` (P3-14). That predates S26, the version-2 simulation and the R1 and R2 fixes.
  - Since then, `kukulu_verify` (workspace tests), `soak.sh`, `demo.sh all` (26 of 26), `smoke.sh` and `recovery.sh` have run green.
  - Consider dispatching `preflight.yml` once more, or running `./scripts/fresh-clone.sh`, before merging.

## Review history

- Review 1: CHANGES REQUESTED.
  - Findings: 6.
  - Fix tasks: 4 (R1-01 to R1-04, all from review), plus 3 unblocked tasks (P1-07 with its skipped dependents, P2-12 and P3-12).
  - First round, so nothing could recur.
- Review 2: CHANGES REQUESTED.
  - Findings: 2.
  - Fix tasks: 2: R2-01 (from mutation) and R2-02 (from review).
  - Recurred: yes. Both findings are on the P1-08 and P1-09 simulation work that round 1 unblocked: the I13 and I14 checks, and the re-anchor half of the P1-08 defect fix.
- Review 3: APPROVED.
  - Findings: 0. Fix tasks: 0.
  - This was a notes-only approval. Its `## Notes` flags:
    1. Two surviving call-site mutants in `runner.rs`.
    2. CI and preflight have not been re-run since P3-14.
    3. The spelling "normalised" in two test lines that match 0.3 script messages.
    4. A trailing space at `docs/guide/13-verification.md:91`.
    5. Five advisory items still open from round 2:
       - S26-E4 does not print `root_alg`.
       - The network env `genesis` panics on version 2, by design.
       - `seed_len().saturating_sub(64)` appears outside `hw-crypto`.
       - `algorithm_facts` recomputes `retired` instead of calling `retired_at`.
       - The adversary's forge uses only the version-1 ordering row.
    6. A codebase note on the `entropy` helper.
- No round was non-converging.

## Pipeline friction

1. implement, plan-dependency-order: PLAN P1-07 (hw-sim version-2 worlds) depends only on P1-04/P1-05 but needs a sequencer and participant that open a DomainGenesis, which P2-02 to P2-04 build later; the dependency list omits them, so the task cannot be implemented in order.
2. implement, verify-scope: Stream-mode kukulu_verify scans the whole repo and returned ok:false on five constraint hits already present at the stream's base (earlier serial tasks), in files the stream protocol forbids the docs stream to touch. It cost time to prove they were pre-existing; verify could mark hits that exist at the base commit.
3. implement, verify-timeout: The planner's 2400 s timeout for `cargo test --workspace --locked` in docs/kukulu.json is shorter than the suite takes under kukulu_verify on this host (it passes in preflight in about 1500 s on a warm build), so P3-14 lost two 40-minute runs and earlier tasks skipped the full verify.
4. implement, stall: The implement Stop hook re-blocks while a command started under the background-run protocol is still running, although the protocol says to end the turn and wait for the completion notice; the implementer has to hold the turn open with a blocking wait instead.
5. review, stall: kukulu_mutate with confirmKill on a targeted cargo filter: the mutated run finished quickly and named the expected failing test, but the confirm re-run on the unmutated tree timed out at the full 40-minute cap with empty output, turning a clear kill into "inconclusive" and costing 40 minutes.
6. review, tool-result: kukulu_mutate reported "killed: true / the tests caught the mutation" for a targeted run that had timedOut: true with empty output (crates/hw-ledger/src/reassign.rs, timeoutMs 1200000). A timeout should be inconclusive, not a kill. Also the only targeted command runs `cargo test --workspace`, so a mutant in a crate near the root relinks and first-launches ~150 test binaries on this macOS host and exceeds the 40-minute cap; a per-package targeted command would make such mutants feasible.
7. implement, stall: kukulu_verify timed out `cargo test --workspace --locked` at the 40-minute cap on P1-07 after a rebuild (first launch of many freshly linked test binaries on macOS); the whole verify had to be run again.
8. implement, tool-refusal: P3-12 was unblocked with crates/hw-cli/tests/check_docs_script.rs added to Files touched but stayed in the 'figures' stream of wave 2; kukulu_verify in the worktree refused because that path triggers the exclusive demo.sh all.
9. review, tool-verdict: kukulu_mutate reported killed: true with verdict "killed: the tests caught the mutation" for a targeted run that timed out after 40 minutes with empty output (crates/hw-participant/src/lanes.rs). A timeout should be inconclusive, not a kill; the reviewer had to read timedOut to avoid counting it.
10. review, tool-misreport: kukulu_mutate with confirmKill on crates/hw-participant/src/lanes.rs reported "inconclusive: also fails without the mutation" when the confirm re-run had only timed out (timedOut: true, rebuild after restore past 40 min); the mutated run had failed on the expected assertion (params.rs:354). A timed-out confirm should be reported as such, not as a failure on the clean tree; cost about 40 minutes.

## Suggested CLAUDE.md additions

- A debug `cargo test --workspace --locked` takes about 30 minutes on this host (16 to 25 minutes under preflight) and has several times passed the 40-minute cap of `kukulu_verify`. Raise `timeoutMs` in `docs/kukulu.json` before the next flight.
- Editing any source file in `hw-participant`, even to restore it, relinks many test binaries. A new binary's first launch can take 36 s for 4 s of tests.
- The `no-algorithm-names-outside-table` and `honest-transcript` constraints are line patterns. They match comments, and `honest-transcript` spans from any string quote to `Outcome::Accepted` on the same line. Run the full verify so that hits do not pile up.
- The `p384` 0.14 signer is not low-S, and its verifier accepts high-S. The lane normalizes on sign and rejects on verify.
- P-384 lane keys take 48-byte candidates, and `keypair_from_bytes` returns `None`. A loop retrying it never ends, so use `keypair_from_candidate`.
- A figure added under `docs/figures/` also needs an entry in the fixed `FIGURES` list in `crates/hw-cli/tests/check_docs_script.rs`.
- The readme test reads `README.md` text such as "version-1" as an unclaimed number.
- `SimLink` must forward `genesis_versioned` and `submit_form`.
- `sim.steps` is 2000, so a soak beyond about 30 seeds is slow.
- The scripts' `sed` is GNU on this host: use `sed -i`, not `sed -i ''`.
- `entropy` in `crates/hw-participant/tests/params.rs` repeats within a few draws. Use `counted_entropy` where submission ids matter.

## Advisory mutation survivors

From REVIEW.md round 3, Note 1:

1. **The runner's own call sites are still unchecked (advisory).** R2-01 took the factored route that round 2 allowed. Removing a check from `check_batch` or `check_replay` is now caught. Two mutants of the call sites still survive:
   - The runner keeps only I5 from `check_batch` (`runner.rs:2122`).
   - `final_checks` calls `check_i4` in place of `check_replay` (`runner.rs:2176`).

   No whole run can trip I13 or I14 first, because the oracle reports I7 earlier, so these call sites are held by reading only. The remaining risk is one line each. A test that runs `hw_sim::run` with a sabotaged `Applier` and reaches I13 or I14 would close it.

## Breaking call

Breaking: yes. `CHANGELOG.md` `## [0.4.0]` has a `### Breaking changes` section. On a version-1 genesis, an unlisted algorithm is now `E_ALGORITHM` instead of `E_MALFORMED`, so a 0.3 batch log holding such an entry no longer replays. No disagreement.
