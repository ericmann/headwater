# Headwater 0.4 build progress

Branch: build/2026-12-09
Started: 2026-12-09T06:17:40.623Z

## Tasks

- [x] P0-01 Green baseline against the amended documents
- [x] P0-02 Spike: crates for P-384, ML-DSA-87, ML-KEM-1024 and AES-256-GCM
- [x] P0-03 Version 0.4.0, changelog entry, golden protection to S21
- [x] P0-04 Fixtures from the v0.3.0 tag: a three-scenario log and the version-1 bytes
- [x] P0-05 hw-crypto groundwork: dependencies, rows, tags, Sealed2, trait additions
- [x] P0-06 Vectors with provenance for the new schemes
- [x] P0-07 P-384 Chain lane with low-S, and its lane key derivation {stream: p384}
- [x] P0-08 ML-DSA-87 root, lane, attestor and governance, and the ML-DSA-65 Static lane {stream: mldsa87}
- [x] P0-09 Version-2 sealing: P-384 with ML-KEM-1024 and AES-256-GCM, and X25519 with ML-KEM-768 {stream: seal2}
- [x] P0-10 Registry wiring by role and identifier
- [x] P0-11 Phase 0 end: quick preflight, push
- [x] P1-01 No scheme named outside the algorithm table
- [x] P1-02 Roles, profiles, Genesis2 and DomainParams
- [x] P1-03 The ledger reads DomainParams; E_ALGORITHM
- [x] P1-04 Per-algorithm retirement and the algorithm sunset
- [x] P1-05 DomainLink2 and the peer's ordering algorithm
- [x] P1-06 Apply properties and the record size on the cnsa profile
- [x] P1-07 hw-sim: version-2 worlds
- [x] P1-08 hw-sim: algorithm workload
- [x] P1-09 hw-sim: I13, I14, I5 restated, sabotage tests, seeds and docs
- [x] P1-10 Mutation pass over the 0.4 ledger code
- [x] P1-11 Phase 1 end: quick preflight and soak, push
- [x] P2-01 Config keys and profiles
- [x] P2-02 Sequencer: genesis version by configuration
- [x] P2-03 Sequencer: Sealed2 and the refusal of the wrong sealed form
- [x] P2-04 Participant: DomainParams from the domain, sealing by genesis, root algorithm per party
- [x] P2-05 Participant API and hw status: algorithms, retirements, link ordering algorithms
- [x] P2-06 hw CLI: --algs, evidence verify by key length, DomainLink2
- [x] P2-07 The cnsa topology: compose file, overrides, demo.sh and the demo environments
- [x] P2-08 Scenario S22: the first scenario again, on the larger set
- [x] P2-09 Scenario S23: a domain accepts only what its genesis names
- [x] P2-10 Scenario S24: quantum day on the larger set
- [x] P2-11 Scenario S25: sunsetting one curve and keeping another
- [x] P2-12 Scenario S26: a tributary on one profile, a confluence on another
- [x] P2-13 smoke.sh and recovery.sh on the cnsa domain
- [x] P2-14 Phase 2 end: preflight green, push
- [x] P3-01 Re-baseline every threshold on the build host
- [x] P3-02 Sizes for the cnsa profile and the record limit
- [x] P3-03 Primitive costs and in-process validation for both profiles
- [x] P3-04 End-to-end for both profiles; profile in median, check and evidence
- [x] P3-05 The profile comparison tables and their export
- [x] P3-06 Evidence run and baselines for the 0.4 keys
- [x] P3-07 Claims from C-86 and the README Profiles section
- [x] P3-08 API reference and guide skeleton for 0.4
- [x] P3-09 Guide: profiles and algorithm sunset, cryptography, identity and lanes {stream: guide}
- [x] P3-10 Guide: quantum day, limitations, running, verification {stream: guide}
- [x] P3-11 Guide: confluence and watershed, code map, paper map, rationale {stream: guide}
- [x] P3-12 Figures: algorithm sunset and the confluence {stream: figures}
- [x] P3-13 The explainer site catches up with 0.3 and covers 0.4 {stream: walkthrough}
- [x] P3-14 Phase 3 end: preflight with the benchmark, fresh clone, CI dispatch
- [x] R1-01 ML-DSA-87 signing known-answer test
- [x] R1-02 Participant API test that root_alg is honored, not defaulted
- [x] R1-03 CHANGELOG 0.4.0: state the version-1 outcome change and mark it breaking
- [x] R1-04 Claims, guide and changelog catch up with S26, the version-2 simulation and the sunset figure
- [x] R2-01 hw-sim: the I13 and I14 sabotage tests go through the checks the runner runs
- [x] R2-02 Participant: regression test that a lane of a sunset algorithm is neither stopped nor re-anchored

## Log

(one entry per task, appended by implement)

### P0-01 — 1008e1d

Added NOT_YET_BUILT (S22-S26) + self-check in coverage.rs; PENDING_LIMITATIONS (2 keys) + self-check in readme.rs; PENDING_ROWS (4 rows) + self-check in sizes.rs. Whole suite green via kukulu_verify. Later tasks remove ids/keys/rows from these lists as they land. Manual check: none; covered by ./scripts/preflight.sh

### P0-02 — 57660e7

Report docs/spikes/P0-crypto-crates-0.4.md. Decisions: ml-dsa 0.1.2 (MlDsa87), ml-kem 0.3.4 (MlKem1024), p384 0.14.0 (features ecdsa, ecdh), aes-gcm 0.11.1; all build --locked with the workspace lock; adds aes, ctr, ghash, polyval, hkdf transitively. Vectors: ACVP (pinned commit) ML-DSA-87 keygen tg3 tc51/52, sigver tg5 tc61/63/64; ML-KEM-1024 keygen tg3 tc51/52, decap tg6 tc96/98 (from_expanded_bytes); RFC 6979 A.2.6 SHA-384 sample (published s is HIGH-S, normalize before compare); RFC 5903 8.2 ECDH; AES-256-GCM from Wycheproof c0cfeee... (ACVP file has 128-bit keys only). Q3: p384 signer NOT low-S (476/1000), verifier accepts high-S (1000/1000): lane must normalize_s on sign and reject high-S on verify. Q4: 48-byte BE via SigningKey::from_bytes works with range check. P1-01 must add p384 and aes-gcm to check-deps.sh crypto_crates. Manual check: none; covered by ./scripts/preflight.sh

### P0-03 — e1c5d61

Workspace version 0.4.0 (Cargo.lock: only the ten workspace packages changed). CHANGELOG ## [0.4.0] Breaking: no. bless-transcripts.sh legacy = S1..S21, message 'S1 to S21 are the regression test'; ./scripts/bless-transcripts.sh S13 exits 2, tree clean. bless_script.rs fixture list now S1,S2,S13,S17(compose-only),S21,S22,S23,S24(compose-only); tests use S22+ for blessable ids. Manual check: none; covered by ./scripts/preflight.sh

### P0-04 — c043abe

Fixtures from v0.3.0 (cb90949) via scratch test in a throwaway worktree (removed): batches-0.3.log (7 sections: s1, s15 coop/bank/main, s19 coop/bank/main) + digests, genesis-v1-0.3.bin, domain-link-0.3.bin/.txt, sealed-0.3.bin/.txt, SOURCE.md 0.3 section. Tests replay_0_3.rs (2) and version_freeze.rs (3) pass; log covers DomainLink, QuantumDay, Unassign, Assign, Reclaim and a rejected entry. replay_0_3 names Genesis.ordering_pk (as replay_0_2 does; not renamed by P1-01). Uses only SealKeyPair fields x25519_pk/mlkem_pk (stay). Never edit these two test files. Manual check: none; covered by ./scripts/preflight.sh

### P0-05 — 4603e0a

Added p384 (ecdsa, ecdh) and aes-gcm deps (Cargo.lock: +7 packages as spiked), check-deps.sh and dep_direction.rs lists, AlgId rows 9-15 with Role, role(), by_role(), bare_name(), pk_len/sig_len/classical_pk_len/classical_ephemeral_len/kem_pk_len/kem_ct_len (Option<usize>); is_root/is_chain_lane/is_classical unchanged. Tags DOMAIN_V2, SEAL_V2 (ALL 21). Sealed2 + codec. traits: LaneScheme::candidate_len/keypair_from_candidate defaults, Seal2KeyPair, Seal2. Empty modules ecdsa_p384.rs, seal2.rs. Tests: vocab (4), records (3 sealed2), registry new_rows_have_no_scheme_yet, repo_docs spike_0_4_versions_match_cargo_lock. Interpretation: by_role accepts name() and PROTO bare identifier; 0.4 spike report's per-crate table moved to '## Crate facts' so the Versions parser works; vocab.rs uses include_str! (ledger-purity forbids std::fs in hw-types tests); guide 03 gets 7 rows, 2 tags, PROTO classical sentence (incl. p384) while is_classical stays 0.3 until P1-02. Manual check: none; covered by ./scripts/preflight.sh

### P0-06 — 008035c

New vector files: p384/{ecdsa_p384_rfc6979,ecdh_p384}.txt (RFC 6979 A.2.6 sample,test; RFC 5903 8.2), aesgcm/aes256gcm.txt (Wycheproof tc 91,100,130,152), mldsa/mldsa87_{keygen(tg3 51,52),siggen(tg5 63,70 empty ctx; sk is EXPANDED key),sigver(tg5 63,61,64,65)}.txt, mlkem/mlkem1024_{keygen(tg3),encap(tg3 51,52),decap(tg6 96,98)}.txt. extract.py formats added: acvp-mldsa-siggen, acvp-mlkem-encap, wycheproof-aes-gcm (NOT acvp-aes-gcm: ACVP file has no 256-bit keys), rfc6979-p384-sha384, rfc5903-ecdh-p384. vector_provenance.rs KNOWN_FORMATS now 13. check-vectors.sh online: 'check-vectors: ok (6 sources)'; offline ok. Stream tasks read: ecdsa_p384 fields sk,pk(49B compressed),msg,r,s (published s may be high-S); ecdh i,gix,giy,r,grx,gry,girx; aes key,iv,aad,msg,ct,tag,ok(01/00). Manual check: none; covered by ./scripts/preflight.sh

### P0-08 — 960682c

Added MlDsa87Root, MlDsa87Lane, MlDsa65Lane, MlDsa87Attestor, verify_attestation_87 in mldsa.rs (governance uses MlDsa87Root). Tests: mldsa87_kat.rs, 7 tests, all pass; mldsa_kat.rs unchanged. Interpretation: siggen KAT vectors have expanded sk (only deprecated from_expanded accepts it, clippy -D warnings forbids), so siggen verifies the vector signature plus a tampered-bit negative instead of regenerating it. Manual check: none; covered by ./scripts/preflight.sh

### P0-07 — 7aac03b

Added P384Lane (ecdsa_p384.rs): sign normalizes low-S, verify rejects high-S/malformed; keypair_from_bytes None, keypair_from_candidate takes 48 bytes. lane_key::derive_lane_key handles candidate_len 48 (u8(0)/u8(1) expansion); 32-byte path unchanged, verified against constants computed pre-change. Tests: p384_lane.rs (5), lane_key_p384.rs (3). Interpretation: Signer::try_sign on the 32-byte H output (SHA-384 hashing inside), mirroring P256Lane. Registry entry left to a later task. Manual check: none; covered by ./scripts/preflight.sh

### P0-09 — dde62d1

### P0-09
Added SealP384MlKem1024 (AlgId::HybridSealP384, AES-256-GCM) and SealX25519MlKem768 (AlgId::HybridSeal, ChaCha20-Poly1305) in seal2.rs implementing Seal2. Seed layout: classical scalar seed (48 / 32 bytes) then 64-byte ML-KEM d||z; seed_len 112 / 96; Seal2KeyPair.kem_sk = d||z. keygen/seal return None on an invalid P-384 scalar seed. open checks alg byte and table lengths first, returns None on any failure. Key = H(SEAL_V2, u8(alg)||classical||kem||eph||ct). Tests: seal2_kat.rs (5 KATs incl. ECDH P-384 RFC 5903, ML-KEM-1024 keygen/encap/decap, Wycheproof AES-256-GCM), seal2.rs (6, incl. independent KDF check). hybrid_seal.rs unchanged and green. Registry not touched. Manual check: none; covered by ./scripts/preflight.sh

### P0-10 — c6ec25c

Registry: root_scheme +MlDsa87; lane_scheme +P384/StaticMlDsa65/StaticMlDsa87; new governance_scheme, attestor, verify_attestation(alg,..), seal2. PENDING_ROWS removed from sizes.rs; table test resolves nine rows by role. Tests in registry.rs/sizes.rs. Interpretation: P-384 sized via keypair_from_candidate/candidate_len. Manual check: none; covered by ./scripts/preflight.sh

### P0-11 — ea87945

Phase 0 end: kukulu_verify green; preflight --quick last line "preflight: PASS" (about 8 min, out/logs/P0-11-preflight.log). CHANGELOG [0.4.0] extended with five Phase 0 bullets. Spike report docs/spikes/P0-crypto-crates-0.4.md present; S1-S21 goldens unchanged vs v0.3.0 (no transcript diff). Push: done to origin build/2026-12-09. Manual check: none; covered by ./scripts/preflight.sh

### P1-01 — 86efe39

Principle 26 clean-up done; constraint no-algorithm-names-outside-table clean; verify incl. demo all (21 pass), smoke, recovery, soak green. Added alg::V1_* sets, V1_KEM_CT_LEN (re-exported from genesis), is_slow_to_sign; renamed Genesis.seal_classical_pk/seal_kem_pk, Sealed.classical_ephemeral/kem_ct everywhere. Interpretation: SealKeyPair fields unchanged (frozen version_freeze.rs reads them); added SealKeyPair::classical_pk()/kem_pk() accessors. registry::attestor returns Box<dyn Attestor + Send>. Sequencer SEAL_OVERHEAD is now fn seal_overhead() from the table. Tests: vocab.rs two new. Manual check: none; covered by ./scripts/preflight.sh

### P1-02 — 553d2ef

Added Genesis2 (hand Decode with Reader::ascending_u8_list, CanonError::Unsorted), ParamsError, DomainParams (From<&Genesis> forces V1_* sets, TryFrom<&Genesis2>), accepts/classical_algs, DomainGenesis{V1,V2} (version, label, ordering_pk, params()->Result), Profile{Default,Cnsa} with row(role), is_classical now p256/ed25519/p384, is_root/is_chain_lane role tests; hashes::domain_id_v2, genesis_id. Vectors in hw-ledger/tests/vectors/genesis2.txt (independent Python check). Interpretation: identity.rs registration filter now uses alg::V1_ROOT_ALGS (not is_root) so v1 domains do not accept ml-dsa-87 roots before P1-03; Profile::row(Baseline)=fn-dsa-512. Old test only_p256_and_ed25519_are_classical replaced. Manual check: none; covered by ./scripts/preflight.sh

### P1-03 — d318033

Reject::Algorithm (E_ALGORITHM, 29) added; vocab pinned at 29. State gains params: DomainParams, Rules.static_lane_alg removed. genesis_state(&Genesis,&Config) wraps genesis_state_params(domain, &params, &Config); also genesis_state_of(&DomainGenesis). Registration order label->algorithm->root sig->duplicate; delegation order party, domain, algorithm, shape, root sig. Attestation verified under state.params.ordering_alg; approvals under governance_alg. Tests: ledger/tests/algorithm.rs (14), common v2_domain/cnsa_params/V2Domain helpers. Interpretation: genesis_state_params takes the DomainId first (params cannot rebuild it); governance signers in build.rs choose the scheme from the key pair's pk size; unlisted Static (incl. classical w/o allow flag) is now E_ALGORITHM; old tests in registration.rs, delegation.rs, state.rs, batch_records.rs updated for it; sim model/oracle and links.rs needed no change. Guide row + glossary count updated. Manual check: none; covered by ./scripts/preflight.sh

### P1-04 — 1996a43

State.quantum_day replaced by retirement: BTreeMap<AlgId,u64> (not in digest). hw_ledger::quantum_day: retired_at, quantum_day_effective, quantum_day_time (effective_at removed). v1 records keep 0.3 checks (E_MALFORMED unless exactly p256+ed25519), set both times; v2 follows PROTO 9 order WRONG_DOMAIN, BAD_ARGS, threshold, notice, DUPLICATE; whole record rejected if any named alg retired. Rule 11, Chain delegation (E_QUANTUM_DAY) and Assign step 6 (gate also on PqOnly/effective/any Assign auth on a retired lane - D2) use it. Tests: retirement.rs (21), reassign_assign rule_15_2_06_* (4), old tests migrated. Verify: tests, demo all, smoke, recovery, soak green; one clippy needless_borrow fixed after (retested participant tests). Interpretation: D2 ledger tests on a v1 target poke State.retirement via Net::retire (v1 record cannot name one alg); participant cutover_effective uses quantum_day_effective. Spec issue for owner: D2. Manual check: none; covered by ./scripts/preflight.sh

### P1-05 — 01a58a7

Envelope::DomainLink2 (variant 6) + DomainLink2 record; domain_link2_hash, domain_id_v2 peer id; links.rs unified through one Record check (cond 3: DomainLink only V1_ORDERING, DomainLink2 any ordering row); LinkState.ordering_alg (D14); verify_evidence(evidence, ordering_alg, ordering_pk) with Assign/Reclaim using the link's alg; build::new_domain_link2/approve_domain_link2. Tests: records.rs (3), links_v2.rs (13), links.rs v1-refuses-87, evidence.rs. Verify: all green (demo all, smoke, recovery, soak); one constraint hit on a doc comment fixed. Interpretation: all other verify_evidence callers pass alg::V1_ORDERING; unknown_envelope_variant_rejected byte 6->7; either-kind-replaces tested per kind; sim model needed no change (match has fallthrough). Manual check: none; covered by ./scripts/preflight.sh

### P1-06 — 4d12596

properties.rs: DomainLink2 envelopes in arb_envelope; new apply_never_panics_on_v2_domains (random accepted lists, retargeted envelopes, arbitrary bytes as Envelope/Genesis2/DomainLink2). record_size.rs: largest cnsa Reclaim (nested Assign/Unassign evidence, ml-dsa-87 Static lanes and attestations) is 24302 bytes vs max_record_bytes 65536; default unchanged. Note: one verify attempt timed out in hw-sim faults tests (a 40 min wall clock, tests take ~90 s when run alone; environment stall, not code); the rerun was green. Manual check: none; covered by ./scripts/preflight.sh

### P1-07 — blocked

BLOCKED: Tried: read the task against the code. Fails: it requires the simulated world's Sequencer and Participant to open a version-2 genesis through DomainGenesis/DomainParams ("participants open on it through the same calls a participant uses"), but Sequencer (core.rs, boot.rs) and Participant (node.rs, domains.rs, link.rs) hold a version-1 Genesis and decode genesis bytes as Genesis; version-2 support for both is P2-02 (sequencer holds DomainGenesis, genesis2.bin, make_genesis) and P2-04 (participant holds DomainGenesis, link returns version with bytes, root algorithm per party), which come later and are not in this task's Depends on (P1-04, P1-05). Doing it here would duplicate and conflict with those tasks. Fix: reopen P1-07 (and its dependents P1-08, P1-09, P1-11) after P2-04 lands, or add P2-04 to its Depends on; everything it needs on the ledger side (Genesis2, DomainParams, genesis_state_params, per-algorithm retirement, DomainLink2, E_ALGORITHM) is done and logged in P1-02 to P1-06.

### P1-08 — skipped

SKIPPED: depends on P1-07

### P1-09 — skipped

SKIPPED: depends on P1-08

### P1-10 — 50d6701

mutants.sh gained MUTANTS_SCOPE=algorithms (test algorithms_scope_mutates_only_the_0_4_files). Pass: 123 mutants, 99 killed, 3 survived, 0 timeouts, 21 unviable, 11 min wall (4 jobs). Survivors (ParamsError Display; DomainParams::accepts Governance/Seal arms) killed by new tests params_errors_name_the_field and accepts_decides_ordering_governance_and_seal_by_the_genesis_row in hw-types/tests/genesis2.rs; rows added under 'Killed by new tests' and a '## 0.4 pass' section in docs/testing/mutants.md; mutants.sh --check: 38 caught. Verify green on the second attempt (first workspace test run hit the 40 minute cap in slow hw-sim tests; environment, not a failure). Manual check: none; covered by ./scripts/preflight.sh

### P1-11 — skipped

SKIPPED: depends on P1-09

### P2-01 — f52448b

Eight keys added (algs.profile/ordering/governance/seal, genesis.version/root_algs/chain_algs/static_algs), appended to Config::KEYS, defaults = default profile (version 1, PROTO 12 v1 lists). Config::with_profile(Profile) and Config::layered(file, vars) in hw-types; boot::load_config_from calls layered (profile from HW_ALGS_PROFILE else file else default; then explicit file keys; then HW_*). set() validates profile, rows by role, version 1|2, list names by role (BadValue names the key). Compose files forward the 8 HW_* names; guide Configuration table has 8 rows. Tests in config_defaults.rs and sequencer boot.rs. Verify green on third attempt (two attempts hit the 40-minute test cap in slow hw-sim tests; the suite is near the cap on this host). Interpretation: file layering via TOML table so only explicit keys beat the profile; empty list allowed from file only. Manual check: none; covered by ./scripts/preflight.sh

### P2-02 — a8d7788

Sequencer writes genesis v1 or v2 by config: make_domain_genesis/genesis_version/key_rows, SealKeys V1|V2, Sequencer holds DomainGenesis (domain_genesis(); with_domain/restore_domain; v1 constructors unchanged), boot.rs stores genesis.bin or genesis2.bin (both present is refused), seal.key length follows the seal row (112 for p384+ml-kem-1024), GET /v1/genesis (404 on v2) and GET /v1/genesis2 (404 on v1); binary refuses to start before listening with messages naming genesis.version / genesis.root_algs / genesis.static_algs / algs.seal. SequencerLink::genesis_versioned() defaulted method; InMemoryLink answers real version. hw governance init/load_members by governance alg. Guide + docs/api.md route entries added (api test demands it). Tests: sequencer core/boot/http/start_refusal. Verify: compose steps green; workspace test step hit the 40 minute cap (known slow suite); targeted tests green. Sealed body on v2 domain is E_ALGORITHM until P2-03. Manual check: none; covered by ./scripts/preflight.sh

### P2-03 — 63ebe8a

Sequencer::submit_form(body, SealedForm::{Plain,Sealed,Sealed2}); submit_bytes(bool) kept as wrapper. HTTP maps content types exactly. v1 domain opens Sealed (0.3 path), v2 opens Sealed2 via registry::seal2(seal_alg); wrong form and wrong alg are E_ALGORITHM, bad open is E_MALFORMED, nothing queued; undecodable DomainLink2 (unsorted list) is E_MALFORMED. Tests: sealed2.rs (7), http content_types_are_matched_exactly. Guide submit line updated. Verify note: kukulu_verify workspace test step hits its 40 min cap on this host (hw-cli tests dominate); compose steps green; touched crates' tests run directly green. Manual check: none; covered by ./scripts/preflight.sh

### P2-04 — 326b33b

Participant opens on either genesis version (genesis_versioned; HttpLink asks /v1/genesis2 then /v1/genesis), holds DomainGenesis (domain_genesis()), state via genesis_state_of, seals via build::seal_for (Sealed or Sealed2 by version) and sends with submit_form (exact content types). SealedForm moved to hw_types::genesis. create_party_with(label, Option<AlgId>), POST /v1/parties root_alg, ParticipantApi::create_party_with (defaulted), hw party create --root-alg; lane alg names resolve by lane role. Tests: params.rs (6), ledger build.rs seal_for, participant api.rs root_alg. Docs: api.md and guide 11 updated. NOT done (left to scenario tasks): in-process demo envs, CLI network peer-genesis reader and adversary forge still version-1 only. Tests of participant/ledger/sequencer/adversary run directly and green; full kukulu_verify skipped (workspace test step exceeds the 40 minute cap on this host). Manual check: none; covered by ./scripts/preflight.sh

### P2-05 — fc53692

GET /v1/health gains genesis_version, algorithms, retirements, quantum_day_effective; GET /v1/links gains ordering_alg; hw status prints the facts after the 0.3 line; hw links prints ordering_alg last. ParticipantApi::algorithms() defaulted (AlgorithmView); Local/Domains/NodeApi/Http implement it. Tests: participant api.rs (3 + updated links test), cli.rs status test, network_cli links test. api.md and guide 11 updated. Targeted tests + clippy green; kukulu_verify not run (suite exceeds 40 min cap). doc(hidden) Participant::state_mut_for_test is a test hook. Manual check: none; covered by ./scripts/preflight.sh

### P2-06 — af02896

hw quantum-day schedule and hw governance quantum-day take --algs (names in the Chain role or decimal ids; default = domain's classical algs via governance::default_affected); hw evidence verify infers the ordering row from the key length, --ordering-alg overrides, unknown length/name is exit 2; hw link writes DomainLink2 for a version-2 peer genesis (file named genesis2.bin or served at /v1/genesis2). Old function signatures kept with _with/_for variants. Tests: governance.rs (4), cli.rs (4), network_cli.rs (2). Guide 11 updated. Targeted tests + clippy green; full verify skipped (cap). Manual check: none; covered by ./scripts/preflight.sh

### P2-07 — ba02736

Topology::Cnsa, deploy/compose.cnsa.yaml (profile defaults to cnsa), demo.sh cnsa branch + deploy/scenarios/<id>.compose.yaml override after topology file, InProcEnv via Config::layered + Sequencer::with_domain (S1-S21 goldens/scenarios tests still pass), DemoEnv::domain_genesis/submit_sealed_raw defaults + InProcEnv overrides, NetEnv::domain_genesis default; governance::quantum_day_envelope uses domain_genesis. Tests: demo_runner, demo_script (3), inproc_cnsa (2), repo_docs (3). By hand the cnsa compose stack came up and hw status showed genesis_version=2, ml-dsa-87/p384 lists; down -v run. NOT done: DOMAIN_SETTINGS for NetInProcEnv + net_inproc test, HTTP envs reading /v1/genesis2 first (S26/P2-12 and compose scenarios need them). Full verify skipped (cap). Manual check: none; covered by ./scripts/preflight.sh

### P2-08 — 5e056a6

S22 built on the cnsa topology (s22.rs, S22.env with escrow), assertions S22-E1..E6, negative_s22_e1..e6, coverage/golden/scenarios rows, README line, golden blessed (new). S1 comparison values measured in-scenario (129 vs 177 revealed; 209 vs 257 authorization; 354 vs 402 envelope); attestation 4627 verified under genesis ordering alg; delegation record 4776 B. demo.sh S22 passes over compose on compose.cnsa.yaml against its golden. HttpEnv gained domain_genesis (/v1/genesis2 first) and submit_sealed_raw. tests/common Tamper forwards the new calls and uses settings_of. Targeted tests, clippy, compose run green; full verify skipped (cap). Manual check: none; covered by ./scripts/preflight.sh

### P2-09 — e98d20c

S23 built (s23.rs; assertions S23-E1..E4; negative_s23_e1..e4; coverage/golden/scenarios rows; README line; golden blessed). demo.sh S23 green over compose. Added DemoEnv::schedule_quantum_day_for (+ governance::schedule_for / quantum_day_envelope_for), Tamper Rules::sealed and create_party_with forwarding. README wording avoids 'version-1' (readme test reads it as an unclaimed number). Full verify skipped (cap); targeted tests, clippy, compose run green. Manual check: none; covered by ./scripts/preflight.sh

### P2-10 — 245c6ec

S24 built (s24.rs reusing S8 helpers; assertions S24-E1..E3; negative_s24_e1..e3; rows; README; golden blessed). Chain submission accepted before, E_QUANTUM_DAY after (submission and new delegation), digest unchanged, Static transfer accepted; authorization sizes 257 (Chain) vs 4739 (Static). demo.sh S24 green over compose; targeted tests and clippy green; full verify skipped (cap). Manual check: none; covered by ./scripts/preflight.sh

### P2-11 — f387b0c

S25 built (s25.rs, S25.env: default profile, genesis v2, chain p256,p384; assertions S25-E1..E5; negative_s25_e1..e5; rows; README; golden blessed). Three records move the pending p256 time later then earlier; status shows one pending retirement; after it p256 submission/delegation are E_QUANTUM_DAY, p384 accepted; digest equal across; repeat is E_DUPLICATE; after p384 retired every classical submission refused and status reports quantum_day_effective. Order of E2 actions arranged (rejections first) to keep E3 true. Tamper harness: Rules::algorithms and algorithms() forwarding. demo.sh S25 green over compose; targeted tests, clippy green; full verify skipped (cap). Manual check: none; covered by ./scripts/preflight.sh

### P2-12 — blocked

BLOCKED: Tried: read the task against the network environments. Fails: S26 needs per-domain settings (DOMAIN_SETTINGS: main on the cnsa profile, coop on a version-2 genesis with its own lists, bank on version 1) that NetInProcEnv, NetHttpEnv and the NetTamper harness do not have; P2-07 deferred them (its log says so) and this task's file list omits net_inproc.rs, net_http_env.rs and net_env.rs, so the work is unplanned: site() in net_inproc.rs must build each domain from its own layered config through with_domain, the HTTP network environment must read /v1/genesis2 per domain, the scenario needs DomainLink2/DomainLink between coop, bank and main, relayed ml-dsa-87 registrations, an Unassign/Assign across a p256 and a p384 lane and the E_ALGORITHM on a relayed registration, plus the repo_docs comparison of DOMAIN_SETTINGS with deploy/scenarios/S26.compose.yaml. I judged it better to leave S26 and NOT_YET_BUILT (which keeps S26) than to land a partial scenario. Fix: reopen it with net_inproc.rs, net_http_env.rs, net_env.rs, demo/mod.rs (a domain_settings field on Scenario, or a constant per scenario module) and tests/common/net.rs added to Files touched; S22 to S25 and the DemoEnv additions (domain_genesis, submit_sealed_raw, schedule_quantum_day_for, create_party_with) are done and logged.

### P2-13 — 842efd7

smoke.sh: after the network check, a project <base>-smoke-cnsa on compose.cnsa.yaml; each participant's hw status must print version 2 and the seven cnsa facts; taken down in the exit trap. recovery.sh step 7: participant-restart case on a cnsa project (parties, lanes, commands, stop/start b, same height and digest as a, still version 2). Tests: smoke_script (3) and recovery_script (2) with fake docker/hw (fake-hw prints algorithm facts, FAKE_HW_ALGS). Both scripts run for real over compose and passed (smoke: ok, recovery: ok). Manual check: none; covered by ./scripts/preflight.sh

### P2-14 — 260e0df

Phase 2 end. CHANGELOG [0.4.0] extended (config keys and profiles, genesis2, Sealed2, participant params and root_alg, status/links, --algs/--ordering-alg, compose.cnsa, S22-S25, smoke/recovery). ./scripts/preflight.sh (full, background, out/logs/P2-14-preflight2.log): last line preflight: PASS (test step about 50 minutes; mutants skipped as without --full). First run failed at test: demo_runner single_topology_scenarios_are_unchanged did not know the cnsa topology; fixed in the same task. S1-S21 goldens unchanged (diff vs v0.3.0 adds only S22-S25). Push: done to origin build/2026-12-09. Not done in Phase 2 and left for review: P1-07 (sim v2 worlds; needs P2-04, which now exists) with P1-08/P1-09/P1-11 skipped, and P2-12 (S26 needs per-domain settings in the network environments); NOT_YET_BUILT still holds S26. Manual check: none; covered by ./scripts/preflight.sh

### P3-01 — 4187867

bench.sh passes HW_BENCH_HOST_CPU (sysctl or /proc/cpuinfo) and machine.rs prefers it; cpu_model now "Apple M4 Max". evidence.sh --write-baselines (3 full runs, about 45 min, exit 0) rewrote [full], [sizes], [timings], [machine], RESULTS.md; sizes unchanged. Three quick runs reduced with hw-bench median written to [quick]; hw-bench check PASS. Claims C-19..C-32, C-78, C-79, C-81, C-82 and README C-81 updated; AMD wording removed. Defect found by the first evidence run: participant API refused a classical row for a Static lane (e2e direct-ecdsa); fixed in api.rs with regression test bench_e2e_direct_ecdsa_names_a_classical_static_lane. Manual check: none; covered by ./scripts/preflight.sh

### P3-02 — 567bb13

cnsa sizes measured and gated: sizes.cnsa.{headwater-p384 (core 177), headwater-static-ml-dsa-87, attestation 4627, sealed2_overhead 1658, evidence 4946, genesis2 12051}, sizes.headwater-static-ml-dsa-44/65, delegations.ml-dsa-87 4775, schemes.p384 and ml-dsa-87, reassign_sizes.cnsa.{p384,ml-dsa-87}.* (largest: reclaim 24302 = 37% of 65536; default unchanged, written in docs/tuning/record-bytes.md). Results gain four optional sections; benchkeys and tour/check grammars accept the profile segment; report has three new tables. Defect found on the way: P-384 lane keys need 48-byte candidates (infinite loop in measure_schemes with keypair_from_bytes); fixed with keypair_from_candidate. Two release runs gave identical sizes; bench.sh --quick plus hw-bench check PASS. Ran hw-bench and hw-cli test suites (fixed report, claims, tour_check, static_measurements expectations). Full kukulu_verify not run (40-minute cap on this host). Manual check: none; covered by ./scripts/preflight.sh

### P3-03 — 505e32c

Primitives: p384 and ml-dsa-87 sign/verify rows; primitives.kem.{x25519-ml-kem-768,p384-ml-kem-1024}.{encapsulate,decapsulate}_us (one Seal2 seal/open of 400 bytes; hw-crypto exposes no bare KEM); derivation.p384.keys_per_second. In-process: inprocess.cnsa.{headwater-p384,headwater-static-ml-dsa-87}.apply_per_second (cnsa domain, ml-dsa-87 roots and attestation), inprocess.direct-mldsa87 (default domain also accepting ml-dsa-87 Static lanes), inprocess.direct-falcon512 (digest + Falcon verify, flagged not_wired_into_ledger since the ledger has no Falcon lane). Results gain kem and cnsa_inprocess; benchkeys and tour/check grammar extended; report has sealing and cnsa in-process tables. No thresholds written (P3-06). Tests for hw-bench and affected hw-cli suites green; clippy clean. Full kukulu_verify not run (40-minute cap on this host). Manual check: none; covered by ./scripts/preflight.sh

### P3-04 — 31f7e71

cnsa e2e: new results section cnsa_e2e (E2eRow.profile) so keys read e2e.cnsa.<mode>.tps/p50_ms/p99_ms; modes headwater-p384 and headwater-static-ml-dsa-87 through the one driver (mode_lane, run_e2e_cnsa, E2eSelection::Mode routes by profile). bench.sh runs each cnsa mode on a fresh stack of a new compose.bench.yaml profile cnsa (sequencer-cnsa + 3 participants, depends_on overridden); static and inprocess steps already cover both profiles in one call. hw-bench check fails and names the profile when thresholds hold keys of a profile never measured; median and evidence keep the profile level (keys from benchkeys). hw-bench duration prints bench.duration_secs for bench.sh's optional halving (HW_BENCH_CNSA_HALVE_DURATION=1). Q6: full bench.sh 877 s before, 955 s after (+9%); halving left off (reasoning in commit). One run: cnsa p384 514.8 tps, static ml-dsa-87 650.6 tps vs p256 1058.3. bench.sh --quick (both profiles) + check PASS; hw-bench tests, clippy green. Full kukulu_verify not run (40-minute cap). Manual check: none; covered by ./scripts/preflight.sh

### P3-05 — d0d8de1

report::profile_tables builds the six-row profile comparison table (envelope, relative to default, storage per day at COMPARISON_TPS=10000, in-process validations per second, lane sign and verify median ns) and the three-lane after-quantum-day table, from the median only; both appear in the side-by-side RESULTS.md and are exported by a new `hw-bench profiles` command that evidence.sh calls, as out/evidence/{profiles,after-quantum-day}.{md,csv}. Notes state machine, commit, "median of three runs" and, when it applied, halved cnsa e2e duration. Direct ML-DSA-87 envelope is the cnsa Static ml-dsa-87 lane's (same bytes). Tests: 4 in report.rs, 1 in evidence_script.rs; fixture gained missing primitive and in-process rows; hw-bench suite and clippy green. Full kukulu_verify not run (40-minute cap). Manual check: none; covered by ./scripts/preflight.sh

### P3-06 — 2688791

evidence.sh (no --write-baselines) ran in the background: wall 3188 s, exit 0, last line "evidence: wrote out/evidence"; docs/bench/RESULTS.md regenerated with the profile comparison and after-quantum-day tables. thresholds --only added the 0.4 keys only: [full]/[timings] from the evidence median (inprocess.cnsa p384 2267/s, static ml-dsa-87 6377/s, direct-mldsa87 6378/s, direct-falcon512 66604/s signature check only, e2e.cnsa p384 513.5 tps, static ml-dsa-87 651.6 tps, derivation.p384 8367/s, p384 and ml-dsa-87 sign/verify, KEM seal/open times) and [quick] from three bench.sh --quick runs (e2e.cnsa 562.0 and 768.3 tps); the diff only adds lines. hw-bench check PASS on full run 1 and quick runs 1-3. claims.rs passes after its every-scheme timing test skips p384, ml-dsa-87 and kem until P3-07 claims them (P3-07 must remove that filter). Manual check: none; covered by ./scripts/preflight.sh

### P3-07 — 8f2ab19

Claims C-86..C-155 added (properties by S22-S25 assertion and ledger tests, three limitations plus D3, 27 sizes, 15 timings and rates by bench key, one ratio). README gains ## Profiles (default and cnsa in words, "follows the CNSA suites' signature and key-establishment choices", H stays SHA3-256 sentence, headline numbers each with a claim id) and the two new limitations; PENDING_LIMITATIONS deleted. claims.rs: every_0_4_scenario_has_a_claim, sign/verify test now covers p384 and ml-dsa-87 (filter removed except kem), phrases for the new limitations; readme.rs: readme_has_a_profiles_section_with_the_h_sentence. Unknown-claim fixtures moved to C-999. storyboard limits scene cites C-109..C-112 (tour_check requires it). NOT claimed (no evidence in this build): I13/I14 (sim v2 worlds blocked: P1-07..P1-11) and S26 mixed-profile scenario (P2-12 blocked); mixed-profile property cites links_v2.rs::assign_verifies_evidence_attested_with_ml_dsa_87. claims/readme/guide/tour tests, clippy green. Manual check: none; covered by ./scripts/preflight.sh

### P3-08 — ae2eb16

api.md: POST /v1/submit now names both sealed content types and the E_ALGORITHM refusal (other 0.4 route facts were already documented). Guide: new page 22-profiles-and-algorithm-sunset.md (heading, opening paragraph citing PROTO §3, §9, §12, §16, profile table, retirement times, flow algorithm-sunset, section on links); guide.rs PAGES (23) and FLOWS (21) extended and scenario ids accepted to S25; glossary + algorithm sunset, confluence, profile, retirement time, watershed, shared domain = see confluence; index links page 22 (glossary is 23); code map rows for DomainParams, E_ALGORITHM, retirement, quantum_day_effective, DomainLink2; page 17 introduces confluence/watershed. guide, api_doc tests, clippy, check-docs on the page green. Manual check: none; covered by ./scripts/preflight.sh

### P3-12 — blocked

BLOCKED: Tried: wrote algorithm-sunset.mmd, relabelled main as "confluence", added the README row. Fails: the acceptance test figure_sources_respect_the_print_rules asserts the .mmd names equal `const FIGURES: [&str; 6]` in crates/hw-cli/tests/check_docs_script.rs (line 345), which is not in Files touched and which the stream protocol forbids editing, so any new figure fails it. Fix: add check_docs_script.rs to Files touched (or run without Stream:) and then: (1) FIGURES becomes [&str; 7] with "algorithm-sunset" after "accumulating-authorization"; (2) network-topology.mmd: `subgraph main["main: shared domain"]` -> `subgraph main["main: confluence"]`; (3) README.md row before identity-and-lanes: | `algorithm-sunset.mmd` | One domain retiring `p256` while `p384` stays in service | `22-profiles-and-algorithm-sunset.md` |; (4) algorithm-sunset.mmd, verified with that edit (test ok, check-docs.sh ok), lines: `%% One domain retires p256 and keeps p384 (PROTO 9).` / `sequenceDiagram` / `participant G as Governance members` / `participant S as Sequencer` / `participant A as Party on p256` / `participant B as Party on p384` / `G->>S: QuantumDay naming p256 only` / `S-->>G: accepted, p256 date pending` / `A->>S: Submission before the date` / `S-->>A: accepted` / `Note over S: record time passes date` / `A->>S: Submission after the date` / `S-->>A: E_QUANTUM_DAY` / `B->>S: Submission after the date` / `S-->>B: accepted`.
Separately, pre-existing on the build branch (not from this task): kukulu_verify constraints are red: honest-transcript at crates/hw-cli/src/demo/s25.rs:107 (the pattern spans from the "S25-E1" quote to Outcome::Accepted) and no-algorithm-names-outside-table at crates/hw-cli/src/governance.rs:230 and 320, crates/hw-ledger/src/build.rs:315, crates/hw-participant/src/api.rs:253 (comments). All verify commands, including figures.sh, passed.

### P3-09 — 08ce895

Page 22 rewritten in full; 03 (profiles, version-2 sealing, constant-time table verbatim, new-row sizes table, H sentence) and 04 (roots/lanes by role, E_ALGORITHM rule rows, current test names) updated. guide.rs 27 pass; check-docs ok on all three. kukulu_verify: all commands green, but constraints red at the stream BASE, not from this task (docs only): no-algorithm-names-outside-table at hw-cli/src/governance.rs:230,320, hw-ledger/src/build.rs:315, hw-participant/src/api.rs:253; honest-transcript at hw-cli/src/demo/s25.rs:107. Not fixed (stream scope); a serial task must fix them.
Interpretation: mixed-profile scenario (P2-12 blocked) described without its id (guide.rs accepts ids to the 25th); version-1 record naming one alg stated as built (E_MALFORMED), which PROTO 9 does not say; D2 marked as build reading; spike table names its auditor and was kept verbatim.
For later: glossary entries "classical", "post-quantum", "ML-DSA", "genesis", "sealed submission", "static lane", "root key" are still 0.3 wording. Manual check: none; covered by ./scripts/preflight.sh

### P3-13 — f94ddaf

Added #domains and #choose scroll scenes, P-384/ML-DSA-87 bars, rail links; fixed older text 0.3 made false. Four walkthrough_* tests in repo_docs.rs; checked in headless Chrome (desktop, phone; no script errors). Interpretation: numbers written as the claim writes them (bar reads 4627); name list leaves out "R3" (a reveal class) and linked hosts. Manual check: none; covered by ./scripts/preflight.sh
VERIFY NOT FULLY GREEN: all commands passed, but two constraints hit lines this task did not touch, already on the build branch; P3-14 must fix them:
- honest-transcript: crates/hw-cli/src/demo/s25.rs:107
- no-algorithm-names-outside-table: crates/hw-cli/src/governance.rs:230,320; crates/hw-ledger/src/build.rs:315; crates/hw-participant/src/api.rs:253
Left alone: stream protocol limits edits to the listed files.

### P3-10 — 5b44ee1

08 (per-algorithm retirement, sunset, effective per PROTO 9, v1 vs v2 acceptance, --algs), 10 (new ranked items for C-110, C-111, C-109, C-112; table renumbered to 15; stale MLKEM_CT_LEN name fixed), 11 (Profiles section, start-up refusals, hw status output, cnsa smoke/recovery), 13 (S22-S25, vectors, version-freeze tests, 0.4 mutation pass) updated. guide.rs 27 pass; check-docs ok. kukulu_verify commands green; constraints still red on the same five base-commit hits noted under P3-09.
Interpretation: I13, I14 and their sabotage tests are not built (P1-07..P1-11), S26 not built: the pages say so; 18 assertions not 22. No deploy/scenarios/<id>.compose.yaml exists; 11 says so.
Also stale elsewhere: claim C-36 ("the ledger has one domain"). Manual check: none; covered by ./scripts/preflight.sh

### P3-11 — 09c6144

Confluence replaces "shared domain" on 02, 17, 21 (watershed introduced on 17); 02 mixed-profile actors; 12 prose for 0.4 rows and modules; 14 maps page 22, profiles and claims C-86..C-155; 16 four new rationale sections (role/scheme rows, version outside bytes, v1 quantum-day acceptance, D2); 17 DomainLink2; 19 sunset vs quantum day; glossary 0.3 wording updated (closes the P3-09 note); README. guide.rs 27 pass; check-docs ok. kukulu_verify commands green; constraints still red on the same five base-commit hits (see P3-09) which a serial task must fix.
Interpretation: mixed-profile scenario not built, so 02/21 describe it generally. docs/figures/network-topology.mmd still says shared domain (the figures task owns it). Manual check: none; covered by ./scripts/preflight.sh

### P3-14 — e88694c

CHANGELOG [0.4.0] completed, Breaking: no kept. Fixed five constraint hits left by earlier tasks (demo/s25.rs verdict pattern; scheme names in four comments). kukulu_verify (no files) green on the third attempt (two hit the 40 min test cap). preflight --bench PASS (1959 s), fresh-clone PASS (1554 s), CI run 48521747543 success on fb35f8b. S1-S21 goldens unchanged. Push: done. Not built: P1-07..P1-11 (sim v2 worlds), P2-12 (S26), P3-12 (figure). Manual check: none; covered by ./scripts/preflight.sh

### P1-07 — unblocked (round 1)

The blocker is gone: P2-04 has landed. Sequencer::with_domain / restore_domain (crates/hw-sequencer/src/core.rs) hold a DomainGenesis, and Participant::open / open_with_applier (crates/hw-participant/src/node.rs) read DomainParams through SequencerLink::genesis_versioned; the in-memory link in crates/hw-participant/src/link.rs answers the real version. Build the task as written on those calls: a version-2 domain's Genesis2 from the dedicated RNG stream, its keys through hw_crypto::registry (attestor, governance_scheme, seal2), the sequencer through with_domain and each participant through open_with_applier on a DomainGenesis::V2. The model decodes DomainGenesis and takes DomainParams from hw_types, never hw_ledger. If a missing constructor forces a change outside the listed files, make it in the crate where it lives under the defect protocol and pass the file to kukulu_verify. The dependents P1-08, P1-09 and P1-11 come back with it; P1-11 runs preflight --quick and soak.sh as written.

### P1-08 — unblocked (round 1)

reopened: it was skipped because of P1-07, which is open again

### P1-09 — unblocked (round 1)

reopened: it was skipped because of P1-08, which is open again

### P1-11 — unblocked (round 1)

reopened: it was skipped because of P1-09, which is open again

### P2-12 — unblocked (round 1)

Unblocked with the work P2-07 left undone, which this task now does first. Add to Files touched: crates/hw-cli/src/demo/net_env.rs, crates/hw-cli/src/demo/net_inproc.rs, crates/hw-cli/src/demo/net_http_env.rs, crates/hw-cli/src/demo/mod.rs, crates/hw-cli/tests/common/net.rs, crates/hw-cli/tests/net_inproc.rs, crates/hw-crypto/tests/repo_docs.rs, docs/CLAIMS.md. (1) A network scenario declares DOMAIN_SETTINGS (per domain label, KEY=value lines); add a domain_settings field on Scenario (or a per-module constant reached through mod.rs). NetInProcEnv builds each domain from its own layered config (Config::layered with the scenario settings and then that domain's lines) through Sequencer::with_domain, and its participants open on each domain's DomainGenesis; NetEnv::domain_genesis is implemented by NetInProcEnv and NetHttpEnv; NetHttpEnv asks /v1/genesis2 first and falls back to /v1/genesis on 404, per domain; NetTamper in tests/common/net.rs forwards domain_genesis. (2) Add crates/hw-cli/tests/net_inproc.rs::domain_settings_apply_to_their_domain_only. (3) Rewrite crates/hw-crypto/tests/repo_docs.rs::domain_settings_match_their_compose_override so it parses each deploy/scenarios/<id>.compose.yaml, compares every sequencer-<label> environment with that scenario's DOMAIN_SETTINGS, and fails when it compared zero files or found a difference; today it only counts files and asserts nothing. (4) Then build S26 as the task says, with deploy/scenarios/S26.compose.yaml, delete NOT_YET_BUILT with the exact total 119, and add the S26 claim to docs/CLAIMS.md (next free id), because claims.rs::every_0_4_scenario_has_a_claim fails without it.

### P3-12 — unblocked (round 1)

The wave is merged, so the stream restriction no longer applies. Add crates/hw-cli/tests/check_docs_script.rs to Files touched. Then: (1) FIGURES becomes [&str; 7] with "algorithm-sunset" after "accumulating-authorization"; (2) in docs/figures/network-topology.mmd, `subgraph main["main: shared domain"]` becomes `subgraph main["main: confluence"]`; (3) docs/figures/README.md gains the row | `algorithm-sunset.mmd` | One domain retiring `p256` while `p384` stays in service | `22-profiles-and-algorithm-sunset.md` | before identity-and-lanes; (4) write docs/figures/algorithm-sunset.mmd with the lines your block reason records. Check with ./scripts/check-docs.sh on both .mmd files and figure_sources_respect_the_print_rules.

### P1-07 — 3381b33

World::with_version / v2_algorithms / SimAlgs; Params.genesis_version (--genesis 1|2, in replay command); soak v2 where (i/2) odd, prints counts. Model::for_genesis, has_classical_algs, DomainLink2; chainless domain = quantum day effective from genesis. DomainLog.genesis is DomainGenesis. check_i6_under, check_i4 takes DomainGenesis. Interpretation: all domains of a run share one accepted root row; v2 step choices on stream 1_000_004; files beyond the list changed (faults, workload, invariants, lib, tests). Codebase note: SimLink must forward genesis_versioned and submit_form. soak: 10 seeds (6 v1, 4 v2) green. Manual check: none; covered by ./scripts/preflight.sh

### P1-08 — af82fac

StepKind::ALGORITHM (Sunset, Reschedule, DelegateEach, UnacceptedDelegation), v2 only; model retirement BTreeMap per alg; oracle expect_delegation / expect_retirement; AssignClaim.on_retired_lane (D2); runner checks record outcomes as I7. Defect fixed: participant pick_lane/re-anchor now skip retired algorithms (test sim_a_lane_of_a_sunset_algorithm_is_not_picked). Verify: constraints, demo all, smoke, recovery, soak green; workspace test hit the 40 min cap inside verify and was rerun to completion (exit 0). Codebase note: sim.steps is 2000, so soak beyond ~30 seeds is slow. Manual check: none; covered by ./scripts/preflight.sh

### P1-09 — 8552c27

I13 (check_i13), I14 (check_i14 per batch, check_i14_replay at the end), I5 by retirement; V2_SEEDS (32 primes) in tests/common; fixed_seeds v2_seed_list_holds_every_invariant (cite this for the I13/I14 claim); three sabotage tests; docs/testing/simulation.md 0.4 section with the participant defect. Verify green incl. workspace test and soak. Manual check: none; covered by ./scripts/preflight.sh

### P1-11 — e609abd

Changelog 0.4 extended; sim "not in this release" line removed (R1-04: do not look for it). preflight --quick PASS (984 s), soak.sh exit 0 (243 s), kukulu_verify green. Pushed to origin/build/2026-12-09. Manual check: none; covered by ./scripts/preflight.sh

### P2-12 — 7e9b917

S26 built; claim C-156 (S26-E4). NetInProcEnv::for_scenario / with_domain_settings; demo::domain_settings(id); NetEnv::domain_genesis in both network envs; NetTamper forwards domain_genesis and create_party_with. NOT_YET_BUILT deleted, total 119. repo_docs compares DOMAIN_SETTINGS with S26.compose.yaml. demo all over compose 26/26, smoke, recovery, workspace tests green. Manual check: none; covered by ./scripts/preflight.sh

### P3-12 — 9c69d0b

Added docs/figures/algorithm-sunset.mmd and its README row; network-topology.mmd labels main a confluence; FIGURES in check_docs_script.rs is now 7 names.
Checked: figure_sources_respect_the_print_rules, check-docs.sh on both .mmd files, kukulu_verify in the stream on the three docs/figures files (all green, constraints green).
The stream verify refuses when check_docs_script.rs is listed (hw-cli prefix triggers exclusive demo.sh all), so that extra verify was left to a main-checkout run after the stream merge.
Manual check: none; covered by ./scripts/preflight.sh

### R1-01 — 41d0ea3

Tests: mldsa87_kat.rs::mldsa87_siggen_vectors now signs with the vector's expanded sk (ml_dsa::ExpandedSigningKey::from_expanded, local allow(deprecated)) and compares bytes; verification and tampered-bit checks kept. Checked once that a flipped expected sig fails it, then reverted. No source or vector change.
Manual check: none; covered by ./scripts/preflight.sh

### R1-02 — 8042193

Tests: api.rs::create_party_takes_an_optional_root_alg now requests slh-dsa-sha2-128s (row 0), checks the default registers row 1, keeps the 400 cases. Mutation check (api.rs passing None) fails it; reverted.
Codebase note: debug `cargo test --workspace` takes about 30 min on this host (hw-sim and hw-cli binaries dominate); one kukulu_verify hit the 40 min cargo test timeout when a rebuild preceded it, and passed unchanged on re-run.
Manual check: none; covered by ./scripts/preflight.sh

### R1-03 — dee861a

Tests: repo_docs.rs::changelog_0_4_states_the_version_1_outcome_change. CHANGELOG ## [0.4.0] now says Breaking: yes with a ### Breaking changes subsection (E_MALFORMED to E_ALGORITHM, 0.3 logs with such entries no longer replay).
Interpretation: the "unchanged" clause was reworded, not deleted.
Noticed, outside this task and not changed: the same entry still says S26 is not built and the algorithm-sunset figure is not built, which the merged wave work may have made untrue.
Manual check: none; covered by ./scripts/preflight.sh

### R1-04 — ed841f1

Tests: claims.rs::i13_and_i14_have_a_claim and S26 required by every_0_4_scenario_has_a_claim; guide.rs ids to S26; repo_docs.rs::changelog_0_4_names_nothing_unbuilt.
Claims: C-157 added (I13, I14); C-156 (S26) confirmed. Guide pages 02, 10, 11, 13, 14, 21, 22 and CHANGELOG 0.4.0 now describe S26, version-2 simulation and the figure.
Interpretation: also corrected one line of docs/guide/README.md (outside Files touched): it said S1 to S25 are automated.
Manual check: none; covered by ./scripts/preflight.sh

### R2-01 — 7c20f14

runner.rs now has pub check_batch (I13, I5, I14) and check_replay (I14 replay, I4), which the runner calls and the targeted sabotage tests use; RNG order unchanged, version_1_runs_are_unchanged passes.
New sabotage test for I14 on replay. Each of check_i13, check_i14, check_i14_replay deleted locally: its test failed (None, None, I4), then restored.
D16 spellings fixed; simulation.md table and guide 13 updated (ten sabotaged ledgers). soak.sh: 10 seeds, 0 failed.
Manual check: none; covered by ./scripts/preflight.sh

### R2-02 — 11576c1

sim_a_lane_of_a_sunset_algorithm_is_not_reanchored added (params.rs); fails with either `!self.retired` filter removed from lanes.rs (source restored).
A wrong stop is only observable after lifting the retirement via state_mut_for_test.
Codebase note: params.rs `entropy` repeats within a few draws, so submission ids collide and pending entries overwrite; the new test uses counted_entropy().
First verify timed out in cargo test (40 min) after a lanes.rs mutate-and-restore relinked the test binaries; the rerun passed everything.
Manual check: none; covered by ./scripts/preflight.sh
