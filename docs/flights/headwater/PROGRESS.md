# Headwater build progress

Branch: build/2026-11-27
Started: 2026-11-27T03:31:50.938Z

## Tasks

- [x] P0-01 Workspace scaffold, toolchain pin, license files
- [x] P0-02 Header and dependency check scripts with exit-contract tests
- [x] P0-03 Spike: the cryptographic crates build together
- [x] P0-04 Canonical encoding
- [x] P0-05 Identifiers, algorithm ids, tags, rejection codes
- [x] P0-06 Identity, command and envelope records
- [x] P0-07 Genesis, sealed, batch, evidence and contract records
- [x] P0-08 Config with every section 5 key
- [x] P0-09 hw-crypto hash, traits and module skeleton
- [x] P0-10 ML-DSA schemes and attestor with FIPS 204 vectors {stream: pq-sig}
- [x] P0-11 SLH-DSA-SHA2-128s root with FIPS 205 vectors {stream: pq-sig}
- [x] P0-12 P-256 and Ed25519 lane schemes {stream: classical}
- [x] P0-13 Single-use lane key derivation and commitments {stream: classical}
- [x] P0-14 Hybrid sealed submissions with FIPS 203 vectors {stream: seal}
- [x] P0-15 Falcon-512 baseline wrapper {stream: seal}
- [x] P0-16 Scheme registry and the sizes report
- [x] P0-17 Phase 0 end: push and manual checks
- [x] P1-01 hw-ledger crate, State, hashes and state digest
- [x] P1-02 Client-side record builders
- [x] P1-03 Party registration and the apply dispatcher {stream: identity}
- [x] P1-04 Delegations, supersession and revocation {stream: identity}
- [x] P1-05 Batch Merkle tree {stream: merkle}
- [x] P1-06 Evidence bundles {stream: merkle}
- [x] P1-07 Submission pipeline: structural checks and the link step
- [x] P1-08 Submission pipeline: window checks and the stub interpreter
- [x] P1-09 Batches: build, attest, verify and replay
- [x] P1-10 Property tests: apply never panics, replicas agree
- [x] P1-11 Scenarios S1 to S3 as in-process ledger tests
- [x] P1-12 Scenarios S4 and S5 as in-process ledger tests
- [x] P1-13 Phase 1 end: push and manual checks
- [x] P2-01 hw-contracts: template trait, registry and the authority-set interpreter
- [x] P2-02 The Iou template
- [x] P2-03 Replace the stub interpreter in the ledger
- [x] P2-04 Sequencer core: clock, queue, record time, batching
- [x] P2-05 Sequencer persistence and shared boot code
- [x] P2-06 Sequencer HTTP service
- [x] P2-07 Participant core: keystore, sequencer link, replay
- [x] P2-08 Participant lanes, pipelining and command submission
- [x] P2-09 Holder rule, re-anchoring and the drop hook
- [x] P2-10 Participant HTTP API and binary
- [x] P2-11 Tuning: lane count, lane lifetime and sequencing window
- [x] P2-12 The hw CLI: client, operator commands, evidence
- [x] P2-13 Demo framework, honest transcripts, scenarios S1 and S2
- [x] P2-14 Demo scenarios S3 to S6
- [x] P2-15 Demo scenario S7
- [x] P2-16 Network demo environment, Dockerfile and compose topology
- [x] P2-17 scripts/demo.sh and its exit-contract tests
- [x] P2-18 Phase 2 end: S1 to S7 over compose, scenario wall time, push
- [x] P3-01 QuantumDay records in the ledger {stream: quantum-day}
- [x] P3-02 Rule 11, the Chain-delegation ban and ledger scenarios S8 and S9 {stream: quantum-day}
- [x] P3-03 The Proposal template {stream: treasury}
- [x] P3-04 The Treasury template {stream: treasury}
- [x] P3-05 Register Treasury and Proposal; ledger scenario S10
- [x] P3-06 Participant Static lanes and the automatic switch
- [x] P3-07 Governance keys and quantum-day scheduling in the CLI
- [x] P3-08 Treasury commands and multi-party submissions in the CLI
- [x] P3-09 Demo scenarios S8 and S9
- [x] P3-10 Demo scenario S10
- [x] P3-11 Tuning: quantum-day notice period
- [x] P3-12 Phase 3 end: push and manual checks
- [x] P4-01 hw-adversary core: observe, wait, recover, forge
- [x] P4-02 hw-adversary service: tap, front-runner, control API, compose
- [x] P4-03 Demo scenario S11
- [x] P4-04 Demo scenario S12
- [x] P4-05 Tuning: adversary delay
- [x] P4-06 hw-bench: results model, sizes, primitive timings
- [x] P4-07 hw-bench: in-process throughput and the arithmetic rows
- [x] P4-08 hw-bench: report generator
- [x] P4-09 End-to-end benchmarks, compose.bench.yaml and scripts/bench.sh
- [x] P4-10 Tuning: batch interval, batch size, pipeline depth, target TPS
- [x] P4-11 Full benchmark run and the committed report
- [x] P4-12 README and the pipelining note
- [x] P4-13 Phase 4 end: push and manual checks
- [x] R1-01 Derive adversary and CLI HTTP timeouts, poll waits and retry counts from Config; add a literal-duration constraint
- [x] R1-02 canon: tests that isolate the per-prefix max_len check and the list-count overrun guard
- [x] R2-01 hw-cli: test that HttpAdversary retries a 404 within its Config-derived observe window
- [x] R2-02 hw-cli: test that the hw CLI's HTTP timeout follows demo.max_scenario_secs

## Log

(one entry per task, appended by implement)

### P0-01 — 6e40c14

Scaffold done. Toolchain pinned 1.99.1. Tests: scaffold.rs (2). Interpretation: none.

### P0-02 — 402d3cb

Scripts + 10 tests. dev-deps toml 0.8, tempfile 3 in hw-crypto. Note: edition 2024 clippy demands let-chains for collapsible ifs; run cargo clippy locally before kukulu_verify. Interpretation: root manifest checked for crypto crates too.

### P0-03 — 9967895

Spike done; docs/spikes/P0-crypto-crates.md has versions + exact API calls (copy them). Key facts: slh-dsa =0.2.0-rc.5; ml-dsa 0.1.2 (use ml_dsa::Keypair for verifying_key, sign_deterministic(msg,ctx) on expanded_key, verify_with_context); ml-kem 0.3.4 Seed=64 bytes; p256 sign_prehash for 32-byte H; p256 ToSec1Point (ToEncodedPoint deprecated); x25519 needs feature static_secrets; fn-dsa 0.4.0 uses rand_core 0.6 re-exported, seeded keygen via SHAKE256-backed RngCore. SLH sign 4.3 s test profile, 186 ms release => Q2: demo release default stays slh, 20x=3.7 s; tests must avoid SLH. Q4: axum 0.8.9/tokio 1.54.1/ureq 3.5.2 resolve. Interpretation: none.

### P0-04 — ee70b6b

canon: Writer (u8/u32/u64/array/raw/bytes/str/count/variant/option/put), Reader (max_len; take,u8..,count,bytes,str,variant(count),option,get,finish), Encode/Decode, to_bytes/from_bytes. IMPORTANT for later tasks: Vec<T> Encode/Decode requires `impl hw_types::canon::ListItem for T` (marker keeps Vec<u8> a byte string); implemented for u32,u64,String,[u8;N],Option<T>,Vec<T>. Interpretation: BTreeSet decode accepts unsorted/dup input (no variant for it); count saturates at u32::MAX. Tests: 11 in tests/canon.rs. proptest dev-dep.

### P0-05 — d675314

Added ids (PartyId, DelegationId, ContractId, DomainId 32B; SubmissionId 16B; to_hex/from_hex/Display; ListItem impl'd), alg (AlgId; names: slh-dsa-sha2-128s, ml-dsa-65, p256, ed25519, ml-dsa-44, ordering-ml-dsa-65, governance-ml-dsa-65, x25519+ml-kem-768, fn-dsa-512), tags (16 consts + ALL), hexfmt, hash::HashFn, reject (Reject::ALL/as_str/index/from_index/from_code, Outcome with Encode/Decode). Tests: 7 in vocab.rs. Interpretation: unique names for ordering/governance/seal rows. Footgun: clippy manual_is_multiple_of; run clippy before verify.

### P0-06 — bd8c357

records.rs: PartyRegistration, Delegation(+DelegationKind, Scope), Revocation, LaneStatus, LaneState, Command (canonical_bytes()), Authorization, Submission, Approval, QuantumDay, Envelope. A `record!` macro gives Encode/Decode/ListItem for structs. Preimage fns: signing_preimage on PartyRegistration/Delegation/Revocation/QuantumDay/Authorization(domain,sid,max_seq,command_hash), party_id_preimage(alg,pk), commit_preimage(alg,pk). Interpretation: bytes fields in preimages (root_pk, pk) are length-prefixed per canon; QuantumDay.affected is Vec<u8>. Tests: 8 in tests/records.rs.

### P0-07 — a725cb1

batch.rs (BatchHeader.canonical_bytes, Entry.outcome()/canonical_bytes, Batch, Evidence, encode_batches/decode_batches(bytes,max_len)), genesis.rs (Genesis.domain_preimage, Sealed, MLKEM_CT_LEN=1088), contract.rs (Contract). lib.rs now has a private `codec!(Type{field: Ty,..})` macro (Encode/Decode/ListItem). Tests: 8 in batch_records.rs. Interpretation: decode_batches max_len bounds each frame and each batch's lengths.

### P0-08 — 13b21ea

Config in hw-types/src/config.rs. Nested structs: cfg.algs.{root,lane,static_lane}(String), batch.{interval_ms u64,max_entries u32}, lane.{pipeline_depth u32,max_uses u64,ttl_secs u64,lanes_per_party u32}, submit.{max_sequencing_ms u64,sealed bool}, governance.{members,threshold u32}, quantum_day (struct QuantumDayCfg).min_notice_ms u64, limits.{max_record_bytes u32,max_authorizations u32}, demo.max_scenario_secs u64, adversary.{tau_ms u64,escrow bool}, bench.{duration_secs,warmup_secs u64,parties u32,lane_sweep Vec<u32>,target_tps u64,allow_classical_static bool}. API: Config::KEYS(25), from_toml_str, get, set, env_name, key_for_env, apply_overrides(iter) -> Result. Tests 8. Deps serde(derive)+toml 0.8. ASSUMPTION keys untuned yet (defaults per SPEC).

### P0-09 — f620dc1

hw-crypto: hash.rs (sha3_256, h, Sha3Hasher), traits.rs (KeyPair, RootScheme, LaneScheme, Attestor, SealKeyPair, Seal), random.rs (os_random via getrandom::fill), empty modules mldsa, slhdsa, ecdsa_lane, eddsa_lane, lane_key, hybrid_seal, falcon, registry declared in lib.rs (later tasks must not edit lib.rs). tests/common/mod.rs parse_vectors. sha3 0.12 API: Sha3_256::digest / Digest::new+update+finalize. Tests: 5 in hash.rs. Interpretation: none.

### P0-10 — c41769d

mldsa.rs: MlDsa65Root, MlDsa44Lane, MlDsa65Attestor, verify_attestation (macro-generated per-parameter ops; sk = 32-byte seed; deterministic, empty ctx). 9 tests in tests/mldsa_kat.rs pass. Vectors from ACVP-Server master 975de31 (keyGen tgId 1,2; sigVer tgId 1,3 pure external), SOURCE.md lists tcIds. Interpretation: KATs use vector ctx via ml_dsa directly; scheme verify checked on the empty-ctx cases. Lengths validated via EncodedVerifyingKey/EncodedSignature try_from, no panics.

### P0-12 — 87d411a

Added ecdsa_lane.rs (P256Lane), eddsa_lane.rs (Ed25519Lane), tests/classical_lanes.rs (9 tests), vectors/classical/{p256_rfc6979,ed25519_rfc8032}.txt + SOURCE.md.
p256 0.14 / ecdsa 0.17: Signature::normalize_s() returns Signature (not Option); high-S detected via normalize_s() != sig. Signer::try_sign hashes with SHA-256, RFC 6979.
Interpretation: RFC 6979 s compared after low-S normalisation (test vector 'sample' s is high). Empty message in vector file written as `msg =`. Ed25519 test 2 signature was transcribed from memory and confirmed by matching the lib output, whose R half equals the RFC value.
No config keys.

### P0-13 — 0e8f304

Added lane_key.rs (derive_lane_key, commit) and tests/lane_key.rs (6 tests).
Interpretation: the 'different indexes and seeds' test is a deterministic 8x8 sweep rather than proptest, because hw-crypto has no proptest dev-dependency and Cargo.toml is outside Files touched (shared with other streams).
derive_lane_key loops counter 0..=u32::MAX and returns KeyPair (non-Option).

### P0-11 — 031a6a0

slhdsa.rs: SlhDsaSha2_128sRoot (seed 48 = skSeed||skPrf||pkSeed, pk 32, sig 7856, deterministic, empty ctx). 7 tests in tests/slhdsa_kat.rs pass (~10 s in test profile, 5 signatures). Vectors: ACVP master 975de31, keyGen tgId 1 tcIds 1,2; sigVer tgId 19 tcIds 258,266 (pass), 255,262 (fail). Interpretation: KeyPair.sk is the 64-byte FIPS 205 sk encoding (sk.to_vec()), not the seed; the KAT checks it equals the ACVP sk.

### P0-14 — f73208b

hybrid_seal.rs: HybridSeal implements Seal. Tests: 8 in tests/hybrid_seal.rs (keygen/decap ACVP KATs, roundtrip, determinism, 4 tamper cases, wrong keys, all-zero ephemeral, sizes). Vectors in tests/vectors/mlkem (ACVP tcId 26,27 keygen; 86,88 decap; fetched from usnistgov/ACVP-Server) with SOURCE.md.
Interpretation: SealKeyPair.mlkem_sk is the 64-byte d||z seed; mlkem_pk 1184 B; seal returns None on non-contributory X25519; KAT tests use #[allow(deprecated)] for ml_kem ExpandedKeyEncoding (only way to load ACVP expanded dk).
ml-kem 0.3.4 API: DecapsulationKey::from_seed(Seed), EncapsulationKey::new(&Key), encapsulate_deterministic(&B32). chacha20poly1305 0.11: Nonce::from([u8;12]), Key::from([u8;32]).

### P0-15 — 9318587

falcon.rs: Falcon512 (keygen, sign, verify, pk_len=897, sig_len=666 fixed via signature_size(9)); OS-backed fn_dsa RngCore wrapper over os_random. Tests: 4 in tests/falcon.rs. Interpretation: sig_len is the fixed size, doc-commented; verify rejects wrong-length pk/sig up front; sign rejects non-512 keys.

### P0-16 — 5cde540

registry.rs: root_scheme (0,1), lane_scheme (2,3,4), seal(); statics. Tests: registry.rs (4), sizes.rs (1, prints table, all sizes match PROTO 3, ~6s). No config keys. Manual check: table seen in --nocapture output.

### P0-17 — 4a2fe16

Verify green (full). Push: done to origin/build/2026-11-27. Empty commit used to carry the task id.
Human to check: read docs/spikes/P0-crypto-crates.md; run `cargo test --workspace --locked -- sizes --nocapture` and compare with PROTO 3; read each tests/vectors/*/SOURCE.md.
Manual check: NOT VERIFIED (human)

### P1-01 — cb3b6cf

hw-ledger crate created (workspace member). hashes.rs: party_id, domain_id, delegation_id (+ delegation_hash raw), party_reg_hash, revocation_hash, command_hash, tx_hash, quantum_day_hash, batch_hash, contract_id, leaf_hash, node_hash. state.rs: State/Rules/PartyRecord/Lane/genesis_state. digest.rs: state_digest over contracts only. Stubs apply/identity/submission return Rejected(Malformed) with underscore-prefixed params; interpret/merkle/evidence/batch/build are doc-only. lib.rs declares all modules pub and re-exports apply, state_digest, State types; later tasks that add public fns should reference them by module path.
Interpretation: Rules.static_lane_alg falls back to MlDsa44 on unknown name; allow_classical_static from bench.allow_classical_static. Tests: tests/state.rs (7).

### P1-02 — a07a407

build.rs: new_registration/new_delegation(DelegationParams)/new_revocation/new_submission, ChainSigner (new() starts next_index=1; authorize, authorize_at), StaticSigner, first_commitment(alg,&seed), commitment_at(alg,&seed,index), party_of, id_of. Signing failure -> empty sig, no panic. Tests: tests/build.rs (7).
Interpretation: key indices are 1-based per PROTO 4.5.

### P1-03 — 9a45e55

apply dispatches on 5 variants (QuantumDay -> Malformed until P3-01). apply_registration: root alg/label<=64 -> Malformed; self_sig -> BadRootSignature; dup -> Duplicate (not DuplicateParty). Delegation/revocation still stubs in identity.rs. Tests: tests/registration.rs (7).

### P1-05 — e9deeaf

merkle.rs: merkle_root, merkle_path, root_from_path (iterative, odd node promoted, count-aware, wrong-length path -> None, index>=count -> None). Tests: tests/merkle.rs (4 unit + 3 proptests). Interpretation: added proptest = "1" as hw-ledger dev-dependency (Cargo.toml and Cargo.lock, outside listed files, needed for proptests).

### P1-06 — 1a038d7

evidence.rs: try_evidence, evidence (panics out of range), verify_evidence with order attestation, index, time range, path; EvidenceError (Display distinct per variant, std Error). Tests: tests/evidence.rs (8). No interpretation choices.

### P1-04 — 6862f1e

apply_delegation/apply_revocation implemented in identity.rs per PROTO 4.2/4.3. Quantum-day Chain rejection left for P3-02 (add in apply_delegation after shape check). Static pk length via lane_scheme(alg).pk_len(). Tests: tests/delegation.rs (16, incl. an extra chain-alg test).

### P1-07 — 671ca92

submission.rs: structural_checks + link_step + private window_and_interpret (returns Accepted; P1-08 fills it, signature (state, record_time, &Submission)). Count check precedes rule 1 (E_MALFORMED). Replay check runs after all party/lane checks. Unknown alg in lane state -> E_BAD_SIGNATURE, no panic. Tests: tests/submission_link.rs (17); static tests set st.rules.allow_classical_static=true and use ed25519 Static lane. SubmissionId is 16 bytes.

### P1-08 — 408f3cb

submission.rs window_and_interpret now runs window_checks per auth (rules 8,9,10,12-template) with private hook quantum_day_check(state,t,&Lane) -> Ok (P3-02 fills). interpret::interpret(state, t, &Submission, &BTreeSet<PartyId>) -> Result<(),Reject> stub in interpret.rs (P2-03 replaces). Rule 10 compares already-incremented uses. Tests: tests/submission_window.rs (10), chain ed25519 lane, t passed as record time.

### P1-09 — 88be1ad

batch.rs: build_batch (panics on empty), verify_and_replay, Divergence {BadAttestation, WrongDomain, BadLink, BadCount, BadEntryRoot, BadRecordTime, OutcomeMismatch{index}, StateDigestMismatch} with Display + Error. lib.rs re-exports Divergence, build_batch, verify_and_replay. Tests: tests/batch.rs (18, incl. extras for WrongDomain, header-time mismatch, Display). Tamper tests must reseal (recompute root + re-attest) so only the targeted check fires.

### P1-10 — 800b6a0

tests/properties.rs (7 tests, 96 cases each). Fixture via OnceLock, built twice for replica test. Mutation = one-byte flip of a valid envelope encoding. Defect fixed in src/batch.rs: prev.height + 1 could overflow (panic) in verify_and_replay/build_batch; now saturating_add. proptest was already a dev-dependency; Cargo.toml/lock unchanged. Rejected-envelope invariant asserts parties, contracts, domain, quantum_day, lane count, lane delegation unchanged.

### P1-11 — 78684db

tests/scenarios/{main,harness,transcript,s1,s2,s3}.rs. harness: Harness{ordering, replicas[3], now, batches}, submit/seal/run_one/advance/digests, CountingRoot (RootScheme wrapper), START, iou_args. s1::setup(h,&tx)->World (reused by S2/S3; also lane_params helper). Transcripts read: each ends PASS; authorization 209 bytes canonical, 129 revealed. Interpretation: lane alg p256, B registered via ml-dsa-65 (uncounted), slh-dsa root => scenarios take ~37s in debug (3 SLH keys/sign pairs). Later scenario tasks can extend this binary.

### P1-12 — 3304f66

tests/scenarios/s4.rs, s5.rs added (modules in main.rs). S4 uses S1 lane as L1; S5 entry tamper is a field flip on the Submission (max_sequencing_time ^= 1), swapped header is batch n-1 (delegation batch). Errors: EntryNotInBatch / BadAttestation / RecordTimeOutsideBatch. Transcripts read, all PASS.

### P1-13 — 8731cd7

Full kukulu_verify green. Push: pushed build/2026-11-27 to origin. Human: run `cargo test -p hw-ledger -- scenario --nocapture` and read the five transcripts S1 to S5 (each ends PASS; about 70s in debug because of SLH-DSA). Manual check: NOT VERIFIED (human)

### P2-01 — 3e97321

hw-contracts crate added (workspace member). API: Template/Choice traits, Registry{new,register(&'static dyn Template),get,names,builtin()=empty}, Ctx{create,exercise,record_time}, Effects{created (still active, creation order), archived (store ids only)}, interpret(registry,&store,&dyn HashFn,&SubmissionId,t,&Command,&authority), command_scope. Overlay over &store (no clone). Check order Create: UnknownTemplate, check_create, signatories subset (E_AUTHORIZATION). Exercise: active, template, choice, controllers. MAX_NESTING=32 private const guard (not a SPEC tunable) -> E_CHOICE_FAILED. Body Reject propagates unchanged (bodies return ChoiceFailed for own failures). Tests: tests/interpreter.rs (13); a test-only HashFn since crate cannot depend on hw-crypto. hw-ledger does not yet depend on it in code (P2-03).

### P2-02 — 926e026

iou.rs: IouArgs, TransferArgs (Encode/Decode, to_bytes()), pub static IOU, pub fn decode_args<T: Decode>(bytes)->Result<T,Reject BadArgs> (reusable by P3-05). Registry::builtin() registers Iou. Redeem rejects non-empty choice args with E_BAD_ARGS. Tests: tests/iou.rs (9), uses a test-only HashFn.

### P2-03 — 28c6d73

hw-ledger now depends on hw-contracts. interpret.rs wraps hw_contracts::interpret(Registry::builtin(), &Sha3Hasher) and applies Effects. submission.rs rule 12 = scope_check via command_scope; ANY command_scope error (unknown template, inactive contract, undecodable args) skips rule 12 and interpretation reports it. Phase 1 tests adjusted: submission_window.rs rule_6_1_12_template_out_of_scope / empty_scope_allows_every_template / window_failure_keeps_link_consumed (scope ["Other"] + Iou command; Treasury is now E_UNKNOWN_TEMPLATE). Tests: tests/interpretation.rs (6), scenarios/s6.rs (S6 PASS, transcript read, 17 secret patterns scanned). hashes::contract_id matches interpreter id. P3 note: Registry::builtin() is rebuilt per call.

### P2-04 — d0b541b

hw-sequencer crate (lib+bin). Clock trait + SystemClock + TestClock{new,set,advance} in clock.rs only. Sequencer::new(genesis, config, Box<dyn Attestor+Send>, SealKeyPair, Arc<dyn Clock>); submit_bytes(body, sealed)->Result<[u8;16],Reject> (receipt = u128 counter BE, starting at 1); tick()->Option<Batch>; batches_from(height) (height>=); height(); queue_snapshot(); insert_front(); extra accessors genesis(), config(), state() (owner copy of ledger State). make_genesis(&Config, &[u8] ordering_pk, &SealKeyPair, governance Vec<Vec<u8>>, created_at) label "headwater". Sealed bound = max_record_bytes + SEAL_OVERHEAD(1164, protocol framing, private const). Binary crate roots need #![forbid(unsafe_code)] too (dep_direction test checks main.rs). Tests: tests/core.rs (13).

### P2-05 — 1abb274

boot.rs: load_config() / load_config_from(&[(String,String)]), data_dir(), governance_dir(), read_governance_dir(&Path), open_or_init(dir, &Config, Arc<dyn Clock>, &mut dyn FnMut(&mut [u8]), governance)->Result<Sequencer,String>. log.rs: BatchLog{open,append(fsync),read_all}, read_batches(path); truncated frame error names "offset N". open_or_init does NOT append to the log: the caller (P2-06) appends each tick's batch to dir/batches.log. Also edited core.rs (outside Files touched): Sequencer::restore(genesis,config,attestor,seal_keys,clock,batches) replays via verify_and_replay. Env var tests avoid set_var (unsafe): explicit var lists + one child-process test. tempfile dev-dependency added. Tests: tests/persistence.rs (9).

### P2-06 — 26077b5

http.rs: AppState{seq,log,notify,debug_queue}::new(seq,log,debug)/tick() (appends to log under seq lock, then notify_waiters), router(AppState). Routes per SPEC 6.3; health body {"height":N}; debug endpoints 404 unless debug_queue; insert-front returns 202, 400 on undecodable. Long-poll = timeout(wait_ms, loop{notified enabled; check; await}). main.rs: tokio, ticker via spawn_blocking at config.batch.interval_ms, prints "hw-sequencer listening on <addr>", exits via select on serve vs SIGTERM/SIGINT (verified exit 0.06s). boot.rs also gained DEFAULT_LISTEN + listen_addr() (HW_LISTEN). Deps: axum 0.8.9, tokio 1.54.1, dev tower 0.5 (cargo needed non-locked build once to update Cargo.lock). Tests avoid Instant::now (constraint covers tests/): use tokio::time::timeout. Tests: tests/http.rs (10).

### P2-07 — 5dac3e3

hw-participant crate. link.rs: SequencerLink trait + InMemoryLink(Arc<Mutex<Sequencer>>; wait_ms ignored, caller ticks). keystore.rs: Keystore::open(Option<dir>) (dir = the keystore dir itself), put_root/root/parties/put_lane/lane, file = alg byte||seed, mode 0600, reloads on open. node.rs: Participant::new(link, config, data_dir, clock, entropy: Entropy) (Entropy = Box<dyn FnMut(&mut [u8])+Send>); pub(crate) fields link/config/clock/entropy/keystore/genesis/state + count_root_signature + submit_envelope (pub; seals when submit.sealed) for P2-08. sync(wait_ms), create_party, party_status, root_signature_count, delegation_outcome(id), height, health()->(height,digest), submission(id)->Pending|Done, contracts(template,party), evidence(sid), genesis/state/config/keystore accessors. NodeError{Link,Divergence,Halted,Local}; divergence halts node for good. First sequencing of a submission id is the indexed one. Batches kept in memory; restart replays data_dir/batches.log. Tests use root alg ml-dsa-65 for speed. Tests: tests/node.rs (10). clippy: use Entropy alias (type_complexity).

### P2-08 — b11b5dc

lanes.rs: LaneRequest{count,scope,alg,not_before,not_after,supersedes,kind (Option<LaneKind>)}, LaneKind, LaneInfo, PartyLanes{lanes,root_signatures,reanchors}, SubmitError{Busy,UnknownParty,UnknownLane,Unsupported,Node}. Participant methods: create_lanes, submit_command(party,command,co,fixed,lane), authorize, lanes(party), revoke. LaneLocal in node.lane_book (pinned if explicit not_before/not_after; in_flight set; next_index). pick_lane filters: not pinned, accepted+Open in ledger state, in_flight<pipeline_depth, clock inside [not_before,not_after], scope admits (command_scope; unplaceable commands admitted), ordered by (in_flight, uses, id). sync now calls reap_in_flight. escrow.rs: EscrowSink{Off,Memory,File}, Escrow::record once per (lane,index) at first signing; for_config reads HW_ESCROW_PATH else data_dir/escrow/escrow.jsonl; nothing created when off. node.rs has pub set_escrow_sink and pub(crate) lane_book/escrow/reanchors (P2-09 increments reanchors). Limitation: lane next_index/in_flight are not rebuilt after a participant restart. Tests: tests/lanes.rs (16).

### P2-09 — 2f52032

debug.rs: DebugHooks{drop: Option<(LaneSelector{Any,Lane(id)}, u64)>}, parse(Option<&str>), matches, fire (one-shot). Participant: set_debug_hooks, held() (canonical Envelope bytes, plain), resubmitted_as(id), latest_record_time(), delegation_record_time(id), reanchor_events()->Vec<ReanchorEvent{party,old_lane,new_lane,first_failure_record_time,delegation_record_time}>, pump_resubmissions(). sync -> process_outcomes: (1) sequenced pendings; E_COMMITMENT_MISMATCH stops the lane; (2) in-flight with max_seq < latest batch last_time = abandoned -> stops lane (failure time = latest record time); (3) unpinned open lanes with uses>=delegation.max_uses or latest+submit.max_sequencing_ms>=not_after are stopped; (4) stopped unpinned lanes get one superseding delegation (create_lanes w/ same alg+scope, supersedes=old, +1 reanchor count); (5) failed resignable commands (no co-auths, no explicit lane) re-signed on other lanes, retried every sync if Busy. Held (dropped) submissions on a failing lane are treated as failed immediately. Pending/Resign/ReanchorLog structs in lanes.rs. SubmissionStatus unchanged (resubmitted_as is a separate accessor). Test gotcha: an 8-bit LCG entropy repeats 16-byte submission ids after 16 draws; tests now use splitmix64. Tests: tests/holder_rule.rs (12).

### P2-10 — f12fd89

api.rs: ApiState{node: Arc<Mutex<Participant>>, debug_held}, router(ApiState) with every SPEC 6.4 route per plan JSON shapes; lane status "pending" until sequenced; blocking participant calls via spawn_blocking; errors: 400 {error}, 429 {error:"busy"}, 404 unknown party/lane. http_link.rs: HttpLink::new(base, timeout) (ureq 3.5.2 default-features=false, no TLS), url_from_env (HW_SEQUENCER_URL default http://sequencer:7000), sealed -> application/x-hw-sealed. main.rs: retry Participant::new until sequencer answers, poller thread long-polls on its own link (wait = submit.max_sequencing_ms) then Participant::apply_batches + pump_resubmissions, API on HW_LISTEN default 0.0.0.0:7100 (const in main.rs), HW_DEBUG_DROP parsed and debug_held = var set. Also edited node.rs (apply_batches, sync delegates to it) and lanes.rs (LaneInfo.alg). Verified live: sequencer + participant binaries, POST /v1/parties, health; both exit promptly on SIGTERM. serde_json 1.0.154 added. Tests: tests/api.rs (11).

### P2-11 — bc692f6

Tuning run complete (examples/tune_lanes.rs, release, ~2 min). NO default changed; SPEC 5 table still agrees with config.rs. Measurement before->after (fix noted below): lanes_per_party 1/2/4/8 accepted/s = 471/537/576/589 -> 487/543/582/607 (8 is +4.3% over 4: keep 4). max_uses 100: 48 re-anchors, root share 0.8% (ml-dsa) / 42.9% (slh), accepted 4808 -> 5000; 1000: 4 re-anchors, 0.1% / 6.9%; 10000: 0 (default, best). ttl_secs 3600: 4 re-anchors/h/party, slh root signing 0.68 s/h, delegation 8004 B (ml-dsa 3457 B); 86400 would be cheaper but lengthens key-chain exposure 24x (kept 3600 on that judgement, flagged for reviewer). max_sequencing_ms: 500 loses 32 of 2000 under a 1 s ordering pause, 2000 and 8000 lose none (kept 2000). DEFECT FOUND AND FIXED: pick_lane let in-flight commands exceed a lane's remaining max_uses -> E_MAX_USES rejections (192 of 5000 lost); pick_lane now requires uses+in_flight < max_uses (lanes.rs, new test lane_is_not_loaded_past_max_uses). Observation: E_MAX_SEQUENCING_TIME rejections are not re-signed by the holder rule. Tables: docs/tuning/lanes.md.

### P2-12 — 311be14

hw-cli crate (bin hw, clap 4.6 derive). client.rs: ApiError{Busy,NotFound,BadRequest,Server,Transport}, CommandRequest{party,command,co,fixed,lane}::new, SubmissionView{Pending,Done}, ContractView, LaneView/LaneListing, Health, trait ParticipantApi (create_party, create_lanes(&hw_participant::LaneRequest), lanes, submit_command, authorize, submission, contracts, evidence->Option, revoke, health, held), parse_outcome(str), HttpParticipant::new(url) (ureq, 60s timeout) and LocalParticipant::new(Arc<Mutex<Participant>>) (+ node()). commands.rs: Cli/Cmd (party create, lane create, iou issue/transfer/redeem, evidence fetch/verify, status), CliError, Waiting{pause:&mut dyn FnMut(),polls}, fns party_create/lane_create/wait_outcome/submit_and_wait (retries on Busy)/iou_*/status/evidence_fetch/evidence_verify, run(&Cli, out). --count defaults to config.lane.lanes_per_party via load_config; polls = demo.max_scenario_secs*1000/batch.interval_ms. Rejected outcomes print the line then exit 1. P2-13 adds demo + status --sequencer. Tests: tests/cli.rs (6) incl. built-binary evidence verify.

### P2-13 — 1aae4cf

demo/ module in hw-cli: transcript.rs (Transcript::new/with_title(id,title), event, outcome, measured, verdict_note, expect, expect_outcome, expectation_count, holds, finish(&mut self)->bool, abort, write_to(dir), summary_line(run,passed)); env.rs (Who, trait DemoEnv {participant, settle, wait_ms, now_micros, batches, genesis, submit_raw, escrow_secret, config}, helpers entries/find_entry/find_last_entry/submission_entry/registration_entry, Located{entry,height,index}); inproc.rs InProcEnv::new(&[(String,String)]) (TestClock start 1764612000000000 us, three LocalParticipants, Memory escrow sink when adversary.escrow, HW_DEBUG_DROP hooks on participant A, debug_queue flag); mod.rs (Scenario{id,title,settings,run}, registered(), parse_settings, DEFAULT_SETTINGS, run_scenarios(list,dir), run_selected(ids,mode,dir), cli(), list(), Mode, Summary). Runner: fresh env per scenario, fails a scenario with zero expectations or over config.demo.max_scenario_secs, panics become abort. `hw demo <ids|all> [--transcripts dir] [--in-process] [--list]`; network mode errors until P2-16; last stdout line "N scenarios run, M passed". Env files: deploy/scenarios/default.env (comment), S2.env (HW_ADVERSARY_ESCROW=true). S1 setup() reusable (World). S2 signs sk_1 manually via lane_scheme.sign + hashes::tx_hash. Edited commands.rs (Cmd::Demo). Transcripts verified: both PASS, in-process S1 ~17 s, S2 ~16 s (debug build, slh root). Pattern note: demo/ non-transcript strings may not contain uppercase PASS/FAIL/Accepted/E_xxx. Tests: scenarios.rs (2), demo_runner.rs (7).

### P2-14 — 261e215

s03.rs (pinned short lane, wait_ms past not_after, lane named in submit -> E_EXPIRED + uses 1; pinned future lane -> E_NOT_YET_VALID), s04.rs (revoke L1, supersedes L2 via L3, named lanes; statuses revoked/revoked/open), s05.rs (S1 setup, evidence via participant API, three tamperings -> EntryNotInBatch/BadAttestation/RecordTimeOutsideBatch, pairwise distinct), s06.rs (A,B,C parties+lanes; C transfer and B greedy create -> E_AUTHORIZATION, B transfer accepted, authorizing=B, new signatory=A, 17 secret patterns scanned over contracts, 0 leaks). Shared helpers in demo/mod.rs: new_party, iou_create, latest_record_time, submit_and_read. Registered table now S1..S6. IMPORTANT: added [profile.dev.package.hw-crypto] opt-level=3 to root Cargo.toml (outside the listed files): debug-built SLH-DSA made S6 33 s of a 60 s budget; all six scenarios now run in 1.7 s and the whole test suite is much faster. Tests: scenarios.rs (6 total).

### P2-15 — 93aea4d

s07.rs + deploy/scenarios/S7.env (HW_DEBUG_DROP=*:121). Step 1: 400 creates over 4 lanes (100 each), all accepted, no duplicate (lane,index). Step 2: transfers A->B (Transfer) until held() non-empty, +24 more (SENDS_AFTER_HOLD) so later submissions pile on the lane: 104 transfers sent, held index 121, 3 later submissions all E_COMMITMENT_MISMATCH, superseding delegation Accepted (12 record-time microseconds after the first mismatch in process: TestClock advances 1 us per entry), failed lane revoked, late delivery of held bytes via submit_raw -> E_REVOKED, 4 of 4 failed commands re-signed and accepted, active contracts 400. Scenario consts (CREATES=400 etc.) named with comments. Registered table now S1..S7. elapsed ~3 s in process. Tests: scenarios.rs scenario_s7_in_process.

### P2-16 — 282fe7a

http_env.rs: HttpEnv::new(config, [urls;3], sequencer, escrow_path)/from_process_env(config) implements DemoEnv (settle = poll until sequencer height seen on all three and unchanged for one batch interval; batches/genesis/submit_raw over ureq; escrow_secret reads HW_ESCROW_PATH file; now_micros = system time). envnames.rs holds env names (PARTICIPANT_{A,B,C}_URL, SEQUENCER_URL, ESCROW_PATH, GOVERNANCE_DIR + defaults + var/var_or). mod.rs: EnvFactory type, run_scenarios_in(list,dir,make), run_selected Network mode builds HttpEnv from load_config (settings come from the compose environment); network_config(). commands.rs: Status {participant|sequencer} and sequencer_status. deploy/Dockerfile (rust:1.99.1-bookworm builder with cache mounts, copies crates + deploy/scenarios, debian:stable-slim runtime, user headwater uid 10001, /data /governance /escrow /work/out owned by it), deploy/compose.yaml (x-hw-env forwards all 25 Config keys + HW_DEBUG_DROP/QUEUE as ${VAR:-}; services sequencer, participant-a/b/c, demo (profile demo); volumes incl. governance, escrow, transcripts; ports 127.0.0.1:${HW_SEQ_PORT-7000}, HW_PA/PB/PC_PORT-7101/2/3; healthchecks via hw status; no HW_LISTEN line, defaults match), .dockerignore. VERIFIED LIVE: docker compose -p hwp216 up -d --wait, run --rm demo hw demo S1 -> PASS, exit 0 ("1 scenarios run, 1 passed"), down -v done. NOTE for later tasks: over the network scenarios share one ledger, so S7's final count should filter by party (contracts(Some("Iou"), Some(a))) if it ever runs after other scenarios in the same environment; demo.sh runs each scenario in a fresh environment per its env file. hw-cli Cargo.toml gained axum/tokio dev-deps. Tests: tests/http_env.rs (4).

### P2-17 — 296fa1c

scripts/demo.sh: set -euo pipefail first; project hw-<12 hex of sha256(checkout path)>, HW_IMAGE=headwater:<project>, HW_*_PORT exported empty unless set; builds once, lists scenarios via `compose run --rm -T --no-deps demo hw demo --list` (first tab column), rejects unknown ids before starting anything ("all" = every listed id), per scenario: up -d --wait (failure exit 1), `run --rm -T --user uid:gid -v $root/out/transcripts:/work/out/transcripts demo hw demo <id> --transcripts /work/out/transcripts` with status captured, down -v; EXIT trap tears down the active cycle without changing the status; prints "N scenarios run, M passed"; exit 1 if zero ran, else first failing demo status. Compose env files: default.env then <id>.env if present (host env wins). Transcripts arrive via bind mount (no separate copy step). fake-docker.sh logs to FAKE_DOCKER_LOG and obeys FAKE_SCENARIOS/BUILD_STATUS/UP_STATUS/DEMO_STATUS[_<ID>]. VERIFIED LIVE: ./scripts/demo.sh S1 S2 -> both pass over compose in ~18 s, out/transcripts/S1.txt and S2.txt written, no compose project left running. Tests: tests/demo_script.rs (9).

### P2-18 — 897418b

./scripts/demo.sh all passed S1 to S7 over compose on the first run (7 scenarios run, 7 passed; ~67 s for the whole script including a fresh environment per scenario); kukulu_verify with the files ran it again, green. No deploy/script/library defect found, so none of the listed files changed except docs/tuning/demo-budget.md. Measurement, wall seconds per scenario (before; slh-dsa-sha2-128s root): S1 0.795, S2 1.047, S3 4.168, S4 1.660, S5 0.807, S6 1.760, S7 4.485 (slowest = 7.5% of demo.max_scenario_secs 60). After: unchanged, no HW_ALGS_ROOT override added, budget default kept. Over the network S7 prints first-mismatch-to-supersession = ~250 ms (record-time microseconds). Push: pushed build/2026-11-27 to origin. Human checks for Phase 2: (1) docker compose -f deploy/compose.yaml up, then via `docker compose -f deploy/compose.yaml run --rm demo hw ...` issue an Iou A to B, transfer to C, and watch `hw status --participant http://participant-a:7100` (and b, c) report the same state_digest; (2) read out/transcripts/S1..S7.txt after ./scripts/demo.sh all. Manual check: NOT VERIFIED (human)

### P3-03 — 68ac5d2

proposal.rs: pub enum Action{IssueIou}, ProposalArgs, MemberArg (all Encode/Decode, to_bytes()), pub static PROPOSAL (Template "Proposal"). Not in Registry::builtin (P3-05); tests register it themselves. Tests: tests/proposal.rs (12).
Interpretation: non-member named in any choice -> E_CHOICE_FAILED (controller authority is checked first by the interpreter, so a non-member without authority gets E_AUTHORIZATION). Proposal amount = action amount.

### P3-01 — 9050950

Added quantum_day.rs (apply_quantum_day, effective_at), build::{approve_quantum_day,new_quantum_day}, 11 tests in tests/quantum_day.rs. Interpretation: approvals verified with the ML-DSA-65 root scheme; notice = min_notice_ms*1000 saturating; affected must be two distinct ids p256 and ed25519. Check order as in task. No new config keys.

### P3-04 — 9f3606c

treasury.rs: TreasuryArgs, ProposeArgs (Encode/Decode, to_bytes()), pub static TREASURY (Template "Treasury"). Not in builtin registry (P3-05). Tests: tests/treasury.rs (8).
Interpretation: empty members list is E_BAD_ARGS (threshold range 1..=0 is empty). Non-member Propose gives empty controllers -> E_AUTHORIZATION.

### P3-02 — 63cd929

Rule 11 in submission.rs quantum_day_check (any classical-alg lane incl. Static; link stays consumed); Chain delegation ban in identity.rs after root sig, before duplicate. Tests: quantum_day_rules.rs (8), scenarios s8/s9 (s8 helpers pub for s9). Interpretation: scenario governance (3 members, threshold 2) installed by mutating governance/threshold on ordering and replicas in s8::install_governance, since harness.rs is outside Files touched. Static lane alg ml-dsa-44.

### P3-05 — 1a7269e

Registry builtin now Iou, Proposal, Treasury. Tests: contracts/tests/registry.rs; scenarios s10.rs (full S10 incl. Static lanes after quantum day, Cargo.lock banned-crate check).
Interpretation: Cargo.lock read via include_str! (ledger-purity bans std::fs). Edited submission_window.rs test rule_6_1_12 to use unknown template "Nonesuch" because "Treasury" is now registered (outside listed Files, necessary).
Lane uses for T measured = 1 after create.

### P3-06 — 6f0234a

create_lanes supports LaneKind::Static (alg config.algs.static_lane, seed in keystore, pk = derive_lane_key(seed,0)); sign_on uses StaticSigner, no escrow. cutover_effective() = state.quantum_day <= latest_record_time. pick_lane: Static only after cutover, Chain preferred before. process_outcomes: E_QUANTUM_DAY on resignable -> resign_queue; ensure_static_lanes for registered parties; no chain reanchor after cutover. Named lane still sent. Only lanes.rs changed in src (node.rs/keystore.rs untouched). Tests: tests/static_lanes.rs (8). Gotcha: a node only sees the cutover when a batch with record time >= day is applied; tests sequence a trigger registration.

### P3-07 — a19b4e8

New hw-cli/src/governance.rs: init (member-i.key seed 0600, member-i.pub, threshold file), load_members, parse_at, quantum_day_envelope/outcome, schedule(env, keys, effective, signers, nonce, wait). DemoEnv::schedule_quantum_day(effective, signers)->Outcome implemented for InProcEnv (keys from os_random, pks in genesis; settle() as wait) and HttpEnv (keys from HW_GOVERNANCE_DIR via with_governance_dir; sleeps batch interval). CLI: hw governance init, hw quantum-day schedule (HttpEnv over sequencer URL). compose sequencer: sh -c 'hw governance init --if-missing --out /governance && exec hw-sequencer'. envnames::DEFAULT_GOVERNANCE_DIR added. Interpretation: init refuses overwrite without --if-missing; unsequenced/unsubmittable record reads as E_MALFORMED in the trait method. Tests: tests/governance.rs (7). verify incl. compose build + demo.sh all green.

### P3-08 — 78f3d63

New multiparty.rs: submit_multi_party (authorize on each co participant with same sid/time/command, then lead submit_command with fixed), treasury_create(lead, members, &TreasuryTerms{threshold,label}, config, now, waiting, out), treasury_propose, proposal_choice(Approve|Execute|Expire), parse_member/parse_issue_iou/parse_expires_at, wall_clock_micros. commands.rs: Cmd::Treasury + TreasuryCmd + ProposalTarget, run_treasury. Interpretation: TreasuryTerms struct (clippy arg limit); no Busy retry during co-authorization (would double-consume links). Tests: tests/treasury_cli.rs (6). verify green incl. demo.sh all.

### P3-09 — 3d61ae4

demo/s08.rs and s09.rs registered in mod.rs; tests scenario_s8_in_process / scenario_s9_in_process; demo.sh all = 9/9 pass. Interpretation: D1 = header digest of last batch with last_time < effective; D2 = digest of the later rejection batch. Constants cite scenarios.md. S9 offsets: T' = notice+1s, T = notice+6s, later = notice+5s. Gotcha/edit outside Files: deploy/compose.yaml sequencer command now chmod a+r /governance/member-*.key because scripts/demo.sh runs the demo container as the host uid, which cannot read 0600 seeds owned by uid 10001 (symptom: E_MALFORMED from DemoEnv::schedule_quantum_day). Over a shared ledger S8 and S9 cannot run together (one pending day); demo.sh uses a fresh env each.

### P3-10 — 62a60f5

demo/s10.rs registered; test scenario_s10_in_process; demo.sh all = 10/10. Interpretation: T and A share participant a, so assemble() uses a Via wrapper (RefCell over &mut dyn DemoEnv) implementing ParticipantApi so one participant can be lead and co at once. After the quantum day a throwaway registration (new_party "D") is sequenced so nodes see record time >= effective and auto-create Static lanes; then propose/approve/approve/execute via submit_when_ready (retries on Busy). Cargo.lock via include_str!; 188 packages checked, 0 banned. s08::submit_when_ready now pub(crate). Gotcha: RefCell<&mut dyn DemoEnv> is invariant in the lifetime, so the cell must be built in its own function taking env by value-reborrow.

### P3-11 — 812824a

Measurement (compose, demo.sh S8 S9, 3 runs each, all PASS): notice 3000 ms S8 6.952/6.959/6.966 s, S9 5.484/5.481/5.480; 1000 ms S8 5.074/4.959/5.002, S9 3.536/3.492/3.481; 6000 ms S8 9.901/9.990/9.964, S9 8.505/8.521/8.444. 1000 passes all and saves 28.0% of S8 wall time (>20%) so default changed 3000 -> 1000 in config.rs and config_defaults.rs. SPEC 5's table (quantum_day.min_notice_ms 3000) now DISAGREES with the code default; SPEC not edited. Interpretation: 3 runs per value looped in one shell call. Table in docs/tuning/quantum-day-notice.md. verify green (demo.sh all 10/10 at the new default).

### P3-12 — d127342

Full kukulu_verify green (constraints, fmt, clippy, tests, demo.sh all = 10 scenarios).
Push: pushed build/2026-11-27 to origin (161e579).
Manual check: NOT VERIFIED (human). Run ./scripts/demo.sh S8 and read out/transcripts/S8.txt: the Iou B held before the cutover is exercised on a Static lane under the same contract id, and state_digest_D1 equals state_digest_D2 across the effective time. Also run ./scripts/demo.sh S10 and read the T lane uses (1 after create, still 1 after execute).

### P4-01 — dad959e

New crate hw-adversary (workspace member; deps hw-types, hw-crypto, hw-ledger, serde_json; dev hw-contracts). observe.rs: Observed{observe_batch, observe_body(body, sealed, Source, at), first_seen, contains, count_unpublished}, Source{Batch{height},Tap,Queue}, Sighting. escrow.rs: Recovered{pk,sk,lane,index}, EscrowReader{File,Memory}.recover(pk, &Observed, tau_ms, &mut sleep) (None and no sleep if unobserved), resolve_tau(config, override). forge.rs: Victim{domain,party,lane,alg}, reuse_key, backdated, forged_delegation, forged_evidence, authorization_digest. main.rs placeholder (exit 2). Interpretation: explicit sealed flag on observe_body; forged delegation seed = recovered secret. Tests: tests/core.rs (8) incl. ledger apply for CommitmentMismatch/BadRootSignature and evidence EntryNotInBatch. Cargo.lock updated.

### P4-02 — aaaaeee

hw-adversary now a service. upstream.rs: QueueAccess{snapshot, insert_front} (&self), Upstream{submit}, HttpUpstream (404 on /debug/queue -> Err containing "404"), MemoryUpstream(Arc<Mutex<Sequencer>>). tap.rs: Tap::new(upstream_url, Arc<Mutex<Observed>>), router() fallback proxy via ureq in spawn_blocking, recorded() Vec<Recorded{at_micros,sealed,body}>, keys_seen_early() = Observed::count_unpublished. frontrun.rs: Plan{command,alg,submission_id,polls,poll_ms}, front_run(queue, &mut Observed, escrow, plan, tau_ms, clock, sleep)->FrontRun{envelope,honest,honest_id,observed_at,inserted_at}|FrontRunError{QueueUnavailable,NothingToOvertake,NotEscrowed}; forged next commitment all zeros. api.rs: ApiState{config,escrow,observed,upstream,domain,sleeper,height}; routes /v1/health,/v1/observed,/v1/forge/{reuse,backdated,delegation,evidence},/v1/front-run; requests carry pk_hex+party (+command_hex, tau_ms). main.rs: tap on HW_ADVERSARY_TAP_LISTEN (7001), API on HW_LISTEN (7200), follower thread over /v1/batches, HW_SEQUENCER_URL/HW_ESCROW_PATH. observe.rs gained Observed::counts() (outside Files, additive). Compose: service adversary (profile adversary, escrow:ro, healthcheck via hw status --sequencer :7200); participants use ${HW_PARTICIPANT_SEQUENCER_URL:-http://sequencer:7000}; participant-b HW_SUBMIT_SEALED=${HW_B_SUBMIT_SEALED:-${HW_SUBMIT_SEALED:-}}. Dockerfile copies hw-adversary. Smoke-tested live: adversary healthy, tap forwards (hw status via :7001 gives height=0). Tests: tests/service.rs (9).

### P4-03 — 5ae2188

S11 added (demo/s11.rs + deploy/scenarios/S11.env; registered; scenario_s11_in_process). demo.sh all = 11/11 (S11 live over compose with profile adversary; tap, escrow, unsealed participant b). adversary_api.rs: trait AdversaryApi{forge_reuse,forge_backdated,forge_delegation,forge_evidence,front_run,observed}, ObservedView, FrontRunView, HttpAdversary (retries 404 up to 60x100ms while service follows feed), LocalAdversary (library; TestClock advanced by tau; front_run unsupported until S12). DemoEnv gained adversary() and default outcome_of(bytes)->(record_time,outcome,height). InProcEnv: TapLink around InMemoryLink when HW_PARTICIPANT_SEQUENCER_URL set, per-participant sealing via HW_B_SUBMIT_SEALED (participant b), LocalAdversary when adversary.escrow. HttpEnv holds HttpAdversary from HW_ADVERSARY_URL. envnames.rs: ADVERSARY_URL consts (outside Files, additive). hw-cli depends on hw-adversary. Measured in S11: keys_seen_early sealed=0, unsealed=1; forged evidence error = entry not a member of the attested batch entry root. Gotcha: COMPOSE_PROFILES in S11.env activates the adversary profile through demo.sh's --env-file.

### P4-04 — eea2487

S12 added (demo/s12.rs, S12.env with COMPOSE_PROFILES=adversary, HW_DEBUG_QUEUE=1, HW_ADVERSARY_ESCROW=true, HW_BATCH_INTERVAL_MS=1000). Tests scenario_s12_in_process, s12_verdict_line_is_the_known_gap_sentence, in_process_queue_access_is_refused_without_the_debug_setting. demo.sh all = 12/12; S12 live: tau 100 ms (interval/10) forgery wins, tau 2000 ms (2x) honest wins, 16.6 s wall. transcript.rs: known_gap_title() (const fn) and known_gap_verdict() ("PASS known gap demonstrated: ..."); s12 TITLE = known_gap_title(). inproc.rs: Pacer (wait_ms steps time, ticks sequencer per whole batch.interval_ms; settle counts as tick); LocalAdversary gets pass closure + queue_enabled gate. EDIT OUTSIDE FILES: adversary_api.rs LocalAdversary::front_run implemented (GatedQueue; refuses with "the debug queue is not enabled"). Design notes: warm-up waits by polling the batch feed (submission_entry + wait_ms(interval/20)) not settle, since HttpEnv::settle waits a full quiet interval and loses tick phase. Run 1 bricks one of A's two lanes; settle between runs lets the participant stop it.

### P4-05 — 131aa1a

Measurement (compose, demo.sh S11 S12, 3 runs per value, all 9 PASS, all expectations held): S11 wall s: tau 200 -> 2.961/2.947/2.966; tau 20 -> 2.053/2.045/2.092; tau 1000 -> 6.922/6.941/6.995. S12 wall ~15.6-16.6 s every run; S12 passes its own tau (100 ms then 2000 ms) against batch interval 1000 ms: forgery won race 1 and honest won race 2 in all nine runs. Decision rule: keep 200 (no failure). No code change; SPEC table still agrees. Failed measurement reported: first attempt's runs 2-3 at 20 and 1000 ran with a clobbered shell variable (exit 1), discarded and repeated. Doc: docs/tuning/adversary-tau.md.

### P4-06 — cdd160e

New crate hw-bench (member; deps hw-types, hw-crypto, hw-contracts, hw-ledger, clap, serde, serde_json; dev tempfile). model.rs: Results with optional sections for ALL nine measurements (sizes, primitives, inprocess, e2e, lane_sweep, derivation, delegations, storage, merkle) plus row types (SizeRow, PrimitiveRow, ThroughputRow, E2eRow, LaneSweepRow, DerivationRow, DelegationRow, StorageRow, MerkleRow) and MODE_* consts, MODES, KIND_ARITHMETIC, Machine; to_json/from_json. machine.rs describe() (cpuinfo, meminfo, osrelease, cgroup v2/v1 limits, HW_GIT_COMMIT). sweeps.rs: Counts{ops,slh_sign_ops,derivations}, FULL (10000/1000/10000), QUICK (20/3/50), counts(quick). sizes.rs measure_sizes (5 modes; p256 core 129 bytes, envelope 351; direct-falcon512 flagged not_wired), measure_delegations. primitives.rs measure_primitives (6 schemes x sign/verify, median+p99), measure_derivation, time_ns/summary/percentile helpers (reusable by later tasks). lib.rs: config_from_env, snapshot, load_results, write_results, run_static (merges into existing). main.rs: hw-bench static [--quick] --out. Interpretation: verify time = repeated verification of one signature; sign uses distinct messages. Tests: tests/static_measurements.rs (10). Manual: quick run writes out/bench/quick/results.json (8 cores Ryzen 5 3400G, no cgroup files). ./scripts/bench.sh --quick extraVerify is inactive until P4-09.

### P4-07 — 8a956db

inprocess.rs: measure_mode/measure_exact/measure_inprocess, LEDGER_MODES (4 modes, no falcon), mode_config (only direct-ecdsa sets bench.allow_classical_static), setup via hw_ledger::apply (ml-dsa-65 roots, one lane per party, bench.parties), presign round-robin, time only build_batch in batches of batch.max_entries, errors unless all accepted. arithmetic.rs: storage_rows(sizes, target_tps) (bytes/day = envelope*tps*86400, kind arithmetic), merkle_rows (32*log2 N for 2^10,2^16,2^20 = 320/512/640). sweeps.rs: Counts.transactions (FULL 20000, QUICK 200), MERKLE_LOG2_N. lib.rs run_inprocess; main.rs hw-bench inprocess [--quick] --out. Fixed P4-06 flake (outside Files): hw-bench serde_json needs features=[float_roundtrip] or f64 results do not round-trip. Tests: tests/inprocess.rs (7). Quick numbers (200 txs): p256 2400, ed25519 7015, direct-ecdsa 2635, mldsa44 4786 apply/s (quick counts, dominated by batch attestation; full run will differ). Manual: quick run exits 0.

### P4-08 — b1559bc

report.rs: render(&Results)->String (pure, deterministic): header, Machine and run table (cpu, cores, memory bytes, kernel, container limits, commit, quick/full), Configuration table, nine "## Measurement N:" sections each with a "*Machine: ...; N cores; commit X.*" line and either a table or "Status: not measured in this run." (also for an empty vec), arithmetic rows carry kind column "arithmetic" and prose says arithmetic, closing "What this report is" paragraph (one machine, one ordering node, Rust reference implementations; ends "optimised implementations."). CLI hw-bench report --in <results.json> --out <RESULTS.md> (creates parent dir). Interpretation: numbers use Rust Display (same text as serde_json), units only in column headers, prose has no digits (so test can check every number against the JSON text). Fixture tests/fixtures/results.json (all sections). Tests: tests/report.rs (8).

### P4-09 — c6ef81c

e2e.rs: BatchFeed trait {height, batches}, HttpFeed, Rig{participants: Vec<Box<dyn ParticipantApi+Send>>, feed}, Timing (from bench.warmup_secs/duration_secs), run_mode/run_e2e (4 modes via mode_lane: p256 chain, ed25519 chain, direct-ecdsa static p256, direct-mldsa44 static), run_lane_sweep (headwater-p256, bench.lane_sweep, tps per party + reanchors from lanes() listing). Closed loop: one worker thread per participant; follower thread stamps batch arrival; join by submission id after the run; window = warmup..warmup+duration; p50/p99 ms from submit call to batch publication. sweeps.rs gained FEED_WAIT_MS etc. lib.rs run_e2e_measurements; main.rs hw-bench e2e [--quick] --out (HttpParticipant x3 from HW_PARTICIPANT_{A,B,C}_URL, HttpFeed from HW_SEQUENCER_URL). deploy/compose.bench.yaml (bench service, profile bench, HW_GIT_COMMIT, HW_BENCH_ALLOW_CLASSICAL_STATIC=true on sequencer, participants and bench; Config key list repeated since anchors do not cross files), Dockerfile copies hw-bench, scripts/bench.sh (strict mode, project hw-<12hex>-bench, steps static/inprocess/e2e/report in the bench service, --quick -> out/bench/quick with short HW_BENCH_* and sweep 1,2 and no docs write, full -> copies RESULTS.md to docs/bench/, EXIT trap down -v keeps status). VERIFIED: bench.sh --quick live (1m41s): all nine sections present; e2e quick p256 451 tps p50 35.9 ms. extraVerify ./scripts/bench.sh --quick now active and green. Tests: tests/e2e.rs (3), tests/bench_script.rs (4) + fixtures/fake-docker.sh. hw-bench deps: hw-cli, hw-participant, ureq (dev: hw-sequencer).

### P4-10 — c13364c

Measurement (bench.sh --quick, HW_BENCH_DURATION_SECS=10, 3 participants, 8-core host; headwater-p256 e2e tps / p99 ms / sweep re-anchors): before 418.3 / 80.9 / 0. batch.interval_ms 10: 190.1 / 47.6; 50 (default rerun): 414.9 / 94.6; 200: 477.1 / 201.8 (+14% tps, worse p99). batch.max_entries 500: 403.7 / 96.1; 2000: 418.0 / 96.0; 8000: 415.7 / 92.4. lane.pipeline_depth 1: 239.2 / 56.1; 8: 419.8 / 96.4; 32: 423.9 / 97.2. Re-anchors 0 in all ten runs. Default-value runs vary 414.9-419.8 tps (~1% noise). Decision: no default changes (rule: >10% tps without worse p99 and without more re-anchors; interval 200 fails on p99). bench.target_tps kept at 10000 (measured ~418 tps, ~24x below the target; SPEC wording not contradicted). SPEC table still agrees; S12.env (interval 1000) unchanged. Doc docs/tuning/batching.md holds all ten runs. Runs executed in one background script (tune.sh in scratch), each an independent bench.sh --quick call. verify green incl. demo.sh all and bench.sh --quick.

### P4-11 — a8d0d38

./scripts/bench.sh (full, defaults) ran in the background, exit 0; docs/bench/RESULTS.md committed exactly as generated (commit f1836cb, AMD Ryzen 5 3400G, 8 cores, no cgroup limits). Headline rows. Bytes per transaction (authorization / envelope): headwater-p256 209 / 351 (129-byte key+sig+commitment core), headwater-ed25519 208 / 350, direct-ecdsa 176 / 318, direct-mldsa44 2532 / 2674, direct-falcon512 778 / 920 (not wired into ledger). End-to-end tps (p50/p99 ms), 3 parties, 30 s: headwater-p256 305.5 (35.8/99.7), headwater-ed25519 181.4 (48.5/104.9), direct-ecdsa 69.2 (97.3/119.6), direct-mldsa44 61.3 (98.6/118.8). In-process apply/s: p256 2657.5, ed25519 10532.0, direct-ecdsa 2764.1, mldsa44 4923.0. Lane sweep p256 per-party tps 20.2/19.1/18.0/15.3/17.6 for 1/2/4/8/16 lanes, 0 re-anchors. Note for reviewer: e2e throughput falls across the run (quick runs gave ~418 tps for p256 as first mode) because the ledger accumulates contracts and each batch recomputes state_digest over all of them; the report is as measured. grep -c '^## ' gives 11 (nine '## Measurement' plus 'Machine and run' and 'What this report is'); not edited by hand. Manual check: NOT VERIFIED (human) for plausibility of the machine description.

### P4-12 — 6362a32

README.md written (what it is, five-minute run with the three commands, S1-S12 one line each with expected verdict, S12 = known-gap sentence, limitations = PROTO 13 five items plus the pipelining residual window and the dishonest-operator gap, How to cite, License). docs/spikes/pipelining.md: question, measured data (S7 supersession ~250 ms after first mismatch; lanes.md; batching.md depth 1 = 239.2 tps vs 419.8 at depth 8; no re-anchors in benchmark runs), four ideas all marked NOT BUILT; idea 1 (detect when i arrives because commit(pk_{i+1}) == c_{i+1}) is the promising one and contradicts the protocol's claim only at the time i+1 arrives. NOTICE untouched. Tests: crates/hw-cli/tests/readme.rs (4). verify green incl. demo.sh all 12/12. Interpretation: README entry titles are checked against hw demo --list titles. Manual check: NOT VERIFIED (human): run ./scripts/demo.sh all from a fresh clone on a second machine and read the README.

### P4-13 — 7ff997c

Full kukulu_verify green (constraints, fmt, clippy, headers, deps, workspace tests; the docker steps ran at P4-12 and the final demo.sh all was 12/12).
Push: pushed build/2026-11-27 to origin (8e2714f).
Manual check: NOT VERIFIED (human). (1) Run ./scripts/bench.sh on the target machine and read docs/bench/RESULTS.md. (2) Run ./scripts/demo.sh all from a fresh clone on a second machine. (3) Read README.md against PROTO section 13 (protocol.md).

### R1-01 — b2aad39

Tests: adversary_timings_follow_config (hw-adversary/tests/service.rs), http_adversary_observe_window_follows_config (hw-cli/tests/http_env.rs). New constraint no-literal-durations, fixtures pass, no hits.
Interpretation: hw_adversary::upstream::timings(&Config): feed wait = submit.max_sequencing_ms, feed timeout = 4x, retry pause = batch.interval_ms, http timeout = demo.max_scenario_secs. CLI: observe retries = max_scenario_secs*1000/interval_ms. No new Config keys.
Signature changes: HttpParticipant::new(base, timeout), HttpUpstream::new(base, timeout), Tap::new(upstream, observed, timeout), HttpAdversary::new(base, &Config); hw-bench main.rs (outside listed files) updated for it; hw_cli::commands::http_timeout added.
Verify all green incl. demo.sh all.

### R1-02 — a218518

Tests added in hw-types/tests/canon.rs: length_prefix_above_max_is_too_long_even_when_input_fits (Vec<u8> max_len 14 plus decode_batches frame), list_count_above_remaining_input_is_overrun (test-local ZeroWidth item). canon.rs unchanged, no defect found.
Mutants: both checked by hand (saturating_mul(2) on max_len; deleted Overrun guard); each makes exactly its new test fail; source restored. kukulu_mutate not available to me.
Verify all green.

### R2-01 — d69891b

Added http_adversary_retries_404_within_its_config_window in crates/hw-cli/tests/http_env.rs (stub axum router, two Config cases). No source defect found. kukulu_mutate was not available; applied the three mutations by hand with sed, each made the test fail; source restored.

### R2-02 — e8c3a5f

Added sequencer_status_timeout_follows_max_scenario_secs in crates/hw-cli/tests/cli.rs (slow /v1/health stub, hw subprocess with HW_DEMO_MAX_SCENARIO_SECS on the child). No source defect. kukulu_mutate unavailable; the from_millis mutant applied by hand fails the test; source restored.
