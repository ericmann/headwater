# Headwater 0.2 build progress

Branch: build/2026-11-27-2
Started: 2026-11-27T21:17:35.623Z

## Tasks

- [x] P0-01 Workspace version 0.2.0 and CHANGELOG.md
- [x] P0-02 One HTTP timeout function and the adversary retry survivor
- [x] P0-03 Automated replacements for three 0.1 manual checks
- [x] P0-04 scripts/preflight.sh with the steps that exist
- [x] P0-05 Workflow reduced to one preflight step
- [x] P0-06 Phase 0 end: preflight green, push
- [x] P1-01 Vector extractor, SOURCE.toml and re-extracted ML-DSA vectors
- [x] P1-02 Re-extracted SLH-DSA and ML-KEM vectors
- [x] P1-03 Classical vectors from the RFC texts
- [x] P1-04 scripts/check-vectors.sh
- [x] P1-05 Structured transcript events, assertion ids and the JSON sink
- [x] P1-06 Transcript normaliser and typed measured values
- [x] P1-07 Negative-control harness; S1 assertions and controls
- [x] P1-08 S2, S3 and S4 assertions and controls
- [x] P1-09 S5 and S6 assertions and controls
- [x] P1-10 S7 assertions and controls
- [x] P1-11 S8 and S9 assertions and controls
- [x] P1-12 S10 assertions and controls
- [x] P1-13 S11 and S12 assertions and controls
- [x] P1-14 Expectation coverage, golden transcripts and bless-transcripts.sh
- [x] P1-15 demo.sh compares compose transcripts with the goldens
- [x] P1-16 scripts/mutants.sh
- [x] P1-17 Mutation pass: run and record
- [x] P1-18 Mutation survivors in hw-types and hw-contracts
- [x] P1-19 Mutation survivors in hw-ledger and lane_key.rs; mutants --check in preflight
- [x] P1-20 Phase 1 end: preflight green, push
- [x] P2-01 Config keys for the simulation and the benchmark floor
- [x] P2-02 Applier hook for a ledger under test
- [x] P2-03 Participant restart: lanes after a restart
- [x] P2-04 hw-sim crate: seeded randomness and the in-memory world
- [x] P2-05 hw-sim model written from the protocol
- [x] P2-06 hw-sim workload generator and expected outcomes
- [x] P2-07 hw-sim runner
- [x] P2-08 hw-sim invariants I1 to I7
- [x] P2-09 hw-sim network faults
- [x] P2-10 hw-sim restart faults
- [x] P2-11 hw-sim command line, fixed seed list and simulation.md
- [x] P2-12 Sabotage tests
- [x] P2-13 scripts/soak.sh
- [x] P2-14 Tuning: simulation fault rate and soak size
- [x] P2-15 Command-line pieces the scripts need
- [x] P2-16 scripts/smoke.sh
- [x] P2-17 scripts/recovery.sh
- [x] P2-18 Phase 2 end: preflight green, push
- [x] P3-01 Benchmark keys, scheme sizes and the Docker version
- [x] P3-02 hw-bench median and the side-by-side report
- [x] P3-03 hw-bench check and thresholds.toml
- [x] P3-04 Tuning: state digest cost
- [x] P3-05 Evidence slots
- [x] P3-06 scripts/evidence.sh
- [x] P3-07 Evidence run: baselines from three full benchmark runs
- [x] P3-08 Tuning: benchmark floor ratio
- [x] P3-09 docs/api.md and the route test
- [x] P3-10 Claims ledger and README claim ids
- [x] P3-11 Storyboard and hw tour check
- [x] P3-12 hw tour build and docs/video/README.md
- [x] P3-13 scripts/tour.sh and the tour step of preflight
- [x] P3-14 Phase 3 end: preflight green, push
- [x] P4-01 Guide skeleton: actors, glossary and the test file
- [x] P4-02 scripts/check-docs.sh
- [x] P4-03 Guide page: cryptography {stream: guide-protocol}
- [x] P4-04 Guide page: identity and lanes {stream: guide-protocol}
- [x] P4-05 Guide page: submissions {stream: guide-protocol}
- [x] P4-06 Guide page: ordering and evidence {stream: guide-protocol}
- [x] P4-07 Guide page: contracts {stream: guide-protocol}
- [x] P4-08 Guide page: quantum day {stream: guide-system}
- [x] P4-09 Guide page: adversary {stream: guide-system}
- [x] P4-10 Guide page: running and operating {stream: guide-system}
- [x] P4-11 Guide page: code map {stream: guide-system}
- [x] P4-12 Guide page: verification {stream: guide-system}
- [x] P4-13 Guide page: the problem {stream: guide-context}
- [x] P4-14 Guide page: limitations {stream: guide-context}
- [x] P4-15 Guide page: white paper map {stream: guide-context}
- [x] P4-16 Guide page: prior art {stream: guide-context}
- [x] P4-17 Guide page: design rationale {stream: guide-context}
- [x] P4-18 Guide index, glossary completion and link checks
- [x] P4-19 Guide coverage of protocol sections and vocabulary
- [x] P4-20 Guide content checks: sizes, worked examples, rules, code map, flows
- [x] P4-21 scripts/fresh-clone.sh
- [x] P4-22 Phase 4 end: fresh clone and the CI dispatch
- [x] R1-01 I7 excuses a commitment-mismatch loss only for multi-party submissions
- [x] R1-02 Seed-named hw-sim regression test for the P2-14 participant restart defect
- [x] R1-03 Failing fixtures for the qubit, brace and placeholder-name rules of hw tour check

## Log

(one entry per task, appended by implement)

### P0-01 — 87bb305

Added repo_docs.rs with the 4 changelog tests; CHANGELOG.md with 0.2.0 and 0.1.0 entries; workspace version 0.2.0, Cargo.lock refreshed (only the nine workspace packages changed). The 0.1.0 literal in repo_scripts.rs is a fixture manifest, left as is. Later phase-end tasks extend the 0.2.0 bullets.

### P0-02 — c4fa73a

hw_sequencer::boot::http_timeout is the single formula; hw-cli commands and adversary_api re-export it; http_env.rs and upstream.rs call it. Tests added in hw-sequencer/tests/boot.rs and hw-cli/tests/http_env.rs. Mutant `attempt <= retries` applied by hand: last_attempt test failed; restored. Retry loop code unchanged (Interpretation). Note: kukulu_verify runs demo.sh all (~minutes) whenever hw-cli/adversary/sequencer touched.

### P0-03 — 9621d2b

Added spike_versions_match_cargo_lock (14 pairs), protocol_section_3_table_matches_hw_crypto (5 rows), and the README limitation table (keys equal the 5 parsed PROTO 13 items; phrases checked inside the Limitations section). No document needed fixing. Note: Question 4 heading itself names the crates, so the test skips the heading line.

### P0-04 — 7c57736

scripts/preflight.sh with a step table (name|command|flags late/docker/bench); later tasks add a row. 10 tests in preflight_script.rs using fixtures/fake-cargo.sh and logging stub sibling scripts; repo_scripts.rs test over scripts/*.sh. Skip-reason precedence: --quick, --no-docker, no --bench, after failure. ./scripts/preflight.sh --quick ended preflight: PASS (test 30s). Step output logged to out/preflight/<step>.log.

### P0-05 — 0762b62

Workflow now: checkout, rustup show, cache, one Preflight step assembling --scenarios/--bench from inputs, artifact upload. 3 workflow tests in repo_docs.rs (line-based parsing, run: text extraction incl. block scalars). Input descriptions reworded (no demo.sh/bench.sh text). Not dispatched.

### P0-06 — d4a01e4

Phase 0 end. CHANGELOG 0.2.0 extended with four bullets. kukulu_verify (no files) green. ./scripts/preflight.sh --bench: typecheck/fmt/clippy/headers/deps PASS, test 30s, demo 148s, bench 78s, last line preflight: PASS. Push: pushed to origin.
Manual check: none; covered by ./scripts/preflight.sh
Manual check: NOT VERIFIED (human)

### P1-01 — 2594243

tests/vectors/extract.py (stdlib only, python3 -I; FORMATS dict: add a row per format; --format and --regenerate modes), mldsa/SOURCE.toml (4 [[file]] entries with url, upstream_sha256, format, group, ids, sha256), SOURCE.md deleted. vector_provenance.rs: KNOWN_FORMATS const must be extended by later vector tasks; test covers every dir with a SOURCE.toml. sha2 0.11 added as hw-crypto dev-dep. Regenerated values identical to old files (only formatting). Upstream ACVP files at commit 975de31e: keyGen sha256 e67ee654..., sigVer 47cdd631.... regenerate twice: git diff stat unchanged. Regenerate mode expects upstream files named by their sha256 in --upstream-dir. mldsa_kat.rs needed no change.

### P1-02 — f30c2ec

extract.py gained acvp-slhdsa-keygen/-sigver and acvp-mlkem-keygen/-decap. SOURCE.toml added in slhdsa/ and mlkem/, SOURCE.md deleted. Groups: SLH keyGen 1, sigVer 19, ML-KEM keyGen 2 (ML-KEM-768), encapDecap 5 (ML-KEM-768 decapsulation; old SOURCE.md named no group). Re-extracted values identical to the old files (formatting only). Edited vector_provenance.rs KNOWN_FORMATS (not in the task's file list) - later format additions must do the same. Upstream files (SLH sigVer is 30 MB) downloaded to scratchpad, named by sha256.

### P1-03 — 878d4d9

Formats rfc6979-p256-sha256 (group A.2.5, ids sample/test) and rfc8032-ed25519 (group 7.1, ids 1-3) added; FORMATS functions now take raw bytes (acvp ones wrap json.loads). Page breaks/headers stripped; message length cross-checked against the RFC's declared length. Old classical values all matched the RFC (the old Ed25519 test 2 signature equals the published one); TEST 3 added to the file and test. classical/SOURCE.md deleted; every vector dir has SOURCE.toml; tests no_vector_directory_lacks_a_source_toml, no_source_md_remains. Extractor rstrips lines, so sigver files with empty ctx changed whitespace only and their SOURCE.toml hashes were refreshed. Idempotent regenerate confirmed.

### P1-04 — 332d123

scripts/check-vectors.sh [--offline] [<root>]; extract.py --check/--list-urls hold the comparison logic. Step `vectors` added to preflight.sh after test (offline under --quick, so --quick now stops after vectors; preflight tests re-indexed to 9 steps). Fixture tests use fake-curl.sh and a tiny fake ACVP keyGen upstream (example.invalid). Real run: ./scripts/check-vectors.sh against the live sources printed ok (4 sources). Added two extra tests (empty SOURCE.toml, orphan directory).

### P1-05 — 82e596b

Transcript holds Vec<Event> (EventKind event/outcome/measured/note/check/assertion/verdict; typed fields incl Outcome); new assert_that/assert_outcome (`[S3] assert S3-E1 held: ...`), accessors events()/failed_assertions()/assertions_seen(), register_assertions(), to_json(), write_to writes .txt and .json. Scenario gained `assertions: &'static [&'static str]`; every sNN.rs has `pub const ASSERTIONS: &[&str] = &[]` (later scenario tasks fill them). Runner rule checks only when the list is non-empty. Transcript::lines() changed to return Vec<String>. 9 tests in tests/transcript.rs. S12 verdict line unchanged (demo.sh all passes).

### P1-06 — e65a817

demo/normalize.rs reads typed events: record times -> <tN> by first appearance (shared by event/outcome t= and measured_time), batch -> <batch>, durations -> <dur>, ids -> <kind-N> per kind (IdKind: lane, party, contract, submission, digest, key, nonce), env-dependent events dropped. Transcript gained measured_count/text/time/duration/id, env_dependent(closure), normalized(); write_to also writes <id>.norm.txt. Event gained text/value_kind/id_kind/unit/env_dependent (JSON emits env_dependent only when true). Runner's elapsed_secs is measured_duration(name, value, ""). Scenario files not yet converted (P1-07..13); plain measured() remains for stable values. 9 tests in tests/normalize.rs.

### P1-07 — 01c4ef0

tests/common/mod.rs: Tamper (DemoEnv decorator over Rc<RefCell<Box<dyn DemoEnv>>>, three participant proxies + adversary proxy) with Rules (typed hook vecs: batches, health, lanes, contracts, evidence, submission, quantum_day, adversary_bytes/evidence/front_run/observed) and run_tampered(id, rules) -> Tampered{passed, lines, failed}. S1 ASSERTIONS = S1-E1..E4; setup() kept unnumbered for S2+ (setup_checked takes the id). Digests via measured_id(Digest), sizes measured_count/text. negative_controls.rs: assert_control helper (scenario fails, verdict starts `[S1] FAIL <id>`, failed set == {id}); 4 controls + untampered test. Lesson: clippy type_complexity fires on Vec<Box<dyn FnMut..>> fields - use type aliases; dead_code fires on unused pub items in tests/common, so only add what a test uses. Run clippy before kukulu_verify (its output is huge).

### P1-08 — 8e13f1b

S2 (E1,E2), S3 (E1-E3), S4 (E1,E2) have ASSERTIONS and numbered checks; Expect lines with two checks reuse the id. measured_* typed methods and measured_id(lane) added (new transcript lines: lane/short_lane/lane_l1..l3). 7 controls in negative_controls.rs with helpers code(), accept_all_with(); Tamper unchanged. Control tricks: S2-E1 marks any repeated submission envelope accepted; S4-E1 flips only the first revoked submission; S4-E2 flips the only accepted submission to revoked.

### P1-09 — af04d57

S5 (E1,E2) and S6 (E1-E3) numbered; 5 controls added. Interpretation: S5 fetches evidence twice (tamperings from the 2nd fetch), picks the "other batch" by feed position not height; batch_height printed in env_dependent closure (varies by run history); parties/contract ids via measured_id. S6-E3 control learns A's root pk from the batches rule and appends it to A's contract args; S6-E2 uses a stand-in signatory [0xBB;32]. Stateful rules (call counter, Rc<Cell> shared between rules) work with the existing Rules; common/mod.rs unchanged.

### P1-10 — c8a7985

S7 ASSERTIONS S7-E1..E5; checks under one Expect line share the id; counts typed (measured_count/text/duration; the supersession gap is measured_duration with empty unit). 5 controls: E1 first submission() view rejected, E2 first mismatch entry accepted, E3 superseding delegation rejected, E4 Revoked entries accepted, E5 A's 2nd contracts() listing pops one. common/mod.rs unchanged. Counts that depend on scheduling (lane_uses, transfers_sent, later_submissions..., failed_commands) remain measured_count for P1-15 to classify.

### P1-11 — 299cfe1

S8 (E1-E6) and S9 (E1,E2) numbered; times via measured_time, digests via measured_id(Digest), contract id via measured_id(b_iou). S8-E5 includes the same-contract-id check (find_iou == Ok(b_iou)); S8-E6 = both sizes >0 and static > chain. 8 controls added with is_exercise() and quantum_day_call(n, outcome) helpers. Lesson: batches rules run on every feed read, so a control aimed at "the last X" must not match an earlier read - use nth() on a stable ordering.

### P1-12 — 59d834d

S10 numbered E1-E7 (all seven Expect lines); DemoEnv::dependency_names default method + env::package_names; Tamper.rules.dependencies. 7 controls. Honest-transcript pattern is line-based and fires on `"id", &o, &Outcome::Accepted, "text"` when rustfmt joins to one line - use a const ACCEPTED (no quotes on its line) or keep Outcome::Accepted on its own line. Control tricks: E1 first lanes() from a; E4 third lanes() from a; E6 second read of a list containing a Treasury.

### P1-13 — e3503e3

S11 (E1-E6) and S12 (E1,E2) numbered; S12 verdict line byte-identical in the compose run (PASS known gap demonstrated...). 8 controls using flip_nth_submission(n, from, to) and observed_call(n, early) helpers plus Rc-shared state between rules (genuine evidence; forged envelope bytes; honest submission id). common/mod.rs and scenarios.rs unchanged. All 12 scenarios now have ASSERTIONS and a control per id (S1:4, S2:2, S3:3, S4:2, S5:2, S6:3, S7:5, S8:6, S9:2, S10:7, S11:6, S12:2 = 44).

### P1-14 — 699b261

scripts/bless-transcripts.sh [<root>] (the only writer of docs/transcripts); 12 new goldens committed from its run. coverage.rs: scenarios.md Expect counts == registered ASSERTIONS (44), every id appears with holds:true in a passing run, negative_s<n>_e<k> exists for each. golden.rs: normalised == golden, stable across two runs, ENV_DEPENDENT_LINES (S5 = 1: batch_height; others 0), S8/S10 named assertions present. bless_script.rs with an inline fake cargo. Each in-process full run takes ~17s (S12 is wall-clock); golden.rs runs it 4 times in parallel. P1-15 must decide env_dependent for lines that differ over compose (S7 counts, S12 batch heights are normalised already).

### P1-15 — 5d2b287

demo.sh: HW_GOLDEN_DIR (default docs/transcripts), removes a stale <id>.norm.txt, after a passing run cmp -s norm vs golden, prints `demo: <id>: transcript differs from the golden` + diff -u, counts failure. fake-docker.sh writes the norm file into the -v mount (FAKE_NORM_<ID>, FAKE_NORM_NONE). Real compose run: 12 scenarios, 12 passed with every transcript equal to its golden. env_dependent markers (all listed in golden.rs ENV_DEPENDENT_LINES): S5 batch_height (1), S7 later-submission lines (9: later_submissions count, 3 event/outcome pairs, failed_commands, resigned), S12 adversary clock readings (4). Re-blessed S7 and S12 goldens. Lesson: a measured_time can share a token with an event time in process but not over compose; clock readings from another process belong in env_dependent.

### P1-16 — dca9524

scripts/mutants.sh with --list, --check, full run; pinned cargo-mutants 27.1.0 (installed locally). Options used: -f globs, --test-package x4, --timeout, --jobs, -o out/mutants, -F regex, --list --line-col false. Output lands in <outdir>/mutants.out/{caught,missed,timeout,unviable}.txt. --list counts: hw-types 294, hw-ledger 233, hw-contracts 152, hw-crypto 3 (lane_key.rs). A single-mutant --check run takes ~2 min (build + the four packages' tests). Rows in docs/testing/mutants.md: `| file | mutation text | test |` under `## Killed by new tests`; mutation text may contain `|`. fake-cargo.sh extended (FAKE_MUTANTS_* env). Not a preflight step yet.

### P1-17 — 36216a8

docs/testing/mutants.md committed. Restricted scope (full = 682 mutants, projected ~4.2 h from the first 48): hw-ledger + hw-types canon.rs = 328 mutants in 2h13m (3 jobs, 120 s timeout, cargo-mutants 27.1.0): 271 caught, 21 missed, 4 timeout, 32 unviable. 25 open survivors: hw-ledger hashes.rs (revocation_hash, command_hash, quantum_day_hash, batch_hash replaced by [0;32]/[1;32]), merkle.rs (^ -> | in root_from_path; 4 timeouts on > mutants in merkle_root/merkle_path/root_from_path), submission.rs:39 (> -> >= in structural_checks); hw-types canon.rs (Display for CanonError, Writer::raw/is_empty/as_slice, Reader::max_len, Reader::count > -> >=, Encode for str). Killed table: 4 R1-02 mutants (> == / < in Reader::count and decode_items), verified caught by their two tests alone; --check exits 0 (~8 min). The R1-02 saturating_mul mutant is not one cargo-mutants generates. P1-18/P1-19 take the survivors. Lesson: pkill -f matches the shell's own command line - kill by pid.

### P1-18 — 42a2465

7 new tests in hw-types/tests/canon.rs kill all 11 canon.rs survivors (Display, Writer::raw/is_empty/as_slice, Reader::max_len, Reader::count >=, Encode for str); rows moved to the Killed table (now 15 rows); hw-contracts not in the restricted pass so no rows (stated in the file; hw-contracts, rest of hw-types and lane_key.rs remain unmutated - open item for the handoff). mutants.sh --check batched into one cargo-mutants run (regex per row joined by |; rows judged against caught/missed/timeout lists; a row that generates no mutant fails): 15 rows in 8m24s, exit 0. mutants_script.rs: 10 tests; fake-cargo.sh FAKE_MUTANTS_CAUGHT_LIST / _MISSED_LIST replace FAKE_MUTANTS_MISS_RE.

### P1-19 — 9ff1a9a

hw-ledger: tests/hashes.rs (4 tests, hash == h(tag, preimage) and distinct inputs differ) kills 8 hashes.rs mutants; submission_link.rs boundary test kills structural_checks >=. Equivalent (5): root_from_path ^ -> | (sib only compared with n; idx < n invariant) and 4 merkle loops that cannot end (timeouts). Survivors table empty; Totals gained the final classification line; Killed table has 24 rows. mutants.sh --check on all 24: caught, 11m53s. preflight.sh: step `mutants` (flags late full) -> `SKIPPED (no --full)`; precedence --quick, --no-docker, no --bench, no --full, after failure. preflight_script.rs now 10 steps / 14 tests. Open item for handoff: hw-contracts, rest of hw-types and lane_key.rs were not mutated (restricted scope).

### P1-20 — a89cf88

Phase 1 end. CHANGELOG 0.2.0 extended with four bullets (vector provenance, transcripts and goldens, assertion ids and negative controls, mutation pass). kukulu_verify (no files) green; ./scripts/preflight.sh --bench: demo 145s, bench 78s, mutants SKIPPED (no --full), preflight: PASS. docs/testing/mutants.md exists with an empty Survivors table. Push: pushed to origin.
Manual check: none; covered by ./scripts/preflight.sh
Manual check: NOT VERIFIED (human)

### P2-01 — 0cd6e1b

Config gained section `sim` (steps 2000, parties 4, fault_rate_ppm 20000 [ASSUMPTION, tuned P2-14], soak_seeds 200 [ASSUMPTION, tuned P2-14]) and bench.floor_ratio_ppm 500000 [ASSUMPTION, tuned P3-08]; KEYS now 30, wired through get/set/TOML/env (HW_SIM_*, HW_BENCH_FLOOR_RATIO_PPM); forwarded in compose.yaml and compose.bench.yaml. Tests: 4 in config_defaults.rs. SPEC table unchanged (no default changed).

### P2-02 — 85f6580

hw_ledger::{Applier (apply, state_digest), Canonical, build_batch_with, verify_and_replay_with} exported from lib.rs; build_batch/verify_and_replay delegate with &Canonical (same bytes: tested). Sequencer::{with_applier, restore_with_applier}, Participant::with_applier (replay of batches.log uses it; health digest too). 7 tests across the three crates. Constraint applier-hook-only-in-sim passes: no binary names the *_with forms. hw-sim (P2-03+) should construct sabotaged ledgers through these.

### P2-03 — 0fdb74a

Defect (restart): Participant::new left lane_book empty. Added Keystore::lanes() and Participant::restore_lane_book() (called at the end of construction): rebuilds LaneLocal per keystore lane seed whose delegation is in the replayed state; Static+Open usable; Chain+Open stopped with first_failure = latest replayed record time (holder-rule supersession at next sync); non-open lanes stopped+reanchored; stray seeds ignored; pinned flag not recoverable (comes back unpinned). Counters/pending/resign queue start empty (documented). 6 tests in tests/restart.rs. Note: construction replays only the local batches.log; fresher batches arrive at the first sync.

### P2-04 — b201a55

hw-sim crate (lib only for now): rng.rs (SimRng: next_u64 = H("hw-sim/rng/v1", seed||stream||counter), fill, below, chance_ppm), world.rs (World::new(seed, config, parties, applier, dir): ML-DSA-65 roots, keys from stream 0, participants on streams 1+i, SimLink pass-through, sequencer log under dir/sequencer/batches.log; tick/sync/sync_all/advance_ms/node/sequencer/batches/governance/log_path/genesis). START_MICROS and NODE_STREAM_BASE are pub consts. Added hw-sim to root manifest, check-deps.sh and dep_direction.rs. Deps: clap and tempfile declared but unused yet. Fixed S10 golden churn (see commit): the golden must not embed Cargo.lock's size.

### P2-05 — 13a47b8

hw-sim/src/model.rs: Model::observe(record_time, envelope, outcome) with the PROTO effects (registration, delegation+supersession, revocation, quantum day, submission link effects by outcome code, contract table of PROTO 10, contract_id(sid, index) pub fn). Queries: is_registered/parties/lane/lanes/lanes_of/contract/contracts/ious/ious_of/treasuries/proposals/quantum_day/quantum_day_effective_at/quantum_day_pending/issued/redeemed/supply. Types exported from lib.rs (Model, ModelLane, ModelContract, IouView, LaneKind). BadSignature: Chain lane Closed, link not consumed. Multi-authorization rejection sets lane.unknown. 10 tests. The strings hw_ledger / hw_contracts::interpreter appear nowhere in model.rs (constraint).

### P2-06 — 07f2894

workload.rs: StepKind (17, is_invalid), Step (concrete args), Directory (nodes, hosts, pinned lanes, now), Generator{new(rng,config), next_step(rng,model,dir), plans_a_quantum_day, steps}; options per kind from the model, weights by named constants, migration steps after a scheduled quantum day (create Static lane then revoke Chain lanes; ready() needs a usable Static lane and no open unpinned Chain lane once a day is scheduled). oracle.rs: expect(model, step) -> Expect::{Accepted, Rejected(Reject), RefusedAtIntake} with PROTO rule comments; Execute/ScheduleQuantumDay carry issued time. 6 tests (3.5 s, ML-DSA fixture keys). P2-07 executor: SpentKey has index 1 fixed (a consumed key always exists when uses>=1); pinned lanes are created with LaneRequest not_after = now + ttl and must be recorded with Directory::mark_pinned; Execute/Approve etc name the acting member; TreasuryCreate needs one authorization per party via Participant::authorize.

### P2-07 — 0ad577f

runner.rs: Params::from_config, run(seed,&Params,&Config,applier,dir)->RunResult{seed,params,intents,batches,faults,violations}; Intent{step_no,kind,step,expect,submissions,refused_at_intake,not_submitted}; Violation{invariant,step_no,message}; FaultRecord (empty until P2-09). Valid steps via participant API (create_party, create_lanes, submit_command, authorize, revoke); SpentKey built with ChainSigner::authorize_at from the keystore seed; quantum day signed with world governance keys; each step under catch_unwind -> I8. Drain advances past submit.max_sequencing_ms with throwaway registrations. 5 tests pass (3.4 s). Lesson: `gen` is a reserved keyword in edition 2024, field named `generator`. P2-08 invariants: read RunResult.batches/intents and Model; faults hook into Runner::settle and World SimLink.

### P2-08 — 35c0b08

invariants.rs: NodeView, recompute_digest (canon + hw_crypto h, no hw_ledger), check_i1/i3/i5/i6/i6_with/i4/i7 as free functions, IndexBook for I2. Violation now {invariant, step, height, detail}; Runner stops at first violation (Fail::Violation vs Fail::Error->I8); sync Halted/Divergence -> I1. Per batch: I2, I5, I6 (entry and bit seeded from stream 1_000_003); per settle: I1, I3 on all nodes; after drain: I4 (replay via applier) and I7 (resubmitted_as chains from every node). RunResult gains genesis, config. 11 tests; 8 seeds x 250 steps fault-free hold I1-I7 with no model or ledger defect found (18 s). P2-09 faults: record FaultRecord{step_no,...} so I7 can excuse lost commands; faults on a node mean I1/I3 should only compare nodes at head (already done for I3).

### P2-09 — ebef831

faults.rs: Fault{Drop,Duplicate,HoldLate{steps},FeedDelay{batches},RestartParticipant,RestartSequencer}, FaultPlan::new(seed,rate,parties,depth).roll() (own stream per kind, base 1_000_010), LinkControl/SharedControl/FeedHold/Held. SimLink applies armed faults only while the runner's gate is open (sealed bodies hide the kind); World gains set_gate, inject, take_applied, release_due, feed_held, faults_pending. Runner: start_step rolls faults, run_step wraps execute with the gate and logs FaultRecords (drop/hold-late taint contracts and lanes). Restart faults are rolled but not executed (P2-10). Lessons: faults make participant state diverge from the model, so workload Directory taints contracts/lanes/parties after drop, hold, CommitmentMismatch or resubmission; I7 relaxed for faulted steps (any code, not accepted) and for lane-desynced multi-party commands; drain flushes the queue before the time jump (jump made fresh resubmissions E_MAX_SEQUENCING_TIME) and needs 5 quiet rounds. Participant gap noted for P2-12 docs: E_MAX_SEQUENCING_TIME and E_REVOKED rejections of a sent command are not re-signed. 130 seeds x 250 steps at 100000 ppm hold I1-I8. Tests ~66 s in parallel with the rest of hw-sim.

### P2-10 — 59ffc87

World::restart_participant(i) (same data dir, same link control and applier, entropy stream 2_000_000+n), restart_sequencer() (read_batches + Sequencer::restore_with_applier, returns lost queue length), queued(). Runner: RestartParticipant at step start (unresolved in-flight steps of that node's parties logged + tainted, pinned lanes and parties tainted), RestartSequencer pending until the queue holds only submissions, then executed before the tick with each lost command logged against its step; resub_map kept in the runner. 7 tests; 8 seeds x 250 steps at 100000 ppm with all six faults hold I1-I8, and 72 further seeds (8..80) passed in a throwaway sweep. Lesson: a participant does not re-sign lost delegations/registrations (only commands), hence the deferral rule; worth a line in simulation.md (P2-12).

### P2-11 — 39a2016

cli.rs: run_cli(args, applier, out) (config from boot::load_config) and run_cli_with(args, &Config, ...); `run --seed [--steps --parties --fault-rate-ppm]` prints "hw-sim: seed=.. steps=.. parties=.. fault_rate_ppm=.. batches=.. faults=.." then "every invariant held" or "violation: invariant=.. step=.. height=..: ..", "seed=<n>", "replay: hw-sim run --seed .."; exit 1 on violation. `soak [--seeds n] [--from n]` thread pool over available_parallelism, one line per failing seed, "soak: <n> seeds, <k> failed", exit non-zero when k>0 or n==0. main.rs calls it with Canonical. tests/common SEEDS[32] (Fibonacci) and TEST_STEPS=120: fixed_seeds.rs 47.6 s alone. docs/testing/simulation.md written (what a run does, steps, faults, invariants, limits, participant recovery limits, Defects found: none in ledger/sequencer/participant). 7 tests pass. Participant recovery limits recorded, not fixed: E_MAX_SEQUENCING_TIME / E_REVOKED rejections not re-signed; lost registration/delegation not re-sent; restart forgets in-flight and pinned flags.

### P2-12 — 583904d

tests/sabotage.rs: AcceptsSpentKey (Chain lane, index <= lane.state.uses with canonical E_COMMITMENT_MISMATCH -> Accepted), SkipsRevocation (accepted Revocation on a scratch clone reported Accepted, not applied), MisreportsDigest (one bit flipped); each installed as the shared applier of sequencer and participants. Caught on seed 1 of SEEDS: I2, I7, I1 respectively; canonical passes all 32 seeds. common/mod.rs: run_seeds(applier, stop_at_first) and first_failure. simulation.md gained ## Sabotage. 4 tests, ~49 s together. No generator or invariant change was needed.

### P2-13 — 14977f0

scripts/soak.sh (strict mode; --seeds/--from passed through, anything else exit 2; cargo run --release --locked -q -p hw-sim --bin hw-sim -- soak ...; exits with the binary's status, non-zero when the last line is not "soak: <n>=1+ seeds, <k> failed"); preflight step "soak|./scripts/soak.sh|late" after demo (11 steps; preflight_script.rs indexes shifted). 5 new tests + 1 soak_step_runs_without_docker. Finding from the first full-length soak (seed 3, 2000 steps): the 5 ms Execute deadline guard was below the batch interval; fixed in hw-sim (Directory::guard = 3 batch intervals; separate commit). IMPORTANT for P2-14: the simulation is ML-DSA bound: about 2 CPU-minutes per 2000-step seed in release (16 seeds 9 min on 8 cores; 8 seeds via soak.sh 4m06). At the default 200 seeds the extra verify ./scripts/soak.sh (30 min limit) cannot finish, so it was NOT run through kukulu_verify (files verified excluded crates/hw-sim); sim.soak_seeds must come down in P2-14 (decision rule gives the minimum, 10).

### P2-14 — d4d72ca

Measurement (hw-sim soak --seeds 32, release, 2000 steps, 4 parties): fault rate 5000 ppm: 0 failing, all six kinds 32/32 seeds, 42480 commands expected, 1583 hit, 1531 recovered, 52 lost, 928 s. 20000 (before): 0 failing, all kinds 32/32, 43769 / 6448 / 5638 / 810, 1137 s. 80000: 0 failing, all kinds 32/32, 43157 / 22150 / 15377 / 6773, 2753 s. Rule keeps 20000. Soak size: 200 seeds estimated at about 7100 s (35.5 s/seed; not timed three times, infeasible), rule gives 3.4 -> floor 10; default changed 200 -> 10 in config.rs and config_defaults.rs; ./scripts/soak.sh at 10 seeds: 446 s, 440 s, 449 s (median 446 s, still above SPEC's two minutes). SPEC 5's table now disagrees (sim.soak_seeds 200). Also in this task: soak summary prints per-kind seed counts and recovered/lost commands (cli.rs, RunResult.resubmitted); DEFECT in hw-participant found by heavy faults and fixed: lanes whose delegation was accepted after a restart's log replay were never adopted (process_outcomes now calls restore_lane_book; test a_lane_accepted_after_the_restart_replay_is_adopted_at_the_next_sync). Tables in docs/tuning/simulation.md. kukulu_verify green incl. demo.sh all and soak.sh.

### P2-15 — a4b7ad5

hw contracts --participant [--template] [--party] ("id=<hex> template=<name> args=<hex>", nothing when empty); hw batches --sequencer [--from] ("height= count= first_time= last_time= state_digest=", GET /v1/batches?from=, decode_batches, http_timeout); hw submission --participant <id> ("pending" or "<outcome> record_time= height= submission=" plus " resubmitted_as=<id>"); --no-wait on iou issue/transfer/redeem (Target.no_wait; submit_no_wait prints submission=<id>, no polling, Busy is an error). New pub fns: contracts_list, batches_print/fetch_batches/batches_list, submission_show, submit_no_wait, issue_request/transfer_request/redeem_request. client.rs unchanged. 6 new tests in tests/cli.rs (a fake ParticipantApi for resubmitted_as, an axum stand-in for /v1/batches). Transport errors exit non-zero with empty stdout (tested through the binary). kukulu_verify green incl. demo.sh all.

### P2-16 — a76d4a8

scripts/smoke.sh: project "<demo base>-smoke", image tag shared with demo.sh, empty host ports, `docker compose port` for the published ports, HW_BIN or cargo-built hw; flow: party A/B/C, lanes for A and B, `iou issue --no-wait` retried until a lane is open, `hw submission` polled to Accepted, `hw contracts` to find the Iou at B, `iou transfer --no-wait` to C, poll until all three participants equal the sequencer height, assert three equal non-empty state digests and C's Iou listed; exit trap runs `down -v` after capturing the status; waits bounded by SMOKE_POLLS/SMOKE_PAUSE. fixtures/fake-hw.sh (answers from FAKE_HW_*). preflight row "smoke|./scripts/smoke.sh|late docker" after demo (12 steps; indexes shifted again). 8 smoke tests + smoke_step_is_skipped_without_docker. Real run: exit 0 in 13 s, height 12, three equal digests. kukulu_verify green incl. demo.sh all. P2-17 can reuse fake-hw.sh and the inline fake-docker pattern.

### P2-17 — a0cfb99

scripts/recovery.sh: project "<base>-recovery", ports re-read after each start; steps: (1) blocks via a/b/c waited for, (2) stop participant-b, blocks via a and c, start it, sample hw status on b until it equals the sequencer height, block via b, (3) --no-wait blocks via a and c then stop/start the sequencer, (4) every step-3 command resolves (Accepted, or resubmitted_as followed, with a nudge command every few polls so record time moves). Checks: three equal heights/digests, hw batches heights 1..n without gap/repeat and strictly increasing last_time, every b sample equals the header digest at its height, every previously accepted submission still Accepted at the same height, active Iou count == commands sent. Batch interval exported as 1000 ms (RECOVERY_BATCH_INTERVAL_MS) so commands are queued at the stop. preflight row "recovery" after smoke (13 steps). 12 recovery tests + recovery_step_follows_smoke_...; fake-hw.sh extended. Three real runs: 41 s, 40 s, 40 s, all exit 0, height 23, 25 commands (24 + 1 nudge: queue loss met and recovered by the holder rule), 25 Ious. No service defect found by these runs. kukulu_verify green incl. demo.sh all.

### P2-18 — eaefef7

Phase 2 end. kukulu_verify (no files) green. ./scripts/preflight.sh --bench: preflight: PASS in 1083 s; typecheck/fmt/clippy/headers/deps PASS, test 347 s, vectors 3 s, demo 167 s, smoke 12 s, recovery 40 s, soak 435 s, bench 77 s all PASS, mutants SKIPPED (no --full). docs/testing/simulation.md updated (Tuned values, Defects found: two participant defects with regression tests, none in ledger/sequencer; Sabotage; participant recovery limits); CHANGELOG 0.2.0 extended (hw-sim, soak, restart recovery, smoke, recovery, hw subcommands, five config keys). Push: done (origin build/2026-11-27-2). Manual check: none; covered by ./scripts/preflight.sh. Carry-forward for HANDOFF: SPEC 5 disagrees on sim.soak_seeds (10, not 200); the soak is 7.5 min not 2; participant recovery limits (E_MAX_SEQUENCING_TIME / E_REVOKED rejections and lost registrations or delegations are not re-sent) are documented, not fixed; hw-contracts, rest of hw-types and lane_key.rs unmutated.

### P3-01 — 960d43b

hw-cli benchkeys.rs: lookup(results, key) and numeric_keys(results), table-driven grammar (documented in the module comment): machine.<field>, sizes/schemes/primitives/inprocess/e2e/lane_sweep/derivation/delegations/storage/merkle per the task. hw-bench: Results.schemes (SchemeRow pk_bytes/sig_bytes measured from real keys and signatures for the five PROTO 3 schemes with sizes plus falcon-512), Machine.docker_server_version (serde default unknown; HW_DOCKER_VERSION), report shows both (scheme table under measurement 1; Docker row in the machine table). bench.sh exports HW_DOCKER_VERSION from `docker version --format {{.Server.Version}}`, compose.bench.yaml forwards it. Fixture results.json updated. Quick run produced out/bench/quick/results.json with schemes (6 rows) and docker_server_version 29.10.1. 8 new tests. kukulu_verify green incl. demo.sh all, smoke.sh, recovery.sh, bench.sh --quick.

### P3-02 — 7cb8d90

hw-bench median --runs <file>... -o <median.json>: median.rs (Median{runs,quick,commit,machine,values{key->Stat{median,min,max,spread_flag}}}, reduce(&[Results]), spread_flag(min,max)); SPREAD_PERCENT=10 in sweeps.rs; keys from hw_cli::benchkeys::numeric_keys of the first run; refuses no run, quick/full mix, different commits, a key missing/non-numeric in another run. hw-bench report --median <median.json> --runs <files> --out <md>: render_side_by_side (nine sections, one column per run, median/lowest/highest, "runs disagree" = yes), closing statement kept; `report --in` unchanged. 11 new tests. kukulu_verify green incl. bench.sh --quick.

### P3-03 — bc660aa

hw-bench check --results --thresholds (check.rs: Class{Sizes,Throughput}, Comparison, Outcome with render/verdict; PPM floor from Config via HW_BENCH_FLOOR_RATIO_PPM) and hw-bench thresholds --median --out (thresholds.rs: tables sizes/full/quick/timings/machine, is_size_key/is_throughput_key/is_timing_key, from_median keeps the other tables). toml 0.8 added to hw-bench (Cargo.lock). docs/bench/thresholds.toml created from the median of three quick runs: [sizes] 28 keys, [quick] 12 keys; [full]/[timings]/[machine] arrive in P3-07. Measurement: e2e.headwater-p256.tps quick runs 431.33, 441.0, 395.67 -> median 431.33 (spread flagged; quick runs are short); inprocess.headwater-p256.apply_per_second 2203.22, derivation.p256 10847.98. preflight row bench-check after bench (flags late docker bench; 14 steps); 11 check tests + bench_check_follows_bench_and_shares_its_skips. kukulu_verify green incl. bench.sh --quick and the check (PASS).

### P3-04 — df81b30

Measurement: hw-bench digest-sweep (release): state_digest median before -> after (stored encodings): 100 contracts 57061 -> 56261 ns; 1000: 619957 -> 707889; 10000: 8795519 -> 7152642; 50000: 44605650 -> 35681598; apply calls/s ~2700 throughout. Full bench e2e.headwater-p256.tps before 303.07, after 304.67 (+0.5 percent < 20 percent rule): change NOT kept, digest.rs/state.rs/interpret.rs of hw-ledger restored exactly (verified with git). Kept: hw-bench digest-sweep (digest_sweep.rs, sweeps.rs counts), property test state_digest_equals_a_naive_recomputation (24 cases of create/transfer/redeem sequences through apply vs a PROTO 10 recomputation), docs/tuning/state-digest.md. Full benchmark takes ~11-12 min each; also: bench.sh full run touches docs/bench/RESULTS.md (restored with git checkout). kukulu_verify green incl. bench quick and check.

### P3-05 — dfddc40

hw-cli demo/blocks.rs: block_lines(json, assertion), block_range, assertion_held. hw-bench slots.rs (20 slots in SPEC order: machine, m1..m9, s5, s6, s7, s8-sequence, s8-digests, s8-authorization, s10-before, s10-after, s11, s12; Source::{Machine, Measurement{select prefix/suffix, arithmetic}, Transcript}; unit_of) and evidence.rs (build -> Evidence{machine, slots}; render_markdown from the two JSON values; write machine.json, slots.json, EVIDENCE.md); `hw-bench evidence --transcripts --median --commit --uname --docker-version -o` exits non-zero naming every empty/failed slot and writes nothing. 8 new tests; in-process full scenario run ~17 s inside slots.rs (shared via OnceLock). kukulu_verify green incl. demo.sh all, bench quick and check.

### P3-06 — 078be58

scripts/evidence.sh [--runs n] [--write-baselines]: empties out/evidence; demo.sh all (stop on failure); copies non-.norm transcripts; bench.sh (full) n times (default 3) copying results.json to out/evidence/bench/run-<i>.json; hw-bench median -> bench/median.json; hw-bench report --median --runs -> docs/bench/RESULTS.md; hw-bench evidence (commit from HW_GIT_COMMIT or short hash, uname -srm, docker server version) -> machine.json/slots.json/EVIDENCE.md; with --write-baselines also hw-bench thresholds --median --out docs/bench/thresholds.toml (never touched otherwise). Invalid --runs / unknown flag exit 2. 7 tests with stub demo.sh/bench.sh, fake cargo (fixtures/fake-cargo.sh now plays hw-bench) and fake docker. kukulu_verify green incl. demo.sh all. P3-07 runs it (about 40 minutes: 3 full benches at ~11-12 min plus demo and build).

### P3-07 — bc1f96c

evidence.sh --write-baselines ran once on 38125f9: exit 0, 2170 s, out/evidence/slots.json has 20 non-empty slots, machine.json (AMD Ryzen 5 3400G, 8 cores, Docker 29.10.1, kernel 7.2.15). thresholds.toml now has all five tables ([full] 15 keys, [quick] 12, [sizes] 28, [timings], [machine]); [quick] from three bench.sh --quick runs. RESULTS.md regenerated side by side (3 runs). check passes on run-1.json (full) and on the quick result. Measurement (full runs: run1, run2, run3 -> median, spread): e2e.headwater-p256.tps 293.03/294.3/289.23 -> 293.03 false; ed25519 180.07/158.0/174.8 -> 174.8 true; direct-ecdsa 61.73/81.47/69.73 -> 69.73 true; direct-mldsa44 47.83/62.73/61.53 -> 61.53 true; inprocess.headwater-p256.apply_per_second 2695.96/2635.24/2745.55 -> 2695.96 false; 26 keys flagged (listed in the commit). First kukulu_verify failed the quick check on a busy host (p256 71.3 tps vs floor 216.3); re-verified green with 424.3; the quick gate is host-load sensitive (P3-08 tunes the floor). HANDOFF: a stray container hwdbg-adversary-1 from an earlier session was left running on the host (not ours to stop here).

### P3-08 — c341320

Measurement: lowest/median per gated key, full (three full runs of RESULTS.md) smallest 0.7774 e2e.direct-mldsa44.tps (47.83/62.73/61.53); quick (three fresh bench.sh --quick) smallest 0.516 e2e.headwater-p256.tps (215.0/423.67/416.67; a cold first run). Rule -> r 0.516 -> (0.516-0.25)x1e6 = 266000 -> default 500000 -> 250000 (config.rs, config_defaults.rs; the new-keys override test now uses 375000). SPEC 5's table now disagrees (says 500000). After: check at 250000 PASSES a normal quick run and the 215.0 outlier (which fails at 500000); a quick run with HW_BATCH_INTERVAL_MS=10 (headwater-p256 186.0 vs baseline 432.67, 43 percent; ed25519 206.67 vs 658.33) PASSES at 250000, i.e. NOT caught, and FAILS at 500000. Recorded in docs/tuning/bench-floor.md. hw-bench tests/check.rs now takes the default floor from Config (the binary under test uses it). kukulu_verify green incl. quick bench + check. Carry-forward for HANDOFF: the quick e2e gate is host-load sensitive; at 250000 a halving of throughput is not caught.

### P3-09 — 522077f

docs/api.md: one ## per service (sequencer, participant, adversary control API, adversary forwarding tap), one ### METHOD path per route as declared; fields read from the handlers (lanes: kind,count,scope,alg,not_before,not_after,supersedes; commands: command_hex,co_authorizations,lane,submission_id,max_sequencing_time; resubmitted_as on submissions). Debug routes name HW_DEBUG_QUEUE / HW_DEBUG_DROP and the 404 without. Test parses .route() lines of the three router files (a two-method route counts twice), both ways. Interpretation: tap has no .route() (fallback proxy), documented as GET/POST /{path}, checked by test. verify green.

### P3-10 — e79ecbe

docs/CLAIMS.md: 38 claims (11 properties, 8 sizes incl. p256 129/209/351 and baseline envelopes, ratios, e2e 293 tps with CPU model and 'not a production number', 12 sign/verify claims with 'once per ...', 5 PROTO s13 limitations + S12 gap via S12-E1). Values come from docs/bench/thresholds.toml only. claims.rs (13 tests) + readme.rs (2 new). README: S1 line cites C-03,C-05 (129 B key material in a 351 B envelope); S7 dropped its '400' (scenario value, not measured); new 'What is claimed' section links the ledger. Interpretation: limitations 1-5 cite the README limitation test as evidence (no behavioural test for an absence). verify green.

### P3-11 — b65b5ab

docs/video/storyboard.toml: 9 scenes in SPEC order, 581 words, 8 placeholders (6 claim, 2 S8 measured), no digit. hw tour check [--storyboard --claims --root] via commands::tour_check; tour/{mod,storyboard,check}.rs; toml 0.8 added to hw-cli. Check covers scene list, digit/qubit, undeclared placeholder, unknown claim, unregistered assertion, bench key grammar, protocol section, word range. tour_check.rs 15 tests + claims.rs claim_ids_used_in_the_storyboard_exist. Interpretations: scene 1 compares baselines to the p256 envelope (claims C-16..C-18 exist, ECDSA-denominated ratios do not and CLAIMS.md is outside this task); machine shown via shows bench machine.cpu_model; grammar mirrored in check.rs (benchkeys.rs out of scope) with a consistency test. verify green.

### P3-12 — 565008c

hw tour build [--storyboard --transcripts --bench --claims --root -o] via commands::tour_build and tour/build.rs: runs every tour check rule, resolves claim placeholders from results keys (sizes exact, else 3 sig figs), measured placeholders from S<n>.json, transcript shows via demo::blocks (fails if an assertion did not hold), bench shows with unit, file shows with the protocol section text; writes nothing on failure. docs/video/README.md documents every tour.json key (tested). tour_build.rs 11 tests (in-process full run once, ~18 s). Interpretation: tour title constant; unit_of mirrored (hw-bench not importable). verify green.

### P3-13 — 6205bde

scripts/tour.sh: demo.sh S1 S2 S5 S6 S10 S8 S11 S12; reuses out/bench/results.json only if it holds "quick": false and the current short commit, else bench.sh --quick and out/bench/quick/results.json; removes a stale tour.json, runs hw tour build, fails if the file is missing or empty. preflight.sh: 15th step `tour` after bench-check (flags late docker bench tour), skipped with a reason when bench is skipped or --scenarios lacks a tour scenario ("--scenarios lacks S12"). tour_script.rs 7 tests, preflight_script.rs +2 (existing indexes moved to 15 steps; fake cargo wrapper keeps the shared fixture untouched). Ran ./scripts/tour.sh for real (exit 0): out/tour/tour.json has 9 scenes, commit 6205bde, 129/351/209/2532 resolved from the run and the quick results. verify green.

### P3-14 — 0a93ca7

Phase 3 end. kukulu_verify (no files) green. ./scripts/preflight.sh --bench ended preflight: PASS: typecheck, fmt, clippy, headers, deps PASS; test 388s; vectors 3s; demo 145s; smoke 12s; recovery 33s; soak 451s; bench 79s; bench-check 7s; tour 0s; mutants SKIPPED (no --full). CHANGELOG 0.2.0 extended (hw-bench median/check/evidence, thresholds.toml, floor_ratio_ppm 250000 with SPEC 5 disagreement, digest cache not kept, evidence.sh, api.md, CLAIMS.md and README claim ids, storyboard/hw tour/tour.sh). Push: pushed build/2026-11-27-2 to origin (eaefef7..0a93ca7). Manual check: none; covered by ./scripts/preflight.sh

### P4-01 — b761f23

docs/guide/02-actors.md (actors, 8-row holds/signs/sees/trusted table, 7-row trust table naming scenarios, one flowchart, '## Names used in diagrams' with the 13 names), docs/guide/glossary.md (66 terms), crates/hw-cli/tests/guide.rs (10 tests; each check is a text function also run on a failing fixture). Alias-form lifelines are checked by alias; message ends must be declared ids. verify green.

### P4-02 — b31c891

scripts/check-docs.sh [--runner container|npx] [files]: extracts each mermaid block, renders with mermaid-cli 11.4.2 via ghcr.io/mermaid-js/mermaid-cli/mermaid-cli@sha256:99c983b3ab4e14033f2880bc1b9de17e5090b4515dabd63fe9cf8c0ae6130956 (fallback npx at the same version, says which path ran), names file + block number of each failure, fails on no block. preflight: step `docs` after vectors (late; --no-docker uses --runner npx). check_docs_script.rs 6 tests, preflight_script.rs +2 (existing indexes moved to 16 steps). Real run: passes on docs/guide/02-actors.md (1 block); fails (exit 1, 'scratch.md block 1 does not render', block 2 ok) on a scratch file with a broken sequence diagram; fails on a file with no block. The npx path was not run for real (it downloads a browser); only its command line is tested with a fake npx. verify green.

### P4-13 — c9f21a6

docs/guide/01-problem.md written; verify green (guide.rs passes). Interpretation: scheme sig/pk sizes have no claim id, so they cite thresholds.toml keys; ratios (10.4, 37.8, 51.7, 123, ~4.5, ~0.54, ~840, ~7) computed from those and C-21..C-30. States honestly that ML-DSA-44 verify is faster than P-256 here (C-26 vs C-30); only bytes are claimed as saved.

### P4-08 — 522f698

docs/guide/08-quantum-day.md written: governance, record, three rules with rule_9_ tests, moving date, rule 11 / 4.2 effects, state digest S8-E4, Static switch cost (C-04, C-05, C-13, C-16, ml-dsa-44 sizes from thresholds), no grace. Flows moving-the-date and quantum-day-cutover. verify green; check-docs.sh ok (2 blocks).
Manual check: none; covered by ./scripts/preflight.sh

### P4-03 — 4137be8

docs/guide/03-cryptography.md written: primitives table (ids 0-8), sizes table (7 rows from hw-crypto sizes/falcon tests), 16 tags, canon rules, worked examples, key-chain flow, Sealed layout. Tests: guide.rs 10 pass; check-docs ok (1 block); verify green.
Interpretation: example blocks are `key = value` lines; `example canon` has templates (comma list), max_amount, and a `canonical` hex line; `example key-chain` has alg=p256, seed=00..1f, pk_1..c_3. Hex from an uncommitted scratch test (Scope{Iou,Treasury;1000}).
Later guide test must parse: 'example canon' keys templates/max_amount/canonical; 'example key-chain' keys alg/seed/pk_i/c_i. Sizes table has a 'x25519+ml-kem-768' row giving ML-KEM pk 1184 and ct 1088, and fn-dsa-512 897/666.
Defect/disagreement PROTO vs code: none found.

### P4-14 — 9611ea5

docs/guide/10-limitations.md written, 8 ranked items plus 5 non-goals, each with claim id (C-33..C-38) and production need; verify green. Interpretation: omitted PROTO §13's white-paper sentence (only the paper map may mention it); seal bill uses MLKEM_CT_LEN 1088 from hw_types; items 6-8 have no claim row, stated as such.

### P4-04 — b38633b

docs/guide/04-identity-and-lanes.md: registration, delegation fields, Chain/Static, window/scope, lane state with stateDiagram-v2, revocation/supersession, 3 flows (party-registration, chain-delegation, revocation-supersession), rule tables naming rule_4_1/4_2/4_3 tests from source. guide.rs 10 pass, check-docs 4 blocks ok, verify green.
Interpretation: PROTO 4.2 gives no code for shape failures; the page states the code's E_MALFORMED (window order, max_uses, disallowed lane algorithm). Config key for static algorithm deliberately not named (avoids unlisted-key check).

### P4-09 — 11d2cb0

docs/guide/09-adversary.md written: model, escrow, S11 attack table with assertion ids S11-E1..E6, sealed submissions on/off, S12 gap stated plainly, why not closed and what would. Flows adversary-attacks, ordering-race-forgery-first, ordering-race-honest-first. verify green; check-docs.sh ok (3 blocks).
Manual check: none; covered by ./scripts/preflight.sh

### P4-15 — 6d94e0a

docs/guide/14-white-paper-map.md written: five-sentence design, six part sections with guide pages/PROTO/scenarios/claims, open items. Pages not yet written are named in backticks, not linked. verify green.

### P4-05 — 2e3dd4a

docs/guide/05-submissions.md: commands/authorizations/submissions, three stages, flowchart of rules, '### Rule 1'..'### Rule 12' each with a 'Test: `name`' line (names from crates/hw-ledger/tests), pipelining + holder rule, flow pipelining-drop-reanchor (uses `P-x S` dropped arrow), 25-code table. guide.rs 10 pass, check-docs 2 blocks ok, verify green.
Interpretation: code checks authorization count (E_MALFORMED) before rule 1; documented as pre-rule check. PROTO gives no code for it. Rule 7 has no rejection ('none').

### P4-10 — bffa865

docs/guide/11-running-and-operating.md written: compose flowchart + service table, 30-row config table (defaults from code: min_notice 1000, soak_seeds 10, floor_ratio_ppm 250000; SPEC table is stale on these), HW_ naming rule, all 24 routes linked to api.md anchors (GitHub slugs, repeated GET /v1/health as -1/-2), all hw/hw-bench/hw-sim commands, files on disk, 14 scripts. verify green; check-docs ok.
Interpretation: code defaults over SPEC where they differ.
Manual check: none; covered by ./scripts/preflight.sh

### P4-16 — 9227f64

docs/guide/15-prior-art.md written: 6-row table plus combination paragraph; verify green. Only the detection-triggered algorithm switch row lacks a certain citation and says "citation needed (owner)"; the other five use the citations the task gave verbatim.

### P4-11 — 80ef1f4

docs/guide/12-code-map.md written: ten-crate table, dependency flowchart from Cargo.toml, PROTO section to file/function table (rows for 1..13 incl. 4.1-4.5, 6.1-6.3; every fn checked to exist; section 13 names readme.rs test). verify green; check-docs ok.
Manual check: none; covered by ./scripts/preflight.sh

### P4-06 — c7c3192

docs/guide/06-ordering-and-evidence.md: record time, ordering service role, header table, Merkle, attestation, 8 divergences, evidence bundle and its 4 errors, genesis/domain, restart (sequencer files, participant lane restore), flows submission-end-to-end (3 participants), evidence-offline, participant-restart-catch-up. guide.rs 10 pass, check-docs 3 blocks ok, verify green.
Interpretation: names Divergence/EvidenceError variants as the code has them (backticked); restart section follows open_or_init and restore_lane_book.

### P4-12 — 72a7a3f

docs/guide/13-verification.md written: layers flowchart, rule/property/vector/scenario/sim/mutation/compose/bench/claims/guide sections, preflight step table with flags, 11-row manual-check replacement table, what is not verified. Names scripts/fresh-clone.sh, which P4-21 adds later (a later guide test that checks paths passes once it exists). verify green; check-docs ok.
Manual check: none; covered by ./scripts/preflight.sh

### P4-17 — 71066aa

docs/guide/16-design-rationale.md written, 10 decisions, every named test grepped to exist. Interpretation: "contracts never contain a key/hash/delegation id" is not a PROTO rule, so the page labels it a design decision followed by built-in templates and cites digest tests; Merkle bytes (320/512/640) labelled arithmetic from RESULTS Measurement 9; the "why" text for SLH-DSA default and no-grace is the design's reasoning, marked as such. verify green.

### P4-07 — c498605

docs/guide/07-contracts.md: templates, interpreter rules and codes, atomicity, state digest, Iou/Treasury/Proposal table and choices, k-of-n without threshold signature, flows multi-party-authorize (Operator + POST /v1/authorize) and treasury-propose-approve-execute. guide.rs 10 pass, check-docs 2 blocks ok, verify green.
Interpretation: 'no key/key hash/delegation id in contracts' stated as a property of built-in template arguments (PROTO has no such rule); 16-design-rationale should cite it the same way.

### P4-18 — 51d5ea3

docs/guide/README.md (reading order, one-page design, where-things-live map), root README link in first screen, glossary completed (ECDSA, Ed25519, ML-DSA, SLH-DSA added; max_sequencing_time spelled as in code). guide.rs 15 pass, readme.rs 8 pass, check-docs ok (21 blocks), full verify green except fmt/clippy nits fixed afterwards (rechecked).
Interpretation: bold run-in labels ending in '.' are not terms; plural bold matches singular entry; un-bolded 'effective' and 'effective at t' in 08-quantum-day.md; index link label 'Paper map' avoids the words white paper outside page 14.

### P4-19 — 8d6c592

Five coverage tests added to guide.rs, all green on the existing pages (no page edits). Route reader shared via crates/hw-cli/tests/routes_reader/mod.rs (api_doc.rs now imports it). Config table checked against Config::KEYS order and Config::get defaults; hw spans resolved by walking Cli::command() with clap.
Interpretation: a backticked `hw ...` span counts every prefix path it resolves; an unknown word under a group command fails, words after a leaf are arguments. Spec issues: none. verify green incl. demo all.

### P4-20 — 4bef95e

Seven content checks added to guide.rs (27 tests pass), no page edits needed. Sizes compared with registry pk_len/sig_len, Falcon512 and a real seal; canon and key-chain examples reproduced via hw_types::canon::Writer, derive_lane_key and hw_ledger::build::commitment_at; rules 1-12 Test lines matched to fn names under hw-ledger/tests; code map rows checked for file and fn.
Interpretation: diagram kinds checked per page. Codebase note: the no-unsafe constraint matches the word in string literals, so test helpers must not list it as a keyword. Full verify was green except that constraint; fixed and fmt/clippy/guide tests re-run (demo not re-run after the one-word edit).

### P4-21 — 060a76b

scripts/fresh-clone.sh and 6 tests in fresh_clone_script.rs (stub preflight in a throwaway git repo). Clone is --no-hardlinks --no-checkout then checkout of the exact HEAD (fetch by hash fallback); warns on a dirty tree; passes args; prints last preflight line; exit trap removes the dir; exits 1 if the clone has no scripts/preflight.sh. verify green incl. demo all.
Interpretation: compose project naming is left to preflight/demo.sh (derived from checkout path).

### P4-22 — 649c297

Full verify green. fresh-clone.sh --bench at e519f3e: 1525 s wall, last line "preflight: PASS". Branch pushed. Dispatch 1 (run 46162011974) failed in soak: No space left on device on the runner; fixed with a "Free disk space" step in preflight.yml (repo_docs workflow tests still pass). Dispatch 2 https://github.com/ericmann/headwater/actions/runs/46164363973 conclusion: success. CHANGELOG 0.2.0 has the Phase 4 lines. Push: done.
Manual check: NOT VERIFIED (human); none required, covered by ./scripts/preflight.sh. Owner still to cut the video from out/tour/tour.json.

### R1-01 — 7cad348

check_i7 now collects multi_party submission ids (distinct auth parties > 1) and the desynced excuse requires one of the intent's sequenced ids in that set. Tests added: two i7_* tests. Verify green incl. soak. kukulu_mutate not available to me; mutation check not run.

### R1-02 — 7644560

Added regressions.rs seed_1_steps_60_parties_3_... (seed 1, 60 steps, 3 parties, 200000 ppm); docs updated. Mutant (restore_lane_book line deleted) checked in a throwaway git worktree outside the repo since kukulu_mutate is not available to me: test fails (killed); worktree removed. Verify green.

### R1-03 — ae937ca

Added three check_fails_on_* tests in tour_check.rs. The three named mutants were applied in a throwaway worktree (kukulu_mutate unavailable to me); each made exactly one check_fails_on test fail (killed). Verify green incl. demo.sh all.
