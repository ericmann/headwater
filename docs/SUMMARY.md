# Summary: build/2026-11-27 (headwater)

**Merge:** `build/2026-11-27`, base `c7dc19f1f788` → head `f2cb4eb`, 187 commits, 3 reviews, final verdict **APPROVED** (review 3). 77 of 77 tasks are done, and none is blocked or skipped.

## What was built

**Phase 0, scaffold and primitives (P0-01 to P0-17).** This phase set up the Cargo workspace with a pinned toolchain, the license and NOTICE files, and the header and dependency check scripts. A spike confirmed that the cryptographic crates build together. `hw-types` got the one canonical encoder (`canon`), the identifiers, algorithm ids, tags and rejection codes, every record type, and a `Config` that holds every SPEC 5 key. `hw-crypto` puts each scheme behind a trait: ML-DSA (FIPS 204 vectors), SLH-DSA-SHA2-128s (FIPS 205 vectors), P-256 and Ed25519 lanes, single-use lane key derivation and commitments, hybrid X25519+ML-KEM-768 sealed submissions (FIPS 203 vectors), a Falcon-512 wrapper used only by benchmarks, and a registry with a sizes report.

**Phase 1, the ledger (P1-01 to P1-13).** `hw-ledger` is a pure crate. It holds the state and state digest, client-side record builders, party registration, delegations with supersession and revocation, the batch Merkle tree and evidence bundles. It also runs the submission pipeline: structural checks, the link step, window checks and a stub interpreter. Batches are built, attested, verified and replayed. Property tests show that apply never panics and that replicas agree, and scenarios S1 to S5 run as in-process ledger tests.

**Phase 2, contracts and the network (P2-01 to P2-18).** `hw-contracts` adds the template trait, the registry, the authority-set interpreter and the `Iou` template, and replaces the stub interpreter. `hw-sequencer` provides the clock, queue, record time, batching, an append-only log and an HTTP service. `hw-participant` provides the keystore, sequencer link, replay, lanes with pipelining, the holder rule with re-anchoring and the drop hook, and an HTTP API. The `hw` CLI covers operator commands and evidence. This phase also added the demo framework with honest transcripts, scenarios S1 to S7, the Dockerfile and compose topology, and `scripts/demo.sh`, which runs one compose cycle per scenario. Lane count, lane lifetime and the sequencing window were tuned.

**Phase 3, quantum day and multi-party control (P3-01 to P3-12).** This phase added `QuantumDay` records, rule 11 and the ban on `Chain` delegations after the cutover. It added the `Proposal` and `Treasury` templates and ledger scenarios S8 to S10. Participants gained `Static` lanes and switch to them automatically. The CLI gained governance keys, quantum-day scheduling, treasury commands and multi-party submissions. Demo scenarios S8 to S10 were added and the quantum-day notice period was tuned.

**Phase 4, adversary, benchmarks and documentation (P4-01 to P4-13).** `hw-adversary` observes, waits, recovers and forges, and runs as a service with a network tap, a front-runner, a control API and a compose profile. This phase added scenarios S11 and S12, the adversary-delay tuning, and `hw-bench` (results model, sizes, primitive timings, in-process and end-to-end throughput, arithmetic rows and a report generator). It also added `compose.bench.yaml` and `scripts/bench.sh`, the batch and pipeline tuning, a committed full run (`docs/bench/RESULTS.md`), the README and `docs/spikes/pipelining.md`.

**Review fixes (R1-01, R1-02, R2-01, R2-02).** Adversary and CLI HTTP timeouts, poll waits and retry counts now come from `Config`, and a new `no-literal-durations` constraint enforces this. Tests were added for the canon length guards, for `HttpAdversary`'s 404 retry window and for the CLI's HTTP timeout.

## Decisions that shaped it

From PLAN.md:
- Open question 1 (multisig prototype): `docs/prior/multisig/` is absent, so PROTO §10 stands as written.
- Open question 2 (SLH-DSA parameter set): the default stays `slh-dsa-sha2-128s`. The demo would switch to `ml-dsa-65` only if a scenario went over `demo.max_scenario_secs`, and none did.
- Open question 3: the batch store is an append-only `batches.log`, with no database.
- Open question 4: both servers use `axum` on `tokio`, and every client uses blocking `ureq`.
- Open question 5: Ed25519 lanes are built, tested and benchmarked, but scenarios run `p256` only.
- Open question 6: the pipelining leak is handled by the holder rule only (P2-09). Fix ideas are in `docs/spikes/pipelining.md` and are not built.
- Open question 7: rejected envelopes stay in the batch with their code.
- `AlgId` is a u8 equal to the 0-based row of the PROTO §3 table (P0-05).
- Hash and signing inputs are the listed fields, canon-encoded in order. A signature signs the 32-byte `H` output (P0-06).
- A structurally invalid identity record is rejected with `E_MALFORMED` (P1-03, P1-04).
- Phase 1 builds rules 1 to 10 and 12, including the `Static` link step. Phase 3 adds `QuantumDay`, rule 11 and the `Chain` ban.
- `demo.sh` runs one compose cycle per scenario (`up`, `hw demo <id>`, `down -v`), with `deploy/scenarios/default.env` plus an optional `<id>.env`. Compose forwards `HW_*` as `${VAR:-}`, and the config loader ignores empty values.
- `HW_DEBUG_DROP` accepts `*` in the lane position (P2-09).
- S7's 400 creates are self-issued `Iou`s, and its second action transfers existing ones (P2-15).
- Governance keys are created by `hw governance init --if-missing` in the sequencer container's command, into a volume shared with `demo` (P3-07).
- S11's tap is a forwarding proxy in `hw-adversary`, and participant-b runs unsealed (P4-02).
- The `direct-ecdsa` bench mode is a `Static` `p256` lane, allowed only when `bench.allow_classical_static` is set (default `false`).
- `hw-sequencer` and `hw-participant` are each a library plus a binary. HTTP command bodies carry `command_hex`. Lane creation and `POST /v1/commands` gained optional fields beyond SPEC 6.4 (P2-08, P2-10).
- The escrow writer is built in Phase 2 (P2-08) so that S2 can sign with `sk_1`.
- `verify_evidence` also checks the entry's record time against the header's window (P1-06).
- `Execute` or `Expire` by a non-member fails with `E_CHOICE_FAILED` (P3-03).
- Signing is deterministic and key generation is seeded. Only binaries and `hw_crypto::os_random` read the OS generator.
- The dev profile uses `opt-level = 3` for dependencies. Falcon lives in `hw-crypto`.
- The targeted test command uses `grep -Ec … >/dev/null`, and `bench.sh --quick` is an `extraVerify` for `crates/hw-bench/`.
- Work ran in three parallel waves (crypto schemes, identity versus Merkle, quantum day versus treasury). Everything else ran serially.

Interpretation choices (PROGRESS.md and HANDOFF.md, deduplicated):
- P0-02: the root manifest is also checked for crypto crates.
- P0-04: a `BTreeSet` decode accepts unsorted or duplicate input, and a count saturates at `u32::MAX`.
- P0-05: the ordering, governance and seal rows get unique algorithm names.
- P0-06: `bytes` fields in preimages are length-prefixed, and `QuantumDay.affected` is a `Vec<u8>`.
- P0-07: the `max_len` of `decode_batches` bounds each frame and each batch's lengths. Every caller passes `u32::MAX` (review 1 note).
- P0-10: the ML-DSA KATs use the vector's context through `ml_dsa` directly, and scheme verification is checked on the empty-context cases.
- P0-11: `KeyPair.sk` for SLH-DSA is the 64-byte FIPS 205 secret-key encoding, not the seed.
- P0-12: the RFC 6979 `s` is compared after low-S normalisation. The second Ed25519 vector signature was confirmed against the library output.
- P0-13: the "different indexes and seeds" test is a deterministic 8×8 sweep, not a proptest.
- P0-14: `mlkem_sk` is the 64-byte `d||z` seed, and `seal` returns `None` on a non-contributory X25519 exchange.
- P0-15: Falcon's `sig_len` is the fixed size. Wrong-length keys and signatures are rejected up front.
- P1-01: `static_lane_alg` falls back to ML-DSA-44 when the name is unknown.
- P1-02: lane key indices are 1-based (PROTO 4.5).
- P1-05: `proptest` is a dev-dependency of `hw-ledger`.
- P1-11: scenarios use `p256` lanes and SLH-DSA roots, which take about 37 s in a debug build.
- P3-01: approvals are verified with ML-DSA-65. The notice is `min_notice_ms * 1000`, saturating. `affected` must be the two distinct ids `p256` and `ed25519`.
- P3-02: the ledger tests for S8 and S9 install governance (3 members, threshold 2) by mutating state after genesis. The `Static` lane algorithm is ML-DSA-44.
- P3-03 and P3-04: a non-member `Propose` gets `E_AUTHORIZATION`, and an empty members list gets `E_BAD_ARGS`.
- P3-05: S10's threshold-crate check reads `Cargo.lock` through `include_str!`. A test's unknown template was renamed to `Nonesuch`.
- P3-06: a `Static` lane key is `derive_lane_key(seed, 0)`. "Effective" means `quantum_day <= latest verified record time`. After the cutover only `Static` lanes are used, and a command rejected `E_QUANTUM_DAY` that is not pinned to a lane is re-signed on a `Static` lane. Classical lanes are not re-anchored.
- P3-07: `hw governance init` refuses to overwrite keys without `--if-missing`. `schedule_quantum_day` returns `E_MALFORMED` if the record is never sequenced. The compose sequencer runs `chmod a+r` on the demo governance seeds.
- P3-08: `treasury_create` takes `TreasuryTerms`. There is no `Busy` retry while co-authorizations are collected, because a retry would consume a second link.
- P3-09: S8's D1 is the digest of the last batch before the effective time, and D2 comes from the later rejection batch. S9's offsets are named constants.
- P3-10: T and A share participant a through a `Via` wrapper. A throwaway registration after the quantum day moves every node to `Static` lanes.
- P3-11: the quantum-day notice default changed from 3000 to 1000 ms.
- P4-01: `observe_body` takes an explicit `sealed` flag. The forged lane seed is the recovered secret, and the wait of tau goes through an injected sleeper.
- P4-02: `QueueAccess` takes `&self`. The front-run forgery's next commitment is all zeros. `Observed::counts` was added.
- P4-03: `LocalAdversary` advances the test clock instead of sleeping. The in-process tap is a `TapLink`. The `HttpAdversary` 404 retry window was later made to follow `Config` (R1-01).
- P4-04: an in-process `Pacer` stands in for the batch timer. `front_run` refuses the in-memory queue unless `HW_DEBUG_QUEUE=1`. The S12 warm-up polls the feed instead of calling `settle`.
- P4-06: verify time is repeated verification of one signature, and sign time uses a distinct message per operation.
- P4-07: `Counts.transactions` is 20,000 for a full run and 200 for a quick one. `measure_exact` shows that `direct-ecdsa` is refused by default. `serde_json` needs `float_roundtrip`.
- P4-08: report numbers use shortest round-trip formatting, and prose carries no digits.
- P4-09: each worker owns one participant. Send times and arrival times are joined after the run, and only submissions inside the measured window count.
- P4-10 and P4-11: there were ten quick tuning runs. `RESULTS.md` is committed as generated, with 11 level-two headings, 9 of them measurements.
- P4-12: the README's scenario titles are checked against `hw demo --list`.
- R1-01: feed wait is `submit.max_sequencing_ms`, and feed timeout is 4× that. Retry pause is `batch.interval_ms`. HTTP timeout is `demo.max_scenario_secs`. Observe retries are `max_scenario_secs*1000/interval_ms`. No new `Config` key was added.

## Assumptions still in play

| Key | Final default | Status |
|---|---|---|
| `batch.interval_ms` | 50 | Tuned (P4-10), kept |
| `batch.max_entries` | 2000 | Tuned (P4-10), kept |
| `lane.pipeline_depth` | 8 | Tuned (P4-10), kept |
| `lane.max_uses` | 10000 | Tuned (P2-11), kept |
| `lane.ttl_secs` | 3600 | Tuned (P2-11), kept |
| `lane.lanes_per_party` | 4 | Tuned (P2-11), kept |
| `submit.max_sequencing_ms` | 2000 | Tuned (P2-11), kept |
| `quantum_day.min_notice_ms` | **1000** | Tuned (P3-11), **changed from 3000**. This now disagrees with SPEC 5 |
| `demo.max_scenario_secs` | 60 | Tuned (P2-18), kept. The slowest scenario is S12 at about 16.6 s |
| `adversary.tau_ms` | 200 | Tuned (P4-05), kept |
| `bench.target_tps` | 10000 | Still a guess. It is used only in arithmetic. The measured `headwater-p256` rate was about 418 tps in quick runs and 305.5 tps in the full run |

## Spec issues

Edits for SPEC.md, from PLAN.md. Each was resolved in the build as noted, and the SPEC text should be updated to match:
1. Algorithm ids are not defined. The build uses the 0-based PROTO §3 row.
2. The hash-input encoding of variable-length fields is not stated. The build canon-encodes them with a length prefix.
3. There is no code for a structurally invalid registration or delegation. The build uses `E_MALFORMED`.
4. SPEC 8's split between Phase 1 and Phase 3 is ambiguous. The build puts rules 1 to 10 and 12 in Phase 1 and rule 11 in Phase 3.
5. One `docker compose up` cannot run S1 to S12, but SPEC 7 describes `demo.sh` as a single cycle. The build runs one cycle per scenario.
6. `HW_DEBUG_DROP=<lane-id>:<index>` cannot be set when the container starts. The build accepts `*`.
7. S7's "final count 400" contradicts its second action. The build transfers existing `Iou`s.
8. S2 needs `sk_1`. The build uses the escrow from SPEC 6.5 and builds it in Phase 2.
9. S3 and S4 need lane-window, `supersedes` and lane-pinning fields that SPEC 6.4 lacks. The build adds optional API fields.
10. S5's three tamperings need a record-time check in `verify_evidence`.
11. `direct-ecdsa` has no PROTO lane. The build adds `bench.allow_classical_static`, an extra config key.
12. Governance keys must exist before genesis. The build creates them in the sequencer container.
13. S11's tap is impossible on a bridge network. The build uses a forwarding proxy.
14. S12 needs two values of tau in one scenario. The build takes a per-request `tau_ms` and a wider batch interval.
15. SPEC 7's `grep -Eq` under `pipefail` fails green runs. The build uses `grep -Ec … >/dev/null`.
16. `bench.sh` is excluded from verify. The build makes `--quick` an `extraVerify`.
17. PROTO §10 does not say who may call `Execute` or `Expire`. A non-member gets `E_CHOICE_FAILED`.
18. `demo.sh` has no build step. The script builds the image on every run.
19. A compose network marked `internal` cannot publish ports. The build uses a private bridge network with ports published on 127.0.0.1.
20. SPEC 7 asks for `from` on `build`, which Kūkulu refuses. The build moved it to an `extraVerify` for `deploy/`.

From the reviews (raised in rounds 1, 2 and 3, still open):
- **Notice default.** SPEC 5 lists `quantum_day.min_notice_ms` = 3000, but the code default is 1000 (P3-11). Update the SPEC 5 table or revert the default.
- **Who holds the treasury party.** SPEC 4's sentence "Governance keys and the treasury party live in the demo service's volume" contradicts "The participant is the only process that holds lane seeds and root keys". The build puts T on participant a. Drop "and the treasury party".
- **Targeted mutation command.** In `docs/kukulu.json`, `mutation.targeted.cargo` pipes through `tee /dev/stderr`, which fails under `kukulu_mutate`. Change it to `tee /dev/fd/2`. This is a config fix, not a SPEC one.

- **Known-gap candidates:** none.

## Manual checks owed

All of these are `NOT VERIFIED (human)`.
- **Phase 0:**
  - Read `docs/spikes/P0-crypto-crates.md`.
  - Run `cargo test --workspace --locked -- sizes --nocapture` and compare the sizes with PROTO §3.
  - Read each `tests/vectors/*/SOURCE.md` and confirm the vector provenance.
- **Phase 1:** run `cargo test -p hw-ledger -- scenario --nocapture` and read the five transcripts. Each should end in PASS for the right reason.
- **Phase 2:** run `docker compose -f deploy/compose.yaml up`. Issue an `Iou` from A to B, transfer it to C with `hw`, and confirm that `hw status` shows the same `state_digest` on all three participants.
- **Phase 3:**
  - Run `./scripts/demo.sh S8` and read `out/transcripts/S8.txt`. B's pre-cutover `Iou` should be exercised on a `Static` lane under the same contract id, and `state_digest_D1` should equal `state_digest_D2`.
  - Run `./scripts/demo.sh S10`. T's lane uses should be 1 after the create and still 1 after the execute.
- **Phase 4:**
  - Run `./scripts/bench.sh` on the target machine and read `docs/bench/RESULTS.md`.
  - Run `./scripts/demo.sh all` from a fresh clone on a second machine.
  - Read `README.md` against `docs/protocol.md` §13.
- **Review fixes:** for R1-01, R1-02, R2-01 and R2-02, the implementer applied the mutants by hand. Review 3 re-ran them with `kukulu_mutate`, but there has been no human check.

## Review history

- Review 1: CHANGES REQUESTED. 2 findings and 2 fix tasks (R1-01, R1-02): 1 from review (literal durations against SPEC 3.6) and 1 from mutation (canon length guards). No recurrence.
- Review 2: CHANGES REQUESTED, flagged as non-converging. 2 findings and 2 fix tasks (R2-01, R2-02), both from mutation. No task id recurred, but both findings were mutation survivors in code that R1-01 had just written.
- Review 3: APPROVED. 0 findings and 0 fix tasks. This is a **notes-only approval**. Its `## Notes` flagged a near-equivalent survivor in `adversary_api.rs:169` (see below), the timeout formula repeated in four places (readability only), and an observe window that spans the whole scenario budget (only the failure path pays for it). None of these was queued as work.

## Pipeline friction

- plan / doc-mismatch: the plan-build skill says any verify, extraVerify or build command may be an object with a `from`, but kukulu_plan_commit refuses `from` on a build entry ("only valid on verify and extraVerify"). SPEC asked for `from` on build, so this cost one refused commit. The skill text should say that build takes no `from`.
- review / tool-refusal: the mutation.targeted 'cargo' command pipes through `tee /dev/stderr`, which fails under kukulu_mutate ("tee: /dev/stderr: No such device or address"), so every targeted mutant reports killed regardless of the tests. The reviewer had to fall back to the full `cargo test --workspace --locked` verify command for each mutant.
- Unlogged: the implementer reported in rounds 1 and 2 that `kukulu_mutate` was not available to it, so it applied mutants by hand.
- Unlogged: no contamination score or attestation bundle was made. Clean-room mode is not active, so none was expected.

## Suggested CLAUDE.md additions

- `scripts/demo.sh` runs the demo container as the host uid, while the sequencer creates governance seeds as uid 10001 with mode 0600. The compose sequencer command therefore runs `chmod a+r /governance/member-*.key` (demo-only keys). Without it, `schedule_quantum_day` returns `E_MALFORMED`.
- A participant learns that a quantum day is effective only when it applies a batch whose record time is at or after it. Tests and S10 sequence a throwaway registration after the effective time.
- `RefCell<&mut dyn DemoEnv>` is invariant in its lifetime. Build such a cell in its own function that takes the environment by reborrow.
- `serde_json` needs the `float_roundtrip` feature for an `f64` results file to round-trip exactly (`hw-bench`).
- Over compose, a quantum day is one-shot per ledger, so S8 and S9 cannot share an environment.
- `COMPOSE_PROFILES` in a scenario's `.env` (S11, S12) activates the `adversary` service through `demo.sh`'s `--env-file`.
- Raising `HW_BATCH_INTERVAL_MS` slows every `HttpEnv::settle`, which is why S12 is the slowest scenario at about 16.6 s.
- The ledger recomputes `state_digest` over every active contract in each batch, so throughput falls as a long benchmark run accumulates contracts.
- A shell helper that assigns a variable used by another loop will silently clobber it (P4-05).
- Edition 2024 clippy demands let-chains and `is_multiple_of`. Run `cargo clippy` before `kukulu_verify` (P0-02, P0-05).

## Advisory mutation survivors

- **Advisory survivor in `crates/hw-cli/src/demo/adversary_api.rs:169`.** The mutant `attempt < self.retries` → `attempt <= self.retries` survives. It is close to equivalent. On the last attempt it adds one extra `pause` and then falls out of the loop to `Err("adversary: the key was never observed")` instead of returning the 404 text. The call count and the `Err` result do not change.
  - This round is past `review.mutationFixRounds` (2), so it is not a task.
  - A test that wanted to pin it would assert the narrow-window error message, or that the elapsed time is below `(retries + 1) × pause`.

## Breaking call

Breaking: no. This is a greenfield build: the base holds only docs and config, so there is no public interface, config default or behavior that an existing user relies on. SPEC lists no breaking changes, and there is no CHANGELOG.md.
