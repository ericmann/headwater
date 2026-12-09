# Headwater 0.3 build plan

Derived from docs/SPEC.md v0.3 on 2026-12-07. SPEC.md wins over this file.

## Decisions

- Phases → the five SPEC 8 defines, in order, unmerged. Two pieces move earlier than SPEC 8 lists them, because a Phase 1 task needs them: the seven config keys (P1-01, SPEC 8 lists them in Phase 2; `sim.domains` is read by the Phase 1 simulation), and the participant's shared keystore with registration relay (P1-07; the multi-domain simulation needs one root on several domains).
- The main branch is red at plan time. `docs/protocol.md` and `docs/scenarios.md` were amended before the flight, so `coverage.rs` (S13 to S21 unregistered), `guide.rs` (PROTO §14 to §16 uncited and absent from the code map), `readme.rs` (PROTO §13 now lists eight items) and `tour_build.rs` (§13 no longer says "cross-domain") fail; on this macOS host `static_measurements.rs::machine_description_has_every_field` fails because `hw-bench` reads `/proc`. P0-01 makes the suite green before anything else, because every task's verify runs `cargo test --workspace`.
- Interim lists, each with a self-check: `NOT_YET_BUILT` in `crates/hw-cli/tests/coverage.rs` (scenario ids not yet registered; each scenario task removes its id, P2-19 deletes the list) and `PENDING_GUIDE_SECTIONS` in `crates/hw-cli/tests/guide.rs` (PROTO §14 to §16; P4-01 deletes it). A self-check test fails when an entry no longer needs to be there, so neither list can hide a regression.
- Question 1 (protocol readings), recorded so the summary can list them: (a) §14.2's five acceptance conditions are numbered 1 to 5 in sentence order for test names (`link_rule_<n>_…`). (b) §6.1 rule 12 for the three reassignment commands uses the moved contract: `Unassign` the stored contract, `Assign` the `contract` field, `Reclaim` the `outbound` entry its evidence names; when none can be found rule 12 passes and interpretation reports. (c) The "authorizations of the source submission" of §15.2 step 6 are those of the `Submission` inside `evidence.entry.envelope`. (d) §15.3 step 3 computes `reassignment_id` with S = the inner (unassign) evidence header's domain, T = the outer evidence header's domain, the inner `Assign`'s `contract.id` and `t_u` = the inner evidence entry's record time. (e) `DomainLink.active` is encoded as one byte, 0 or 1; any other byte is a decode error. (f) "`peer_genesis.ordering_alg` is ML-DSA-65" means algorithm id 5 (`ordering`, PROTO §3 row 6), the id the sequencer writes into genesis. Each keeps §15.4's argument true.
- Question 2 (`demo.sh` in-process mode) → it has none. SPEC 7's extra line for the ledger crates is dropped; the in-process scenario tests already run under `cargo test`.
- Question 3 (network genesis) → default: each sequencer generates its genesis and governance keys on first start; the demo runner fetches a peer's genesis over `GET /v1/genesis`.
- Question 4 (registration relay) → `hw register --domain <d> --relay <file>`; the hosting participant exports the file with `hw party registration --party <id> --out <file>` (route `GET /v1/parties/{id}/registration`); any participant relays it (`POST /v1/registrations`). The participant stores each registration envelope it signs in its keystore, so a relay sends the same bytes and the root signs once.
- Question 5 (`Assign` of an unknown template) → `E_UNKNOWN_TEMPLATE`, checked after §15.2 step 2 and before step 3; it decides nothing. Test `assign_unknown_template_is_rejected`.
- Question 6 (runner limits) → as 0.2: shorten only through `HW_*` keys in the workflow environment, never by removing a step; network scenarios keep the default batch interval.
- Question 7 (Mermaid to PDF) → decided in P4-14 by trying `mmdc -o <name>.pdf` in the pinned image; fallbacks exactly as SPEC 9 question 7, recorded in the commit and in `docs/figures/README.md`.
- Question 8 (no upstream compiler) → as SPEC 9 question 8; P4-10 records what could not be exercised.
- Question 9 (several e2e causes) → as SPEC.
- Routes → SPEC 6.2 writes `GET /domains` and so on; every participant route is under `/v1/`, so the new routes are `GET /v1/domains`, `GET /v1/links`, `GET /v1/reassignments`, `POST /v1/reassign`, `POST /v1/reclaim`, plus the two relay routes above.
- Participant structure → `Keystore` becomes a cheap clonable handle shared by every node of one process (roots, lane seeds, stored registrations, root-signature counts); `Participant` stays a single-domain node; `hw_participant::domains::Domains` holds one `Participant` per followed domain keyed by `DomainId`, with labels. Data directory: `<data>/keystore/`, `<data>/<domain id hex>/batches.log`, `<data>/reassign.journal`; a single-domain participant whose `<data>/batches.log` exists keeps using `<data>` as its domain directory (0.2 layout, no migration).
- Orchestrator → `hw_participant::reassign` with a journal of canonical frames, states `Started`, `Unassigned`, `Assigned`, `Refused`, `Reclaimed`, `Failed(code)`; submissions that fail on the link or are not sequenced by their `max_sequencing_time` are retried (an assign twice is safe by §15.2 step 3). `HW_DEBUG_REASSIGN_PAUSE=1` makes the process exit with status 75 after a reassignment it started reaches `Unassigned` and before the assign is sent; resumed entries never pause. The network compose file gives participants `restart: on-failure`, which is how S17's "restart participant a" happens: the demo container cannot run Docker.
- Network scenarios → `Scenario` gains a `topology` (`single`, `network`, `compose-only`) and `run` becomes an enum over `DemoEnv` and the new `NetEnv`; `hw demo --list` prints the topology as a third column, which `demo.sh` and `bless-transcripts.sh` read. In-process runs skip compose-only scenarios with a printed note. Network negative controls live in `crates/hw-cli/tests/negative_controls_net.rs` behind `NetTamper` (`crates/hw-cli/tests/common/net.rs`).
- S17 (compose only) → its checks are a pure function over recorded observations; the scenario writes `S17.observations.json` beside its transcript. Its negative controls tamper a committed copy of observations from a compose run (`crates/hw-cli/tests/fixtures/S17.observations.json`); its coverage is checked against the golden `docs/transcripts/S17.txt`, which is blessed from a compose run with `bless-transcripts.sh --from`.
- `bless-transcripts.sh` → `[--allow-legacy] [--from <dir>] [--root <dir>] [<id>...]`; with no ids it blesses every registered id after S12 that runs in process; S1 to S12 are refused without the flag, and no task passes it (constraint `no-allow-legacy-flag`).
- Vocabulary drift → the guide and API tests already demand that every code, tag, config key, route and `hw` subcommand appears in the guide (and every route in `docs/api.md`). So the task that adds one adds the mention in the same task (vocabulary protocol in CLAUDE.md); the Phase 3 and Phase 4 tasks then write the prose. SPEC 8 puts `docs/api.md` in Phase 3; P3-10 reviews it whole.
- Simulation → its multi-domain participants are one `Participant` per (node, domain) sharing that node's `Keystore` (constructor `Participant::open_with_applier`, added to the `applier-hook-only-in-sim` rule), not `Domains`. Each simulated domain's clock starts a year after the previous one, so any code that compares two domains' record times breaks a seed. The fault "participant crash between unassign and assign" restarts every node of the participant from disk between the simulation's own unassign and assign and then re-presents the assign; the orchestrator's own resume is tested by P2-03, P2-04, S17 and `recovery.sh`. `hw-sim soak` alternates seeds between one domain and `sim.domains` domains, so `soak.sh` needs no change.
- Benchmarks → `hw-bench thresholds` gains `--only <prefix>` so a re-baseline rewrites only the keys under a prefix; e2e `[quick]` keys are re-baselined in P0-09 (whose own verify needs them), `[full]` in P0-10, and the new 0.3 keys in P3-08. Existing keys are never rewritten as a side effect. Reassignment latency is measured with the benchmark's wall clock, never by subtracting record times of two domains (SPEC 3.21).
- `CHANGELOG.md` → `## [0.3.0]` with `Breaking: yes` and a `### Breaking changes` subsection naming the participant data layout and API domain dimension; the 0.2 test that forbids that heading becomes "only under a `Breaking: yes` entry". Phase-end tasks extend `## [0.3.0]`.
- This host → macOS on Apple silicon with Docker Desktop and GNU coreutils first on `PATH`; the 0.2 baselines came from a Linux x86 machine. P0-01 gives `hw-bench`'s machine description a `sysctl` fallback; if `hw-bench check` then fails on throughput with no code change, P0-01 re-baselines `[quick]` and `[machine]` from three quick runs and records before and after.
- Network naming → domains `coop`, `bank`, `main`; network map `HW_NETWORK` = `label=url,…` (the format of `participant.domains`); governance keys per domain under `<HW_GOVERNANCE_DIR>/<label>/`. Guide lifelines added in P4-01: `Party M`, `Party CU`, `Party BK`, `Party K`, `Sequencer coop`, `Sequencer bank`, `Sequencer main`, `Coop governance`, `Bank governance`, `Main governance`. New guide pages `17-domains-and-links.md`, `18-reassignment.md`, `19-quantum-day-across-domains.md`, `20-accumulating-authorization.md`, `21-running-the-network.md`; new flow ids `link-establishment`, `reassignment`, `reassignment-refused-reclaim`, `cross-domain-settlement`, `accumulating-authorization-round`.
- `hw governance quantum-day --domains` is a new subcommand beside 0.2's `hw quantum-day schedule`, which stays.
- `preflight.sh` → one new row, `figures` after `docs` (SPEC 7 says "two rows" and names one).
- Streams → one wave in Phase 4: the guide pages (stream `guide`) beside the Daml-LF spike (stream `daml-spike`). Everything else is serial: it touches a crate, `scripts/` or `deploy/` and so triggers an exclusive compose run, or depends on the task before it.
- The spike reader is its own Cargo project with an empty `[workspace]` table; it generates its protobuf code at build time with `prost` and a pure-Rust protobuf compiler (`protox`) so no `protoc` is needed, unless the spike finds a reason not to.
- No file name, claim id, config key, DAR or Daml package added in this flight contains the working name.
- 2026-12-08: maxRounds set to 6 (was 3) by the operator through kukulu_flight_options.

## Conventions

- Commit title `<ID>: <title>`; body Goal / Tests / Interpretation / Measurement / Manual check, as in CLAUDE.md. Every task writes `Manual check: none; covered by ./scripts/preflight.sh`, except P4-12, which writes `Manual check: owner reads docs/spikes/daml-lf.md`.
- Task protocols are in CLAUDE.md under `## Task protocols`; tasks name the ones they follow.
- "SPEC n" is `docs/SPEC.md` section n; "0.2 SPEC" and "0.2 SUMMARY" are under `docs/flights/headwater-0-2/`; "PROTO §n" is `docs/protocol.md`; "S<n>" is a scenario in `docs/scenarios.md`.
- Every task is bound by every line of CLAUDE.md `## Constraints`; tasks repeat only the ones most likely to bite.
- Test names given are required to exist; an implementer may add more.
- A task touching `deploy/`, `scripts/`, `crates/hw-sequencer/`, `crates/hw-participant/`, `crates/hw-cli/` or `crates/hw-adversary/` triggers `./scripts/demo.sh all` (and for the first three also `smoke.sh` and `recovery.sh`) through `kukulu_verify`; `crates/hw-bench/` triggers the quick bench and its check; `crates/hw-sim/` triggers `soak.sh`. That is expected and not repeated per task.
- Every task that adds an `Expect:` assertion, route, subcommand, code, tag or config key follows the vocabulary protocol in CLAUDE.md.

## Phase 0 — Housekeeping and the independent pieces

### P0-01: Green baseline against the amended documents and this host

**Goal:** Make `cargo test --workspace --locked` pass at the start of the flight, against the owner's amended `docs/protocol.md` and `docs/scenarios.md` and on this macOS host.
**Files touched:** `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/guide.rs`, `crates/hw-cli/tests/readme.rs`, `crates/hw-cli/tests/tour_build.rs`, `README.md`, `crates/hw-bench/src/machine.rs`, `crates/hw-bench/tests/static_measurements.rs`, `docs/bench/thresholds.toml` (only if the rule below says so).
**Design constraints:** SPEC 1, SPEC 3.15 (a check that cannot run fails), SPEC 9 question 1. Five failures exist at plan time; fix each where it lives and weaken nothing. (1) `coverage.rs`: add `const NOT_YET_BUILT: &[&str] = &["S13", "S14", "S15", "S16", "S17", "S18", "S19", "S20", "S21"];`. `every_expect_line_has_an_assertion_in_order` checks every `## S<n>:` scenario of `docs/scenarios.md` not in the list; drop the hard-coded 12 and 44 and assert instead that the checked total is at least 44. `every_assertion_holds_in_a_passing_structured_transcript` iterates the registered scenarios. `every_assertion_has_a_negative_control` looks for `fn negative_s<n>_e<k>(` in every `crates/hw-cli/tests/negative_controls*.rs` (network controls will live in a second file) and fails if it reads no file. New test `not_yet_built_is_exactly_the_unregistered_scenarios`: every listed id has a `## S<n>:` heading and is not registered, and every heading's id that is not registered is listed. (2) `guide.rs`: add `const PENDING_GUIDE_SECTIONS: &[&str]` holding every PROTO heading number of §14, §15 and §16 (`14`, `14.1` … `16`, read the exact set from `protocol_numbers()`); `every_protocol_heading_is_cited` and `code_map_names_a_real_file_and_function_for_every_protocol_heading` skip those; new test `pending_guide_sections_are_still_uncited` asserts each listed number is a protocol heading, is cited by no page and has no code-map row. (3) `readme.rs`: `LIMITATIONS` becomes the eight items of the new PROTO §13 list, each key exactly as `protocol_section_13_items()` parses it, each with a README phrase; `readme_limitation_table_covers_protocol_section_13_exactly` asserts eight. Rewrite the README `## Limitations` list to state the eight (remove "No cross-domain reassignment: there is one domain"; say "a single ordering operator per domain"); keep the two scenario-derived bullets. Rename `readme_lists_all_twelve_scenarios` to `readme_lists_every_registered_scenario` (every registered id has a `- **S<n>: …**` line carrying its title; S12's known-gap verdict still present). (4) `tour_build.rs`: the `limits` scene's file show must contain a phrase still in PROTO §13 (`fault tolerance`) instead of `cross-domain`; do not edit the storyboard here (P3-09 does). (5) `machine.rs`: when `/proc/cpuinfo` or `/proc/meminfo` is absent, read `sysctl -n machdep.cpu.brand_string`, `hw.memsize` (and keep cores from `available_parallelism`); no literal tunable. Then, because this task touches `crates/hw-bench/`, verify runs `./scripts/bench.sh --quick` and `hw-bench check`; if `check` fails on a throughput key with no code change to the measured path, the committed `[quick]` baselines describe another machine: run `./scripts/bench.sh --quick` three times, reduce with `hw-bench median`, rewrite `[quick]` and `[machine]` with `hw-bench thresholds` (sizes must still match exactly; a size failure is a defect, not a re-baseline), and put the old and new numbers in the commit's `Measurement:` section. Docker Desktop must be running for the compose verifies.
**Acceptance tests:** `crates/hw-cli/tests/coverage.rs`: `every_expect_line_has_an_assertion_in_order`, `every_assertion_holds_in_a_passing_structured_transcript`, `every_assertion_has_a_negative_control`, `not_yet_built_is_exactly_the_unregistered_scenarios`. `crates/hw-cli/tests/guide.rs`: `every_protocol_heading_is_cited`, `code_map_names_a_real_file_and_function_for_every_protocol_heading`, `pending_guide_sections_are_still_uncited`. `crates/hw-cli/tests/readme.rs`: `readme_limitation_table_covers_protocol_section_13_exactly`, `readme_states_every_protocol_section_13_limitation`, `readme_lists_every_registered_scenario`. `crates/hw-cli/tests/tour_build.rs`: `shows_carry_the_actual_transcript_lines`. `crates/hw-bench/tests/static_measurements.rs`: `machine_description_has_every_field`. The whole workspace suite passes.
**Out of scope:** `docs/protocol.md`, `docs/scenarios.md`, `docs/SPEC.md`; any guide page; any scenario code; S1 to S12 goldens; the storyboard.
**Verification:** `kukulu_verify` with the files above (it runs the demo and the quick bench). Then `cargo test --workspace --locked` in the foreground with `--no-fail-fast` shows no failure.
**Depends on:** none

### P0-02: Workspace version 0.3.0 and the 0.3.0 changelog entry

**Goal:** Set the workspace version to `0.3.0` and open `## [0.3.0]` in `CHANGELOG.md` with `Breaking: yes`.
**Files touched:** `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `crates/hw-crypto/tests/repo_docs.rs`.
**Design constraints:** SPEC 6.9, SPEC 8 Phase 0. Change only `[workspace.package] version`; refresh `Cargo.lock` with one `cargo check --workspace` (no `--locked`) and confirm only the ten workspace packages changed. Add `## [0.3.0]` above `## [0.2.0]` with one line `Breaking: yes`, a first bullet ("Protocol flight: domains, links and reassignment (PROTO §14 to §16); 0.1 records and rules unchanged byte for byte"), and a `### Breaking changes` subsection with two bullets: the participant data directory gains one subdirectory per domain (a 0.2 directory is still read), and the participant API and `hw` gain a domain dimension (`?domain=`, `--domain`). Replace `changelog_has_no_breaking_changes_heading` with `breaking_changes_heading_only_under_a_breaking_yes_entry`. Fix any test that hard-codes `0.2.0` as the current version.
**Acceptance tests:** `crates/hw-crypto/tests/repo_docs.rs`: `changelog_newest_entry_is_the_workspace_version`, `changelog_entries_each_carry_one_breaking_line`, `breaking_changes_heading_only_under_a_breaking_yes_entry`.
**Out of scope:** README; any dependency change.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** none

### P0-03: bless-transcripts.sh takes ids, copies from a run, and refuses legacy ids

**Goal:** Let `bless-transcripts.sh` bless named scenarios, copy a compose run's normalised transcripts, and refuse S1 to S12 unless given `--allow-legacy`.
**Files touched:** `scripts/bless-transcripts.sh`, `crates/hw-cli/tests/bless_script.rs`.
**Design constraints:** SPEC 3.23, SPEC 7 (exit contracts). Follow the script protocol and the golden protocol in CLAUDE.md. Usage: `./scripts/bless-transcripts.sh [--allow-legacy] [--from <dir>] [--root <dir>] [<id>...]`; the 0.2 positional root becomes `--root`. Legacy ids are S1 to S12, compared case-insensitively. Naming a legacy id without `--allow-legacy` exits 2 with `bless-transcripts: refusing legacy id <id> (S1 to S12 are the regression test)`. Without ids: list the registered ids with `cargo run --locked -q -p hw-cli --bin hw -- demo --list` and bless every id that is not legacy and whose third tab-separated field is not `compose-only` (the field may be absent before P2-08; absent means in process); with `--allow-legacy` legacy ids are included too. Without `--from`: run `hw demo <ids> --in-process --transcripts <tmp>` and copy `<id>.norm.txt` to `<root>/docs/transcripts/<id>.txt`. With `--from <dir>`: ids are required (else exit 2), nothing is run, and each `<dir>/<id>.norm.txt` is copied. Exit 1 when the run fails or a named id produced no normalised transcript; print the diff of each changed golden and a final count line. The constraint `no-allow-legacy-flag` allows the flag only in this script and this test.
**Acceptance tests:** `crates/hw-cli/tests/bless_script.rs` (fake `cargo` first on `PATH`, a fixture root): `refuses_a_legacy_id_without_the_flag`, `allow_legacy_blesses_a_legacy_id`, `without_ids_blesses_only_ids_after_s12`, `without_ids_skips_compose_only_ids`, `from_copies_named_ids_from_a_directory`, `from_without_ids_is_a_usage_error`, `fails_when_a_named_id_produced_no_transcript`, `fails_when_the_demo_run_fails`, `writes_one_golden_per_scenario_under_the_given_root`, `script_starts_with_strict_mode`.
**Out of scope:** Any golden file; `demo.sh`.
**Verification:** `kukulu_verify` with the files above. `./scripts/bless-transcripts.sh S1` exits 2 and changes nothing (`git status` clean).
**Depends on:** none

### P0-04: Fixtures from the v0.2.0 tag: a batch log and the 0.1 variant bytes

**Goal:** Commit a batch log, its genesis and its final digest produced by `v0.2.0`, and the canonical bytes of one value of every 0.1 `Command` and `Envelope` variant, with the two tests that pin them.
**Files touched:** `crates/hw-ledger/tests/fixtures/batches-0.2.log`, `crates/hw-ledger/tests/fixtures/genesis-0.2.bin`, `crates/hw-ledger/tests/fixtures/batches-0.2.digest`, `crates/hw-ledger/tests/fixtures/SOURCE.md`, `crates/hw-ledger/tests/replay_0_2.rs`, `crates/hw-types/tests/fixtures/variants-0.2.txt`, `crates/hw-types/tests/appended_variants.rs`.
**Design constraints:** SPEC 2 (0.2 log replays to the same digests), SPEC 5 "Committed data files", SPEC 6.1 (appended variants, 0.2 log replay), SPEC 3 principle 2 (ledger purity: these tests read fixtures with `include_bytes!`/`include_str!`, never `std::fs`). Produce the fixtures in a throwaway worktree of the tag (`git worktree add <tmp> v0.2.0`; remove it afterwards): there, a scratch test (never committed) builds `hw_cli::demo::inproc::InProcEnv` with `parse_settings(DEFAULT_SETTINGS)`, runs the `run` functions of S1, S5 and S10 in that order on the one environment with throwaway transcripts (their verdicts do not matter), then writes `hw_types::batch::encode_batches(&env.batches(1))` (the batch-log framing) and `to_bytes(&env.genesis())`, and prints the last header's `state_digest` as hex. A second scratch test there constructs the variant values and prints `name = hex` lines. The values are fixed (no randomness): `Command::Create` and `Command::Exercise`, and `Envelope::PartyRegistration`, `Delegation` (one `Chain`, one `Static`), `Revocation`, `Submission` (with one `Authorization`), `QuantumDay` (one approval), all fields filled with small fixed byte patterns. Copy the value constructors verbatim into `appended_variants.rs`, which compares `to_bytes` of each with `variants-0.2.txt` and decodes each back. `replay_0_2.rs` decodes the genesis (`from_bytes`), builds `genesis_state(&genesis, &Config::default())`, decodes the log with `decode_batches(…, u32::MAX)`, runs `verify_and_replay` on every batch with the previous header and the genesis ordering key, and asserts the final `state_digest` equals `batches-0.2.digest` and the last header's digest; it also asserts the log holds at least one `PartyRegistration`, `Delegation`, `Submission` and `QuantumDay` entry and at least one rejected entry. `SOURCE.md` records the tag's commit hash, the date, and what the scratch code did.
**Acceptance tests:** `crates/hw-ledger/tests/replay_0_2.rs`: `batches_0_2_log_replays_to_its_committed_digest`, `batches_0_2_log_covers_every_0_1_envelope_kind`. `crates/hw-types/tests/appended_variants.rs`: `every_0_1_variant_encodes_to_its_v0_2_0_bytes`, `every_0_1_variant_decodes_from_its_v0_2_0_bytes`.
**Out of scope:** Any source change; the new variants (P0-05).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** none

### P0-05: Types for domains and reassignment

**Goal:** Add the three tags, the three rejection codes, `ReassignmentId`, the `Unassign`, `Assign` and `Reclaim` commands, the `DomainLink` envelope and the three new hashes, appended so every 0.1 encoding is unchanged.
**Files touched:** `crates/hw-types/src/tags.rs`, `crates/hw-types/src/reject.rs`, `crates/hw-types/src/ids.rs`, `crates/hw-types/src/records.rs`, `crates/hw-types/tests/vocab.rs`, `crates/hw-types/tests/records.rs`, `crates/hw-ledger/src/hashes.rs`, `crates/hw-ledger/src/apply.rs`, `crates/hw-ledger/tests/reassign_vectors.rs`, `crates/hw-ledger/tests/vectors/reassign.txt`, `crates/hw-contracts/src/interpreter.rs`, `crates/hw-participant/src/node.rs`, `crates/hw-sim/src/model.rs`, `crates/hw-sim/src/runner.rs`, `docs/guide/03-cryptography.md`, `docs/guide/05-submissions.md`, and any other file holding an exhaustive `match` the compiler reports.
**Design constraints:** PROTO §1, §2, §5, §6.3, §14.2, §15; SPEC 4 (hw-types row), SPEC 6.1 (28 codes; known-answer vectors; appended variants), SPEC 2 (0.1 encodings byte for byte). Tags `DOMAIN_LINK = "hw/domain-link/v1"`, `CONTRACT = "hw/contract/v1"`, `REASSIGN_ID = "hw/reassign-id/v1"`, appended to `tags::ALL` (19). `Reject` gains `UnknownDomain`, `NotReassignable`, `BadEvidence` after `Malformed` (indexes 26 to 28; `Malformed` stays 25, so a 0.2 log's outcome bytes keep their meaning). `ids.rs`: `ReassignmentId` (32 bytes). `Command` variants 2 `Unassign { contract_id: ContractId, target: DomainId, contract_digest: [u8; 32] }`, 3 `Assign { contract: Contract, evidence: Evidence }`, 4 `Reclaim { evidence: Evidence }`; `Envelope` variant 5 `DomainLink(DomainLink)`. Every decoder names each index explicitly (no `_ =>` arm standing for a known variant) and rejects unknown ones. `DomainLink { domain: DomainId, peer_genesis: Genesis, inbound: Inbound, active: bool, nonce: [u8; 16], approvals: Vec<Approval> }` with `Inbound { Any = 0, PqOnly = 1 }`; `active` is one byte 0 or 1 (Decisions (e)). `DomainLink::signing_preimage(&self, peer_id: &DomainId)` is `domain || peer_id || u8(inbound) || u8(active) || nonce` (hw-types cannot hash). `hashes.rs`: `contract_digest(&Contract) -> [u8; 32]` = `H("hw/contract/v1", canonical Contract)`; `reassignment_id(s, t, contract_id, t_u) -> ReassignmentId` = `H("hw/reassign-id/v1", S || T || contract_id || u64(t_u))`; `domain_link_hash(&DomainLink)` over the preimage with `peer_id = domain_id(&peer_genesis)`. Interim behaviour until Phase 1: `apply` answers a `DomainLink` with `E_MALFORMED`; `hw_contracts::interpret` and `command_scope` answer the three new commands with `Err(Reject::Malformed)`; the participant's batch index and the simulation's model and runner ignore or predict the same. Update `vocab.rs` (28 codes, strings, indexes; 19 tags) here and nowhere else. Known answers: `reassign_vectors.rs` holds a second implementation written from PROTO §1, §2 and §15 by hand (explicit big-endian and length-prefixed byte assembly, then `hw_crypto::hash::h`, whose own known-answer test is in `hw-crypto`), never calling `hw_types::canon` or the functions under test; it computes three fixed inputs per hash, the committed `vectors/reassign.txt` (`name = hex`) holds its output, and the test asserts both implementations equal the file. Vocabulary protocol: the three codes go into the rejection-code table of `05-submissions.md` and the three tags into the tag table of `03-cryptography.md`, each with a one-line meaning from PROTO.
**Acceptance tests:** `crates/hw-types/tests/vocab.rs`: the code-count, string, index and tag tests updated to 28 and 19. `crates/hw-types/tests/records.rs`: `new_command_variants_round_trip`, `domain_link_round_trips`, `envelope_variant_6_is_rejected`, `command_variant_5_is_rejected`, `domain_link_active_byte_above_1_is_rejected`, `domain_link_signing_preimage_layout`. `crates/hw-types/tests/appended_variants.rs` passes unchanged. `crates/hw-ledger/tests/reassign_vectors.rs`: `contract_digest_known_answers`, `reassignment_id_known_answers`, `domain_link_hash_known_answers`. `crates/hw-ledger/tests/replay_0_2.rs` passes unchanged.
**Out of scope:** Link and reassignment rules (Phase 1); any route or command.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P0-04

### P0-06: Proposal.Renew

**Goal:** Add the `Renew` choice to `Proposal` with a rule-named test for each of its two conditions.
**Files touched:** `crates/hw-contracts/src/proposal.rs`, `crates/hw-contracts/tests/proposal.rs`.
**Design constraints:** PROTO §10 (`Proposal` row, accumulating authorization paragraph), SPEC 6.4. Choice argument `RenewArg { member: PartyId, expires_at: u64 }` in canonical order; controller `member`; consuming; `member` must be in `members` (`E_CHOICE_FAILED`, as `parse` does for the other choices); requires record time `>=` the current `expires_at` and the new `expires_at` `>` record time, each else `E_CHOICE_FAILED`; recreates the proposal with `approvals` empty and the new `expires_at`, everything else unchanged. Pure crate: no clock; the record time comes from `Ctx::record_time`.
**Acceptance tests:** `crates/hw-contracts/tests/proposal.rs`: `rule_10_renew_requires_the_proposal_to_have_lapsed`, `rule_10_renew_requires_a_later_expiry`, `renew_recreates_with_empty_approvals_and_the_new_expiry`, `renew_by_a_non_member_fails`, `approvals_before_a_renew_no_longer_count`.
**Out of scope:** A CLI command for renew; the simulation (P1-11).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** none

### P0-07: Scenario S20: accumulating authorization and a lapsed proposal

**Goal:** Automate S20 on the 0.1 topology with its assertions, negative controls and golden.
**Files touched:** `crates/hw-cli/src/demo/s20.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/tests/scenarios.rs`, `crates/hw-cli/tests/negative_controls.rs`, `crates/hw-cli/tests/common/mod.rs`, `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/golden.rs`, `docs/transcripts/S20.txt`, `README.md`.
**Design constraints:** `docs/scenarios.md` S20 (seven `Expect:` lines, ids `S20-E1` to `S20-E7`), SPEC 6.4, 6.5. Follow the scenario protocol, the golden protocol and the vocabulary protocol in CLAUDE.md. Build the `Treasury` as S10 does (T, A, B, C, threshold 2). The short expiry is a named constant in `s20.rs` citing S20; waiting past it uses `env.wait_ms` and a throwaway submission so record time moves. E1: after each step the proposal's contract id (`measured_id`, kind `contract`) and its approvals count are printed, every id differs and each earlier id is no longer active. E2: the evidence bundle of B's approval verifies with `hw_ledger::evidence::verify_evidence` and only the genesis ordering key. E3: `Execute` after `expires_at` is `E_CHOICE_FAILED`. E4: `Renew` with an `expires_at` not later than record time is `E_CHOICE_FAILED`, then with a later one `Accepted`, and the recreated proposal's approvals are empty. E5: A's `Execute` is `E_CHOICE_FAILED`. E6: A approves, C approves, C executes, all `Accepted`, and `Iou { issuer: T, owner: C, amount: 50 }` exists. E7: every submission after the `Treasury` create carried exactly one authorization (read from the batch feed) and T's lane `uses` is 1; print both. Outcomes are read back from the ledger. Remove `S20` from `NOT_YET_BUILT`; add S20's row (count 0 unless proved otherwise) to `golden.rs`; add the README line `- **S20: <title>**`; bless the golden with `./scripts/bless-transcripts.sh S20`.
**Acceptance tests:** `crates/hw-cli/tests/scenarios.rs`: `scenario_s20_in_process`. `crates/hw-cli/tests/negative_controls.rs`: `negative_s20_e1` to `negative_s20_e7`. `coverage.rs`, `golden.rs` and `readme.rs` pass with S20 registered.
**Out of scope:** S1 to S12 and their goldens; claims; the guide page (P4-05).
**Verification:** `kukulu_verify` with the files above (the compose demo now includes S20 and compares it with the golden).
**Depends on:** P0-01, P0-03, P0-06

### P0-08: End-to-end parity: find the cause

**Goal:** Find out why `e2e.headwater-p256` runs several times faster than `e2e.direct-ecdsa` end to end, and write it to `docs/bench/e2e-parity.md`.
**Files touched:** `docs/bench/e2e-parity.md`.
**Design constraints:** SPEC 6.8 first paragraph, SPEC 9 question 9. Read `crates/hw-bench/src/e2e.rs`, `inprocess.rs`, `sweeps.rs` and `main.rs`, and instrument them temporarily (counters printed to stderr in a scratch change that is not committed) during one `./scripts/bench.sh --quick`. The document gives, for each of the four e2e modes: the number of client tasks or threads, in-flight submissions per party, lanes per party, how the next submission is scheduled (closed loop, pacing, waits), and the first function where the mode's path leaves the shared one; then the cause in one paragraph, or several, each marked as harness or not harness, with the evidence (file and line, instrumented counts). Plain reference prose; no claim number.
**Acceptance tests:** none (a document). The quick bench run is named in the commit body with its wall time.
**Out of scope:** Any committed code change; thresholds.
**Verification:** `kukulu_verify` with the file above.
**Depends on:** none

### P0-09: End-to-end parity: one load generator for every mode

**Goal:** Drive every e2e mode through one load-generator function with identical concurrency parameters, record those parameters in each result row, and re-baseline the quick e2e keys.
**Files touched:** `crates/hw-bench/src/e2e.rs`, `crates/hw-bench/src/model.rs`, `crates/hw-bench/src/report.rs`, `crates/hw-bench/src/thresholds.rs`, `crates/hw-bench/src/main.rs`, `crates/hw-bench/src/sweeps.rs`, `crates/hw-bench/tests/e2e.rs`, `crates/hw-bench/tests/report.rs`, `crates/hw-bench/tests/check.rs`, `docs/bench/thresholds.toml`, `docs/bench/e2e-parity.md`.
**Design constraints:** SPEC 6.8 bullets 1 and 2, SPEC 9 question 9 (fix what is in the harness; never tune one mode's parameters to bring rows closer). One function (`drive`) runs the closed loop for every mode; a mode supplies only how an authorization is built and checked (a small trait or enum), nothing about concurrency. `E2eRow` gains a `driver` record (`client_tasks`, `in_flight_per_party`, `lanes_per_party`, `parties`, `schedule`), written into `results.json` and printed on each `e2e.*` row of the results table. Concurrency values come from `Config` keys or `sweeps.rs` (the one place benchmark literals may live). `hw-bench thresholds` gains `--only <prefix>`: it rewrites only keys starting with that prefix in the chosen tables and leaves every other line byte for byte. Then run `./scripts/bench.sh --quick` three times, reduce with `hw-bench median`, and rewrite the `[quick]` `e2e.*` keys with `--only e2e.`; put old and new numbers in the commit's `Measurement:` section and append them to `e2e-parity.md`. If P0-08 found the cause is not the harness, the single driver is still built and the rows are reported as they come out.
**Acceptance tests:** `crates/hw-bench/tests/e2e.rs`: `every_e2e_mode_records_equal_driver_parameters` (in-process rig, all four modes), `every_e2e_mode_runs_through_the_one_driver`. `crates/hw-bench/tests/report.rs`: `e2e_rows_print_their_driver_parameters`. `crates/hw-bench/tests/check.rs`: `thresholds_only_rewrites_keys_under_the_prefix`, `thresholds_only_leaves_other_lines_byte_for_byte`.
**Out of scope:** The `[full]` table (P0-10); claims; any non-e2e measurement.
**Verification:** `kukulu_verify` with the files above (quick bench and `hw-bench check` against the new quick baselines).
**Depends on:** P0-08

### P0-10: End-to-end parity: evidence run and re-baseline

**Goal:** Re-run the full measurement through `evidence.sh`, re-baseline only the `e2e.*` keys of `[full]`, and bring every claim that quotes an e2e number in line.
**Files touched:** `docs/bench/thresholds.toml`, `docs/bench/RESULTS.md`, `docs/bench/e2e-parity.md`, `docs/CLAIMS.md`, `README.md`.
**Design constraints:** SPEC 6.8 bullets 3 and 4, SPEC 6.7 ("median of three runs through `evidence.sh`"). Follow the background-run protocol: `./scripts/evidence.sh` (no `--write-baselines`), log `out/logs/P0-10-evidence.log`. Then `hw-bench thresholds --only e2e.` from the evidence median for `[full]`. `RESULTS.md` is what `evidence.sh` regenerated. `e2e-parity.md` gains a table of old and new medians per e2e key, side by side. `CLAIMS.md`: update the value of every claim whose evidence is an `e2e.*` key or a ratio involving one (C-19, C-20 at least); rewrite any claim sentence the new numbers no longer support to what they do support (a slower number is a result). `README.md`: every number carrying one of those claim ids takes the new value. `crates/hw-cli/tests/claims.rs` and `readme.rs` must pass.
**Acceptance tests:** `crates/hw-cli/tests/claims.rs` and `crates/hw-cli/tests/readme.rs` pass. `hw-bench check` passes on the quick results.
**Out of scope:** Non-e2e keys of `thresholds.toml`; new claims.
**Verification:** `kukulu_verify` with the files above. Commit body: the evidence run's wall time and last line.
**Depends on:** P0-09

### P0-11: Phase 0 end: preflight with the benchmark, push

**Goal:** Close Phase 0: full verify green, `./scripts/preflight.sh --bench` green, changelog extended, S1 to S12 goldens untouched, branch pushed.
**Files touched:** `CHANGELOG.md`.
**Design constraints:** SPEC 8 Phase 0 "Ends with". Follow the phase-end protocol and the background-run protocol in CLAUDE.md. Add to `## [0.3.0]` one bullet per Phase 0 addition: the new types and codes, `Proposal.Renew` and S20, the e2e single driver and re-baseline, `bless-transcripts.sh` legacy refusal, the v0.2.0 fixtures. Check that `git diff --quiet $(git merge-base HEAD main) -- docs/transcripts/S1.txt … docs/transcripts/S12.txt` holds and say so in the log.
**Acceptance tests:** none new.
**Out of scope:** Code changes other than a fix needed for a green run.
**Verification:** `kukulu_verify` with no files. `./scripts/preflight.sh --bench` in the background; last line `preflight: PASS`. Log `Manual check: none; covered by ./scripts/preflight.sh`.
**Depends on:** P0-02

## Phase 1 — The ledger

### P1-01: Config keys of SPEC 5 and the sequencer's domain label

**Goal:** Add the seven 0.3 config keys with their defaults, forward them through `deploy/compose.yaml`, and make the sequencer write `domain.label` into genesis.
**Files touched:** `crates/hw-types/src/config.rs`, `crates/hw-types/tests/config_defaults.rs`, `crates/hw-sequencer/src/core.rs`, `crates/hw-sequencer/tests/core.rs`, `deploy/compose.yaml`, `docs/guide/11-running-and-operating.md`.
**Design constraints:** SPEC 5 table, SPEC 3.6 (numbers only in `config.rs`). New sections and keys, each in `Config::KEYS`, `get` and `set`: `domain.label` (string, `headwater`); `participant.domains` (string, empty; parsed later by the participant); `link.inbound` (string, `any`; `set` refuses anything but `any` or `pq-only` with `BadValue`); `reassign.wait_ms` (u64, 5000, doc comment `ASSUMPTION: tuned in P3-06`); `bench.domain_sweep` (comma-separated u32 list like `lane_sweep`, `1,2,3`); `bench.reassign_count` (u64, 200, `ASSUMPTION: tuned in P3-05`); `sim.domains` (u32, 3). `make_genesis` takes the label from `config.domain.label` instead of the literal. `deploy/compose.yaml` forwards `HW_DOMAIN_LABEL`, `HW_PARTICIPANT_DOMAINS`, `HW_LINK_INBOUND`, `HW_REASSIGN_WAIT_MS`, `HW_BENCH_DOMAIN_SWEEP`, `HW_BENCH_REASSIGN_COUNT`, `HW_SIM_DOMAINS` in `x-hw-env`, empty by default. Vocabulary protocol: seven rows in the `## Configuration` table of the guide page.
**Acceptance tests:** `crates/hw-types/tests/config_defaults.rs`: every new key with its default and `HW_*` name; `link_inbound_refuses_other_values`; `bench_domain_sweep_parses_a_list`. `crates/hw-sequencer/tests/core.rs`: `genesis_domain_label_comes_from_config`. `crates/hw-cli/tests/guide.rs::config_table_matches_config_keys_and_defaults` passes.
**Out of scope:** Reading the keys anywhere else; the network compose file (P2-10 forwards them there).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** none

### P1-02: reassigners on every template, and Swap

**Goal:** Add `reassigners(args)` to the template trait with its PROTO §10 values, and the `Swap` template with `Settle` and `Cancel`.
**Files touched:** `crates/hw-contracts/src/template.rs`, `crates/hw-contracts/src/iou.rs`, `crates/hw-contracts/src/treasury.rs`, `crates/hw-contracts/src/proposal.rs`, `crates/hw-contracts/src/swap.rs`, `crates/hw-contracts/src/registry.rs`, `crates/hw-contracts/src/interpreter.rs`, `crates/hw-contracts/src/lib.rs`, `crates/hw-contracts/tests/swap.rs`, `crates/hw-contracts/tests/reassigners.rs`.
**Design constraints:** PROTO §10 (template declaration, `Swap` row, `reassigners` sentence), SPEC 3 principle 2 (pure crate). `Template::reassigners(&self, args) -> Result<BTreeSet<PartyId>, Reject>`: `Iou` its owner; `Treasury`, `Proposal`, `Swap` empty. `SwapArgs { party_a, party_b, iou_a: ContractId, iou_b: ContractId, expires_at: u64 }` in that canonical order; signatories `party_a` and `party_b`; no observers; no amount. `Settle { by }` and `Cancel { by }`: controller `by`, consuming; the body fails with `E_CHOICE_FAILED` when `by` is neither party. `Settle` additionally requires record time `< expires_at`, and that `iou_a` is an active `Iou` owned by `party_a` and `iou_b` one owned by `party_b` (else `E_CHOICE_FAILED`), then exercises `Transfer { new_owner: party_b }` on `iou_a` and `Transfer { new_owner: party_a }` on `iou_b`; atomic. Add a read-only `Ctx::fetch(&ContractId) -> Option<Contract>` (active in this transaction) for that check. Register `Swap` in `Registry::builtin`.
**Acceptance tests:** `crates/hw-contracts/tests/swap.rs`: `rule_10_swap_settle_by_must_be_a_party`, `rule_10_swap_settle_requires_record_time_before_expiry`, `rule_10_swap_settle_requires_both_legs_active_and_owned`, `swap_settle_transfers_both_legs_in_one_transaction`, `swap_create_needs_both_parties`, `swap_cancel_archives_and_moves_nothing`. `crates/hw-contracts/tests/reassigners.rs`: `iou_reassigner_is_the_owner`, `treasury_proposal_and_swap_are_not_reassignable`.
**Out of scope:** The ledger's use of `reassigners` (P1-04).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** none

### P1-03: Domain links (PROTO §14.2)

**Goal:** Accept and store `DomainLink` records and keep each domain's link state.
**Files touched:** `crates/hw-ledger/src/links.rs`, `crates/hw-ledger/src/lib.rs`, `crates/hw-ledger/src/state.rs`, `crates/hw-ledger/src/apply.rs`, `crates/hw-ledger/src/quantum_day.rs`, `crates/hw-ledger/src/build.rs`, `crates/hw-ledger/tests/links.rs`.
**Design constraints:** PROTO §14.2, §14.3; SPEC 6.1 (one test per rule asserting the code and that no state changed; order tests); SPEC 3 principles 2, 3, 7, 21, 22. `State` gains `links: BTreeMap<DomainId, LinkState>` with `LinkState { ordering_pk: Vec<u8>, inbound: Inbound, active: bool, used_nonces: BTreeSet<[u8; 16]> }`; nonces stay recorded across replacements. `apply_domain_link` checks, in this order: (1) `domain` is this domain, else `E_WRONG_DOMAIN`; (2) `peer_id` differs from this domain's id, else `E_BAD_ARGS`; (3) `peer_genesis.ordering_alg` is algorithm id 5 (`AlgId::OrderingMlDsa65`), else `E_BAD_ARGS`; (4) at least `governance.threshold` distinct genesis members signed `domain_link_hash`, else `E_GOVERNANCE`; (5) the nonce was not used by an accepted record for this peer, else `E_DUPLICATE`. Share the approval-counting code with `quantum_day.rs` (one function). An accepted record replaces the peer's entry; `active = false` keeps the ordering key. Links are not part of `state_digest`. `build.rs`: `new_domain_link(domain, peer_genesis, inbound, active, nonce)` and `approve_domain_link(&mut link, member, &KeyPair)`. Tests use `ml-dsa-65` keys only.
**Acceptance tests:** `crates/hw-ledger/tests/links.rs`: `link_rule_1_wrong_domain`, `link_rule_2_peer_is_this_domain`, `link_rule_3_peer_ordering_alg_not_ml_dsa_65`, `link_rule_4_below_threshold`, `link_rule_5_nonce_reused`, `link_rules_1_and_2_yield_rule_1`, `link_rules_2_and_3_yield_rule_2`, `link_rules_3_and_4_yield_rule_3`, `link_rules_4_and_5_yield_rule_4`, `accepted_link_replaces_the_earlier_record_for_the_peer`, `unlink_keeps_the_ordering_key`, `one_member_signing_twice_counts_once`, `link_does_not_change_state_digest`. Existing quantum-day tests pass.
**Out of scope:** Reassignment (P1-04 to P1-06).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P0-05

### P1-04: Unassign (PROTO §15.1) and the reassignment state

**Goal:** Implement `Unassign`, the `outbound` and `inbound` maps, the routing of the three reassignment commands, and rule 12 for moved contracts.
**Files touched:** `crates/hw-ledger/src/reassign.rs`, `crates/hw-ledger/src/state.rs`, `crates/hw-ledger/src/submission.rs`, `crates/hw-ledger/src/lib.rs`, `crates/hw-ledger/src/build.rs`, `crates/hw-ledger/tests/common/mod.rs`, `crates/hw-ledger/tests/reassign_unassign.rs`.
**Design constraints:** PROTO §6.1 (rule 12 and the sentence on the three commands), §15 (opening, maps), §15.1; Decisions (b); SPEC 6.1; SPEC 3 principles 2, 3, 7, 21, 24. `State` gains `outbound: BTreeMap<ReassignmentId, Contract>` and `inbound: BTreeMap<ReassignmentId, InboundDecision>` (`Assigned`, `Refused`); neither enters `state_digest`. `submission.rs`: after the window checks, `Create`/`Exercise` go to `interpret` as before and the three new commands to `reassign::interpret` with the authorizing parties as `A`; rule 12 asks `reassign::scope_of(state, &command)` for them (Decisions (b)). Rule 11 is skipped for an `Assign` submission only (PROTO §6.1 last paragraph; write the condition here, `Assign` itself lands in P1-05, which until then answers `E_MALFORMED`, as does `Reclaim`). Unassign steps in order: (1) contract active, else `E_CONTRACT_NOT_ACTIVE`; (2) `target` differs from this domain, else `E_BAD_ARGS`, and `contract_digest` equals `contract_digest(stored)`, else `E_BAD_ARGS`; (3) an active link for `target`, else `E_UNKNOWN_DOMAIN`; (4) `reassigners` non-empty, else `E_NOT_REASSIGNABLE`, and all in `A`, else `E_AUTHORIZATION`. Effect: the contract leaves the store and `outbound[reassignment_id(this, target, id, t)]` holds it. No foreign record time is read. `build.rs`: `unassign_command(&Contract, target)`. Test harness `tests/common/mod.rs`: two or three domains with their own genesis, ordering attestor and governance, links helper, parties registered on several domains with `Chain` and `Static` lanes (`ml-dsa-65` roots), a helper that sequences envelopes into an attested batch on one domain and returns evidence for an entry, and a `snapshot` of everything but lane state for the "no state changed" assertions (links consumed in rule 7 stay consumed by design).
**Acceptance tests:** `crates/hw-ledger/tests/reassign_unassign.rs`: `unassign_step_1_contract_not_active`, `unassign_step_2_target_is_this_domain`, `unassign_step_2_digest_mismatch`, `unassign_step_3_no_link_for_target`, `unassign_step_3_inactive_link`, `unassign_step_4_not_reassignable`, `unassign_step_4_reassigner_not_authorizing`, `unassign_steps_1_and_2_yield_step_1`, `unassign_steps_2_and_3_yield_step_2`, `unassign_steps_3_and_4_yield_step_3`, `unassign_moves_the_contract_to_outbound`, `unassign_by_an_out_of_scope_lane_is_rejected`, `reassignment_maps_are_not_in_the_state_digest`.
**Out of scope:** `Assign`, `Reclaim` (next tasks).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P1-02, P1-03

### P1-05: Assign (PROTO §15.2)

**Goal:** Implement `Assign` with its seven steps in order, the one state-changing rejection, and the unknown-template check of SPEC 9 question 5.
**Files touched:** `crates/hw-ledger/src/reassign.rs`, `crates/hw-ledger/src/build.rs`, `crates/hw-ledger/tests/common/mod.rs`, `crates/hw-ledger/tests/reassign_assign.rs`.
**Design constraints:** PROTO §15.2, §15.4, §16; Decisions (c) and question 5; SPEC 6.1; SPEC 3 principles 21 and 24 (evidence verified inside `apply` with `hw_ledger::evidence::verify_evidence`, the function `hw evidence verify` calls). With `e = evidence.entry`: (1) `evidence.header.domain` has an active link here, else `E_UNKNOWN_DOMAIN`; (2) evidence verifies under that link's ordering key, `e.outcome` is accepted, `e.envelope` is a `Submission` whose command is `Unassign` with `target` = this domain, `contract_id` = `contract.id`, `contract_digest` = `contract_digest(contract)`, else `E_BAD_EVIDENCE`; then the template is known, else `E_UNKNOWN_TEMPLATE`; (3) `reassignment_id(header.domain, this, contract.id, e.record_time)` not in `inbound`, else `E_REPLAY`; (4) every signatory and observer registered here, else `E_UNKNOWN_PARTY`; (5) `A` holds a signatory or observer, else `E_AUTHORIZATION`; (6) if the link is `PqOnly` or a quantum day is effective here at `t`, every authorization of the inner submission and of this one has an empty `pk`, else `inbound[rid] = Refused` and `E_QUANTUM_DAY` (kept although the outcome is a rejection); (7) no active contract with this id, else `E_DUPLICATE`. Effect: the contract (unchanged, its `created_at` kept) is active and `inbound[rid] = Assigned`. The source's record time appears only as bytes inside `reassignment_id`. `build.rs`: `assign_command(contract, evidence)`. The unknown-template test forges a source batch with the test's own ordering key.
**Acceptance tests:** `crates/hw-ledger/tests/reassign_assign.rs`: `assign_step_1_unknown_peer`, `assign_step_1_inactive_link`, `assign_step_2_bad_attestation`, `assign_step_2_bad_merkle_path`, `assign_step_2_outcome_not_accepted`, `assign_step_2_not_an_unassign`, `assign_step_2_target_mismatch`, `assign_step_2_contract_id_mismatch`, `assign_step_2_digest_mismatch`, `assign_step_3_replay`, `assign_step_4_unregistered_stakeholder`, `assign_step_5_no_stakeholder_authorizes`, `assign_step_6_refused` (asserts `inbound[rid] = Refused` is the only change besides consumed links), `assign_step_6_pq_only_link_refuses_a_classical_source`, `assign_step_7_duplicate_active_id`, `assign_steps_1_and_2_yield_step_1`, `assign_steps_2_and_3_yield_step_2`, `assign_steps_3_and_4_yield_step_3`, `assign_steps_4_and_5_yield_step_4`, `assign_steps_5_and_6_yield_step_5`, `assign_steps_6_and_7_yield_step_6`, `assign_unknown_template_is_rejected`, `assign_accepted_activates_the_contract_and_records_assigned`, `assign_rejected_at_steps_1_2_4_5_can_be_presented_again`, `rule_11_does_not_apply_to_an_assign`, `round_trip_returns_an_equal_contract_with_two_distinct_reassignment_ids`, `outcomes_are_unchanged_with_the_source_clock_shifted_by_a_year`.
**Out of scope:** `Reclaim` (P1-06).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P1-04

### P1-06: Reclaim (PROTO §15.3), apply properties and the record-size check

**Goal:** Implement `Reclaim`, extend the never-panics properties to every new variant, and check that a `Reclaim` on an ML-DSA-44 lane fits `limits.max_record_bytes`.
**Files touched:** `crates/hw-ledger/src/reassign.rs`, `crates/hw-ledger/src/build.rs`, `crates/hw-ledger/tests/common/mod.rs`, `crates/hw-ledger/tests/reassign_reclaim.rs`, `crates/hw-ledger/tests/properties.rs`, and, only if the size check requires it, `crates/hw-types/src/config.rs` with `crates/hw-types/tests/config_defaults.rs`.
**Design constraints:** PROTO §15.3, §15.4, §16; Decisions (d); SPEC 5 (record-size paragraph), SPEC 6.1 (quantum-day gate bullet, scope bullet). With `e = evidence.entry`: (1) `evidence.header.domain` has a link record here, active or not, else `E_UNKNOWN_DOMAIN`; (2) evidence verifies under that peer's key, `e.envelope` is a `Submission` whose command is `Assign`, `e.outcome` is `E_QUANTUM_DAY`, else `E_BAD_EVIDENCE`; (3) the `reassignment_id` of Decisions (d) is in `outbound`, else `E_CONTRACT_NOT_ACTIVE`; (4) `A` holds a signatory or observer, else `E_AUTHORIZATION`. Effect: the contract is active again, unchanged, and the `outbound` entry is removed. `build.rs`: `reclaim_command(evidence)`. `properties.rs`: generators also produce `DomainLink` envelopes and the three new commands with arbitrary fields, and arbitrary bytes are decoded; `apply` never panics. Record size: build the `Reclaim` envelope whose unassign, assign and reclaim are each authorized on an `ml-dsa-44` `Static` lane, print its canonical size, and assert it is at most `Config::default().limits.max_record_bytes`. If it is not, raise the default to the next power of two above twice the measured size in `config.rs` and `config_defaults.rs`, and say so (measured size, old and new default) in the commit body and the log; P3-07 records it under the tuning protocol.
**Acceptance tests:** `crates/hw-ledger/tests/reassign_reclaim.rs`: `reclaim_step_1_unknown_peer`, `reclaim_step_1_accepts_an_inactive_link`, `reclaim_step_2_bad_attestation`, `reclaim_step_2_not_an_assign`, `reclaim_step_2_outcome_not_quantum_day`, `reclaim_step_3_not_in_outbound`, `reclaim_step_4_no_stakeholder_authorizes`, `reclaim_steps_1_and_2_yield_step_1`, `reclaim_steps_2_and_3_yield_step_2`, `reclaim_steps_3_and_4_yield_step_3`, `reclaim_restores_the_contract_unchanged_and_removes_outbound`, `quantum_day_on_target_refuses_a_chain_assign_and_the_owner_reclaims`, `reclaim_refuses_an_assign_rejected_by_any_other_code` (one case each for `E_UNKNOWN_DOMAIN`, `E_BAD_EVIDENCE`, `E_UNKNOWN_TEMPLATE`, `E_REPLAY`, `E_UNKNOWN_PARTY`, `E_AUTHORIZATION`, `E_DUPLICATE`, and a link-step rejection), `no_quantum_day_outcome_on_an_assign_without_a_refusal`, `lane_scope_limits_unassign_assign_and_reclaim_of_an_iou_of_100`, `reclaim_envelope_on_ml_dsa_44_lane_fits_max_record_bytes`. `crates/hw-ledger/tests/properties.rs`: `apply_never_panics` covers the new variants.
**Out of scope:** Participant and CLI support.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P1-05

### P1-07: Participant: shared keystore and registration relay

**Goal:** Make the keystore one handle shared by several single-domain nodes of a process, store each signed registration envelope, and let a node relay a registration byte for byte.
**Files touched:** `crates/hw-participant/src/keystore.rs`, `crates/hw-participant/src/node.rs`, `crates/hw-participant/src/lanes.rs`, `crates/hw-participant/src/lib.rs`, `crates/hw-participant/tests/keystore.rs`, `crates/hw-participant/tests/relay.rs`.
**Design constraints:** PROTO §14.1 (one root everywhere, any participant may relay a registration), SPEC 3.22, SPEC 9 question 4, Decisions (participant structure). `Keystore` becomes `Clone` over shared interior state (`Arc<Mutex<…>>`); its file layout is unchanged; `root()` returns an owned `StoredKey`; it also stores registration envelopes (`registration-<party hex>.bin`, mode 0600) and counts root signatures per party (moved from `Participant`). New constructors `Participant::open(link, config, parts: NodeParts, clock, entropy)` and `Participant::open_with_applier(…, applier)`, where `NodeParts { keystore: Keystore, domain_dir: Option<PathBuf>, data_dir: Option<PathBuf> }` (the domain directory holds `batches.log`; the data directory holds the escrow sink as before); `new` and `with_applier` keep their behaviour by opening `<data>/keystore` and using `<data>` as the domain directory. `open_with_applier` is named only where the `applier-hook-only-in-sim` rule allows (`node.rs`, this crate's tests, `hw-sim`). `create_party` stores the canonical registration envelope it submits. `Participant::registration_bytes(party) -> Option<Vec<u8>>` and `Participant::relay_registration(&[u8]) -> Result<PartyId, NodeError>`: decodes the bytes as an `Envelope::PartyRegistration` (else `NodeError::Local`), submits them unchanged (sealed when `submit.sealed`), returns the party id. A node can create lanes for a party whose root another node of the process created. Existing restart and lane tests keep passing.
**Acceptance tests:** `crates/hw-participant/tests/keystore.rs`: `keystore_handle_is_shared_between_nodes`, `registration_envelopes_are_stored_with_mode_0600`, `root_signature_count_is_shared_across_nodes`. `crates/hw-participant/tests/relay.rs` (two in-memory sequencers): `relayed_registration_is_byte_for_byte_the_stored_one`, `relayed_registration_gives_the_same_party_id_on_both_domains`, `a_second_node_creates_lanes_for_a_relayed_party`, `root_signs_once_per_registration_and_once_per_delegation_across_domains`, `relay_refuses_bytes_that_are_not_a_registration`.
**Out of scope:** `Domains`, routes, CLI (Phase 2).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** none

### P1-08: hw-sim: a world of several domains

**Goal:** Let one simulated world hold `sim.domains` domains, each node with one participant per domain sharing its keystore, while one-domain runs stay exactly as they were.
**Files touched:** `crates/hw-sim/src/world.rs`, `crates/hw-sim/src/runner.rs`, `crates/hw-sim/src/cli.rs`, `crates/hw-sim/src/lib.rs`, `crates/hw-sim/src/invariants.rs`, `crates/hw-sim/tests/world.rs`, `crates/hw-sim/tests/runner.rs`, `crates/hw-sim/tests/common/mod.rs`.
**Design constraints:** SPEC 6.6, SPEC 3.18 (one `u64` seed, no clock; constraints `sim-reproducible`, `sim-model-independent-of-ledger`), SPEC 3.21, 3.22, Decisions (simulation). `Params` gains `domains: usize` (CLI `--domains`, default `sim.domains`; tests set it). Each domain has its own sequencer, genesis (label `d0`, `d1`, …), governance keys and `TestClock`; domain `k`'s clock starts at `START_MICROS + k × YEAR_MICROS` (constants in `world.rs`). Each node holds one `Participant::open_with_applier` per domain over one `Keystore`; every link has its own `SimLink`. Existing workload kinds act on a domain the RNG picks among those the party is registered on, drawing from the RNG only when `domains > 1`, so one-domain runs reproduce byte for byte (capture a fixed seed's intents and final digests before the change and compare). I1 to I8 are evaluated per domain. Failure output and the replay command include `--domains`.
**Acceptance tests:** `crates/hw-sim/tests/world.rs`: `three_domains_have_distinct_ids_labels_and_clocks`, `nodes_share_one_keystore_across_domains`. `crates/hw-sim/tests/runner.rs`: `one_domain_runs_are_unchanged`, `i1_to_i8_hold_per_domain_on_a_short_multi_domain_run`, `replay_command_names_the_domain_count`. Existing simulation tests pass.
**Out of scope:** New workload kinds, faults and invariants (P1-09 to P1-12).
**Verification:** `kukulu_verify` with the files above (runs `soak.sh`).
**Depends on:** P1-01, P1-07

### P1-09: hw-sim: model and oracle for links and reassignment

**Goal:** Teach the model and the oracle, written from PROTO without the ledger, the link state, the two reassignment maps and the outcomes of §14.2 and §15.
**Files touched:** `crates/hw-sim/src/model.rs`, `crates/hw-sim/src/oracle.rs`, `crates/hw-sim/tests/model.rs`.
**Design constraints:** PROTO §14.2, §15.1 to §15.3, §16; SPEC 6.6; constraint `sim-model-independent-of-ledger` (neither file names `hw_ledger` or `hw_contracts::interpreter`; `hw_types`, `hw_crypto::hash::h` and template argument types are allowed). The model keeps, per domain, link state, contract store, `outbound` and `inbound`, and applies the state effect of each sequenced `(envelope, outcome)` it observes, computing `contract_digest` and `reassignment_id` itself from PROTO §1 and §15. The oracle predicts the outcome of the workload's own link, unassign, assign and reclaim intents step by step in PROTO order, from what the workload says it built (genuine or a named forgery), never by calling the ledger.
**Acceptance tests:** `crates/hw-sim/tests/model.rs`: `model_moves_a_contract_on_unassign_and_assign`, `model_records_refused_and_reactivates_on_reclaim`, `model_keeps_unlinked_ordering_keys`, `oracle_predicts_each_link_rule`, `oracle_predicts_each_assign_step` (table-driven over steps 1 to 7), `oracle_predicts_each_reclaim_step`.
**Out of scope:** Generating the new intents (P1-10).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P1-08, P1-06

### P1-10: hw-sim: link, reassignment and relay workload

**Goal:** Add the workload kinds link, unlink, relink, unassign, assign, reclaim and registration relay, and run them through the participants.
**Files touched:** `crates/hw-sim/src/workload.rs`, `crates/hw-sim/src/runner.rs`, `crates/hw-sim/src/world.rs`, `crates/hw-sim/tests/workload.rs`.
**Design constraints:** SPEC 6.6 (workload kinds), SPEC 3.18. New `StepKind`s are drawn only when `domains > 1`. The runner builds envelopes with `hw_ledger::build` (allowed outside `model.rs` and `oracle.rs`), signs link approvals with each domain's governance keys, relays registrations with `Participant::relay_registration`, and takes evidence from the source node. Assigns may be presented by a party that is not a stakeholder, on a classical or a static lane, so every assign step is exercised; the oracle (P1-09) predicts each.
**Acceptance tests:** `crates/hw-sim/tests/workload.rs`: `multi_domain_workload_emits_every_new_kind_over_the_fixed_seeds`, `one_domain_workload_emits_no_domain_kind`, `relay_registers_the_same_party_id_on_another_domain`, `every_assign_step_code_is_reached_over_the_fixed_seeds`.
**Out of scope:** Swap, renew, faults, I9 to I12.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P1-09

### P1-11: hw-sim: swap and renew workload, reassignment faults

**Goal:** Add the swap create, settle and renew workload kinds and the six reassignment faults.
**Files touched:** `crates/hw-sim/src/workload.rs`, `crates/hw-sim/src/faults.rs`, `crates/hw-sim/src/runner.rs`, `crates/hw-sim/src/model.rs`, `crates/hw-sim/src/oracle.rs`, `crates/hw-sim/tests/workload.rs`, `crates/hw-sim/tests/faults.rs`.
**Design constraints:** SPEC 6.6 (workload kinds, faults), Decisions (simulation: crash fault), PROTO §10 (`Swap`, `Renew`). Kinds `SwapCreate` (one submission authorized by both parties), `Settle`, `Renew`. Faults, rolled at `sim.fault_rate_ppm`: `AssignDropped`, `AssignDuplicated`, `AssignDelayedPastUnlink` (the target unlinks the source before the held assign is delivered), `AssignToWrongDomain`, `CrashBetweenUnassignAndAssign` (every node of the participant restarted from disk, then the assign re-presented), `QuantumDayBetween` (the target schedules a quantum day that is effective before the assign is presented). Each fault has a `name()`; the oracle predicts the resulting outcome.
**Acceptance tests:** `crates/hw-sim/tests/faults.rs`: `every_reassignment_fault_fires_over_the_multi_domain_seeds`, `an_assign_to_the_wrong_domain_is_not_accepted`, `a_crash_between_unassign_and_assign_loses_nothing`, `a_quantum_day_between_refuses_a_classical_assign`. `crates/hw-sim/tests/workload.rs`: `swap_settle_and_renew_are_emitted_and_predicted`.
**Out of scope:** I9 to I12 (P1-12).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P1-10, P0-06

### P1-12: hw-sim: invariants I9 to I12 and sabotage tests

**Goal:** Check invariants I9 to I12 after every step and prove each is live with a sabotaged ledger.
**Files touched:** `crates/hw-sim/src/invariants.rs`, `crates/hw-sim/src/runner.rs`, `crates/hw-sim/tests/invariants.rs`, `crates/hw-sim/tests/sabotage.rs`.
**Design constraints:** SPEC 6.6 (invariant table, sabotage sentence). I9: a contract id is active on at most one domain. I10: per `reassignment_id` the target's decision never changes once made, and the source reactivated the contract only if the decision is `Refused`. I11: per issuer, `Iou` amounts summed over every domain's store and every `outbound` entry whose reassignment the target has not decided `Assigned` equal issued minus redeemed in the model. I12: after a domain's quantum day is effective, nothing it accepts was authorized classically (for an `Assign` also on the source), and every `Assign` rejected `E_QUANTUM_DAY` recorded `Refused`. Sabotaged appliers in `tests/sabotage.rs` wrap `Canonical` by editing `State`'s public fields: one skips §15.2 step 3 (removes the id from `inbound` before applying an `Assign`) and must trip I9; one skips step 6 and must trip I12; one reclaims on any rejection and must trip I10. Each sabotage test may use a targeted workload when the fixed seeds do not reach the pattern.
**Acceptance tests:** `crates/hw-sim/tests/invariants.rs`: `i9_flags_a_contract_active_on_two_domains`, `i10_flags_a_changed_decision`, `i10_flags_reactivation_without_refused`, `i11_flags_a_lost_amount`, `i12_flags_a_classical_acceptance_after_quantum_day`, `i12_flags_a_quantum_day_rejection_without_refused`. `crates/hw-sim/tests/sabotage.rs`: `a_ledger_that_skips_assign_step_3_trips_i9`, `a_ledger_that_skips_assign_step_6_trips_i12`, `a_ledger_that_reclaims_on_any_rejection_trips_i10`.
**Out of scope:** The seed lists and soak (P1-13).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P1-11

### P1-13: hw-sim: multi-domain seeds, soak and simulation docs

**Goal:** Grow the fixed seed list by at least 32 multi-domain seeds, run half the soak multi-domain, and document the 0.3 simulation.
**Files touched:** `crates/hw-sim/src/cli.rs`, `crates/hw-sim/src/runner.rs`, `crates/hw-sim/tests/fixed_seeds.rs`, `crates/hw-sim/tests/common/mod.rs`, `crates/hw-sim/tests/cli.rs`, `docs/testing/simulation.md`.
**Design constraints:** SPEC 6.6 (last sentence), SPEC 3.18, Decisions (simulation: soak alternates). `MULTI_DOMAIN_SEEDS` (at least 32 distinct) in `tests/common/mod.rs` run with `domains = sim.domains`. `hw-sim soak` runs even-indexed seeds with one domain and odd-indexed with `sim.domains`, and prints how many of each; `soak.sh` is unchanged. `docs/testing/simulation.md` gains a 0.3 section: the new kinds, faults, I9 to I12, the sabotage tests, the per-domain clock offsets, and what the simulation does not cover (the orchestrator, which it bypasses).
**Acceptance tests:** `crates/hw-sim/tests/fixed_seeds.rs`: `multi_domain_seed_list_holds_every_invariant`, `the_multi_domain_seed_list_has_at_least_thirty_two_distinct_seeds`. `crates/hw-sim/tests/cli.rs`: `soak_runs_half_its_seeds_multi_domain`.
**Out of scope:** `scripts/soak.sh`.
**Verification:** `kukulu_verify` with the files above (runs `soak.sh`).
**Depends on:** P1-12

### P1-14: Mutation pass over the 0.3 ledger code

**Goal:** Run `cargo-mutants` over `links.rs`, `reassign.rs` and the changed parts of `hw-contracts`, kill every survivor or classify it, and record the pass.
**Files touched:** `scripts/mutants.sh`, `crates/hw-cli/tests/mutants_script.rs`, `docs/testing/mutants.md`, `crates/hw-ledger/tests/links.rs`, `crates/hw-ledger/tests/reassign_unassign.rs`, `crates/hw-ledger/tests/reassign_assign.rs`, `crates/hw-ledger/tests/reassign_reclaim.rs`, `crates/hw-contracts/tests/swap.rs`, `crates/hw-contracts/tests/proposal.rs`, `crates/hw-contracts/tests/reassigners.rs`.
**Design constraints:** SPEC 7 (mutation paragraph). Follow the script protocol and the background-run protocol in CLAUDE.md. `mutants.sh` gains `MUTANTS_SCOPE=reassign`: mutate only `crates/hw-ledger/src/links.rs`, `crates/hw-ledger/src/reassign.rs`, `crates/hw-contracts/src/swap.rs`, and the `reassigners`, `Renew` and `fetch` functions (`--re` or file plus function filters of cargo-mutants 27.1.0). Run it in the background (`out/logs/P1-14-mutants.log`). For each survivor: add a test that kills it, or list it under a new `## 0.3 pass` section of `docs/testing/mutants.md` as equivalent with a reason. Append killed mutants to the existing `## Killed by new tests` list so `mutants.sh --check` re-runs them. The section states the mutant count, killed, survived, timeouts and wall time.
**Acceptance tests:** `crates/hw-cli/tests/mutants_script.rs`: `reassign_scope_mutates_only_the_0_3_files`. Every test added to kill a survivor is named in the commit body.
**Out of scope:** Other files' mutants.
**Verification:** `kukulu_verify` with the files above; `./scripts/mutants.sh --check` passes.
**Depends on:** P1-06, P1-02, P0-06

### P1-15: Phase 1 end: quick preflight and soak, push

**Goal:** Close Phase 1: full verify green, `./scripts/preflight.sh --quick` and `./scripts/soak.sh` green, changelog extended, branch pushed.
**Files touched:** `CHANGELOG.md`.
**Design constraints:** SPEC 8 Phase 1 "Ends with". Follow the phase-end protocol and the background-run protocol. Add to `## [0.3.0]` bullets for: domain links, `Unassign`/`Assign`/`Reclaim`, `reassigners` and `Swap`, the seven config keys, the shared keystore and relay, the multi-domain simulation with I9 to I12, the 0.3 mutation pass.
**Acceptance tests:** none new.
**Out of scope:** Code changes other than a fix needed for a green run.
**Verification:** `kukulu_verify` with no files. `./scripts/preflight.sh --quick` and then `./scripts/soak.sh`, each in the background; preflight's last line `preflight: PASS`, soak exits 0. Log `Manual check: none; covered by ./scripts/preflight.sh`.
**Depends on:** P1-13

## Phase 2 — The network

### P2-01: Participant: one node per followed domain

**Goal:** Add `Domains`, which follows every domain of `participant.domains` with one node each over a shared keystore, with the 0.3 data directory layout and the 0.2 layout still readable.
**Files touched:** `crates/hw-participant/src/domains.rs`, `crates/hw-participant/src/lib.rs`, `crates/hw-participant/src/main.rs`, `crates/hw-participant/src/api.rs`, `crates/hw-participant/tests/domains.rs`.
**Design constraints:** SPEC 3.22, SPEC 4 (participant row), SPEC 5 (`participant.domains`, data directory paragraph), Decisions (participant structure). `parse_domains(spec, default_url) -> Result<Vec<DomainSpec>, String>` (`label=url` pairs, comma-separated; duplicate or empty labels refused; empty spec means one domain at `HW_SEQUENCER_URL` labelled by its genesis `domain_label`); public so the CLI can parse `HW_NETWORK` with it. `Domains { keystore, nodes: BTreeMap<DomainId, Participant>, labels: BTreeMap<String, DomainId> }` with `resolve(Option<&str>)` (label or 64-hex id; `None` resolves only when exactly one domain is followed; errors carry the label list), `node_mut(id)`, `summaries()` (label, `domain_id`, height, `state_digest`). Layout: `<data>/keystore/`, `<data>/<domain id hex>/` (its `batches.log`), `<data>/reassign.journal` (written in P2-03); a single-domain participant whose `<data>/batches.log` exists uses `<data>` as its domain directory. `main.rs` builds `Domains` (retrying until every sequencer answers), runs one poller thread per domain with its own `HttpLink`, and keeps `pump_resubmissions` per node. `api.rs` now holds `Arc<Mutex<Domains>>` and every existing handler resolves `None` (behaviour unchanged for one domain); `?domain=` comes in P2-02. No static holds a domain, URL or node (constraint `domain-not-a-global`).
**Acceptance tests:** `crates/hw-participant/tests/domains.rs`: `empty_participant_domains_follows_one_domain_as_before`, `two_domains_get_two_nodes_sharing_one_keystore`, `data_directory_has_one_subdirectory_per_domain`, `a_0_2_data_directory_is_read_without_migration`, `resolve_accepts_a_label_or_a_hex_id_and_refuses_ambiguity`, `duplicate_labels_are_refused`, `lanes_are_separate_per_domain`. Existing participant tests pass.
**Out of scope:** New routes (P2-02); reassignment (P2-03).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P1-07, P1-01

### P2-02: Participant API: domain selection, domains, links, registration relay

**Goal:** Add `?domain=` to every 0.2 route and the routes `GET /v1/domains`, `GET /v1/links`, `GET /v1/parties/{id}/registration` and `POST /v1/registrations`.
**Files touched:** `crates/hw-participant/src/api.rs`, `crates/hw-participant/tests/api.rs`, `docs/api.md`, `docs/guide/11-running-and-operating.md`.
**Design constraints:** SPEC 6.2 (first paragraph and table), Decisions (routes; question 4). Every 0.2 route keeps its path and meaning and takes `?domain=<label or hex id>`; when it needs a domain, none is given and several are followed, it answers 400 with `{ "error": …, "domains": [labels] }`. `GET /v1/domains`: one object per followed domain (`label`, `domain_id`, `height`, `state_digest`). `GET /v1/links?domain=`: one object per peer (`peer_id`, `ordering_pk` hex, `inbound` `any`/`pq-only`, `active`). `GET /v1/parties/{id}/registration`: the stored registration envelope as hex. `POST /v1/registrations?domain=` with `{ "registration": hex }`: relays it, answers the party id and submission receipt. Vocabulary protocol: each route under its heading in `docs/api.md` (as the 0.2 routes are) and named in the guide page.
**Acceptance tests:** `crates/hw-participant/tests/api.rs`: `every_0_2_route_accepts_a_domain_query`, `a_route_without_domain_on_two_domains_answers_400_with_the_labels`, `domains_route_lists_label_id_height_and_digest`, `links_route_reports_the_link_state`, `registration_export_and_relay_round_trip`. `crates/hw-cli/tests/api_doc.rs` and `guide.rs` pass.
**Out of scope:** Reassignment routes (P2-04); CLI.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-01

### P2-03: Reassignment orchestrator and journal

**Goal:** Drive a reassignment from start to a final state as a journaled state machine over `Domains`.
**Files touched:** `crates/hw-participant/src/reassign/mod.rs`, `crates/hw-participant/src/reassign/journal.rs`, `crates/hw-participant/src/domains.rs`, `crates/hw-participant/src/lib.rs`, `crates/hw-participant/tests/reassign.rs`.
**Design constraints:** SPEC 6.3, PROTO §15, SPEC 3.21 (the orchestrator never compares record times of two domains), Decisions (orchestrator). `JournalEntry { local_id, contract_id, from, to, party, state, unassign_submission, reassignment_id, evidence, assign_submissions, last_code }` with `state` one of `Started`, `Unassigned`, `Assigned`, `Refused`, `Reclaimed`, `Failed(code)`; the journal is `<data>/reassign.journal`, frames of `u32(len) || canonical entry` appended and fsynced, the last frame per `local_id` wins (in memory when there is no data directory). Before each submission the next state depends on, the entry is appended and fsynced. `start(contract_id, from, to, party)`: refuses when the contract is not active on `from`; journals `Started`, submits the `Unassign` on `from` through the 0.2 lane path (holder rule). `step()` after every applied batch: `Started` with the unassign accepted → build evidence from `from`'s log, compute the reassignment id, journal `Unassigned`, submit the `Assign` on `to`; rejected → `Failed(code)`. `Unassigned`: assign accepted → `Assigned`; `E_QUANTUM_DAY` → `Refused`; `E_REPLAY` → `Assigned` after confirming the contract is active on `to`, else stays with the code; other codes → stays `Unassigned` with `last_code` (pending). A link error on submit, or a submission not sequenced by its `max_sequencing_time` (judged by that domain's own record time), leaves the state and resubmits on a later step. `retry(local_id)` re-sends an assign rejected `E_UNKNOWN_PARTY`; nothing else retries it. `reclaim(reassignment_id, party)` on a `Refused` entry submits a `Reclaim` on `from` with the refusal's evidence from `to`, then `Reclaimed`; the orchestrator never reclaims on its own. `resume()`: `Started` looks for its unassign in `from`'s log before deciding; `Unassigned` submits the assign. Tests use two in-memory sequencers with links signed by test governance keys.
**Acceptance tests:** `crates/hw-participant/tests/reassign.rs`: `orchestrator_moves_a_contract_and_journals_every_state`, `journal_is_fsynced_before_each_submission_it_depends_on`, `rejected_unassign_records_failed_with_the_code`, `refused_assign_records_refused_and_never_reclaims_on_its_own`, `reclaim_on_request_records_reclaimed`, `resume_of_started_finds_the_unassign_in_the_log`, `resume_of_unassigned_submits_the_assign`, `replay_on_resume_counts_as_assigned_when_active_on_target`, `unknown_party_is_retried_only_when_asked`, `a_lost_assign_is_resubmitted_after_its_max_sequencing_time`.
**Out of scope:** Routes, the pause switch, the binary (P2-04).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-01, P1-06

### P2-04: Orchestrator routes, resume on start and the pause switch

**Goal:** Expose the orchestrator over `POST /v1/reassign`, `POST /v1/reclaim` and `GET /v1/reassignments`, resume journaled reassignments when the participant starts, and add `HW_DEBUG_REASSIGN_PAUSE`.
**Files touched:** `crates/hw-participant/src/api.rs`, `crates/hw-participant/src/main.rs`, `crates/hw-participant/src/debug.rs`, `crates/hw-participant/src/reassign/mod.rs`, `crates/hw-participant/tests/api.rs`, `crates/hw-participant/tests/reassign_restart.rs`, `docs/api.md`, `docs/guide/11-running-and-operating.md`.
**Design constraints:** SPEC 6.2 (table), SPEC 6.3, SPEC 5 (`reassign.wait_ms`, the debug switch), Decisions (orchestrator). `POST /v1/reassign` `{ contract_id, from, to, party }` starts the orchestrator and answers the journal entry once the unassign is in a batch or after `reassign.wait_ms` (then in state `Started`, which is pending, never abandoned). `POST /v1/reclaim` `{ reassignment_id, party }`. `GET /v1/reassignments?domain=`: `outbound` (reassignment id, contract id), `inbound` (reassignment id, `Assigned`/`Refused`) of that domain from the replayed state, and this participant's journal entries whose `from` or `to` is that domain, with their states in order. `main.rs` calls `resume()` after building `Domains` and `step()` after each applied batch. `HW_DEBUG_REASSIGN_PAUSE` is parsed in `debug.rs` beside `HW_DEBUG_DROP`; when `1`, an entry started by this process that reaches `Unassigned` (journal fsynced) stops the process before the assign is sent: it prints `hw-participant: paused by HW_DEBUG_REASSIGN_PAUSE after the unassign` and exits with status 75. Resumed entries never pause. In tests the exit is a callback. Vocabulary protocol for the three routes.
**Acceptance tests:** `crates/hw-participant/tests/api.rs`: `reassign_route_answers_the_journal_entry`, `reassign_route_answers_started_after_wait_ms`, `reclaim_route_reclaims_a_refused_reassignment`, `reassignments_route_lists_outbound_inbound_and_journal`. `crates/hw-participant/tests/reassign_restart.rs`: `pause_stops_before_the_assign_only_for_entries_started_in_this_process`, `restart_resumes_and_the_assign_is_accepted_exactly_once`.
**Out of scope:** CLI; compose.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-03, P2-02

### P2-05: hw CLI: --domain, domains, links, reassignments, register --relay

**Goal:** Give every ledger command of `hw` a `--domain` flag and add `hw domains`, `hw links`, `hw reassignments`, `hw party registration` and `hw register --relay`.
**Files touched:** `crates/hw-cli/src/network.rs`, `crates/hw-cli/src/commands.rs`, `crates/hw-cli/src/client.rs`, `crates/hw-cli/src/lib.rs`, `crates/hw-cli/tests/network_cli.rs`, `docs/guide/11-running-and-operating.md`.
**Design constraints:** SPEC 6.2 (CLI paragraph), SPEC 9 question 4. `ParticipantApi` gains `select_domain(Option<&str>)` (scopes later calls to `?domain=`) and default methods `domains`, `links`, `reassignments`, `reassign`, `reclaim`, `registration`, `relay_registration` that answer `ApiError::BadRequest("not supported by this participant: <method>")`, so existing adapters compile unchanged; `HttpParticipant` implements them. Every subcommand that calls a participant route needing a domain takes `--domain <label or hex>`. New: `hw domains --participant <url>` (one line per domain: label, id, height, digest); `hw links --participant <url> --domain <d>`; `hw reassignments --participant <url> --domain <d>`; `hw party registration --participant <url> --party <id> --out <file>` (raw canonical bytes); `hw register --participant <url> --domain <d> --relay <file>`. New command code lives in `network.rs`; `commands.rs` gets only the enum variants and dispatch. Vocabulary protocol for every new subcommand path. Tests run a participant router over loopback.
**Acceptance tests:** `crates/hw-cli/tests/network_cli.rs`: `domain_flag_reaches_every_participant_route`, `domains_prints_one_line_per_domain`, `links_prints_the_link_state`, `reassignments_prints_outbound_inbound_and_journal`, `register_relay_submits_the_exported_file_unchanged`. `guide.rs::hw_subcommands_in_the_guide_match_the_cli` passes.
**Out of scope:** `hw link`, `hw governance quantum-day` (P2-06); `hw reassign`, `hw reclaim` (P2-07).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-04

### P2-06: hw CLI: link and governance quantum-day --domains

**Goal:** Add `hw link` and `hw governance quantum-day --domains`, both signing with each domain's own governance keys.
**Files touched:** `crates/hw-cli/src/network.rs`, `crates/hw-cli/src/governance.rs`, `crates/hw-cli/src/commands.rs`, `crates/hw-cli/src/envnames.rs`, `crates/hw-cli/tests/network_cli.rs`, `crates/hw-cli/tests/governance.rs`, `docs/guide/11-running-and-operating.md`.
**Design constraints:** SPEC 6.2 (CLI paragraph), PROTO §14.2, §16, SPEC 3.21, Decisions (network naming). The network map is `--network <label=url,…>` or `HW_NETWORK` (parsed with `hw_participant::domains::parse_domains`); governance keys of domain `d` are read from `<--governance or HW_GOVERNANCE_DIR>/<d>/`. `hw link --domain <d> --peer <genesis file | sequencer url | label> [--inbound any|pq-only] [--unlink] [--sign <members>…] [--nonce <hex>]`: inbound defaults to `link.inbound`; signers default to the first `governance.threshold` members; the nonce is random unless given; submits to `d`'s sequencer, waits for the outcome in its batch feed, prints `link <d> -> <peer>: <outcome> height=<h>`; exit 0 only on `Accepted`. `hw governance quantum-day --domains <d1,d2,…> --effective <t | +ms> [--sign <members>…]`: one `QuantumDay` per domain, each approved only by that domain's members, one printed line per domain `<d>: <outcome> effective=<t> height=<h>`; exit 0 only when every record is accepted. `+ms` is read against the CLI host clock once and the same absolute value is sent to every domain. Put the signing logic in library functions the demo environments call too. Vocabulary protocol. Tests run in-process sequencers behind axum on loopback.
**Acceptance tests:** `crates/hw-cli/tests/network_cli.rs`: `link_collects_threshold_approvals_from_the_domain_directory`, `link_unlink_sends_active_false`, `link_peer_from_a_genesis_file_a_url_or_a_label`, `link_inbound_defaults_to_the_config_key`. `crates/hw-cli/tests/governance.rs`: `quantum_day_domains_submits_one_record_per_domain_signed_by_its_members`, `quantum_day_domains_exits_nonzero_if_any_record_is_rejected`.
**Out of scope:** Scenario code.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-05

### P2-07: hw CLI: reassign, reclaim and evidence verify with only a key

**Goal:** Add `hw reassign` with its exit contract and `hw reclaim`, and prove `hw evidence verify --ordering-pk` checks an unassign bundle offline.
**Files touched:** `crates/hw-cli/src/network.rs`, `crates/hw-cli/src/commands.rs`, `crates/hw-cli/tests/reassign_cli.rs`, `crates/hw-cli/tests/cli.rs`, `docs/guide/11-running-and-operating.md`.
**Design constraints:** SPEC 6.2 (CLI paragraph and exit contract), SPEC 7 (exit contracts tested against a broken fixture). `hw reassign --participant <url> --contract <id> --from <d> --to <d> --party <p>`: posts `/v1/reassign`, then polls `GET /v1/reassignments` for at most `reassign.wait_ms`; exits 0 only when the assign is `Accepted`; exits 3 when the unassign was accepted and the assign is pending or rejected, printing the reassignment id and the code (or `pending`); exits 1 otherwise. `hw reclaim --participant <url> --reassignment <id> --party <p>` prints the outcome; exit 0 on `Accepted`. `hw evidence verify --ordering-pk` already exists (SPEC 6.2 asks for it; record that it existed): add a test that it accepts an unassign bundle with only the source's ordering public key and no network. Vocabulary protocol. Tests use a stub participant on loopback that answers each case.
**Acceptance tests:** `crates/hw-cli/tests/reassign_cli.rs`: `reassign_exits_0_when_the_assign_is_accepted`, `reassign_exits_3_and_prints_the_id_when_the_assign_is_pending`, `reassign_exits_3_and_prints_the_code_when_the_assign_is_rejected`, `reassign_exits_1_when_the_unassign_is_rejected`, `reclaim_prints_the_outcome`. `crates/hw-cli/tests/cli.rs`: `evidence_verify_accepts_an_unassign_bundle_with_only_the_ordering_key`.
**Out of scope:** Scenario code.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-05

### P2-08: Network scenarios: topology, NetEnv and the runner

**Goal:** Let a scenario declare its topology and run against a network environment, with `hw demo --list` reporting the topology.
**Files touched:** `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/src/demo/net_env.rs`, `crates/hw-cli/src/demo/s01.rs` to `crates/hw-cli/src/demo/s12.rs`, `crates/hw-cli/src/demo/s20.rs`, `crates/hw-cli/src/commands.rs`, `crates/hw-cli/tests/demo_runner.rs`.
**Design constraints:** SPEC 6.5, Decisions (network scenarios). `Scenario` gains `topology: Topology` (`Single`, `Network`, `ComposeOnly`, printed `single`, `network`, `compose-only`) and `run` becomes `Run::Single(fn(&mut dyn DemoEnv, &mut Transcript))` or `Run::Network(fn(&mut dyn NetEnv, &mut Transcript))`; the existing scenarios change only their `scenario()` constructor (their behaviour and goldens do not change). `hw demo --list` prints `id\ttitle\ttopology`. The in-process runner skips `ComposeOnly` scenarios with the printed note `<id> runs over compose only` (not counted as run); naming one with `--in-process` is a usage error (exit 2). `net_env.rs`: `Domain { Coop, Bank, Main }` with `label()`; trait `NetEnv` with `participant(Who)`, `settle()`, `wait_ms`, `now_micros(Domain)`, `batches(Domain, from)`, `genesis(Domain)`, `submit_raw(Domain, &[u8])`, `escrow_secret`, `config`, `governance_keys(Domain)`, `schedule_quantum_day(Domain, effective, signers) -> Outcome`, `adversary()`, and default helpers `outcome_of(Domain, bytes)` and `submit_link(Domain, &DomainLink) -> Outcome`; a free function `establish_links(env)` links `coop`↔`main` and `bank`↔`main` in both directions with `Inbound::Any` (scenarios.md network preamble). Participant a follows `coop` and `main`, b `bank` and `main`, c `main`.
**Acceptance tests:** `crates/hw-cli/tests/demo_runner.rs`: `list_prints_the_topology_column`, `compose_only_scenarios_are_skipped_in_process_with_a_note`, `naming_a_compose_only_scenario_in_process_is_a_usage_error`, `single_topology_scenarios_are_unchanged`. `golden.rs` passes unchanged.
**Out of scope:** The environments themselves (P2-09, P2-11).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-06, P2-07

### P2-09: The in-process network environment

**Goal:** Implement `NetEnv` in process: three sequencers and three multi-domain participants in memory.
**Files touched:** `crates/hw-cli/src/demo/net_inproc.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/src/client.rs`, `crates/hw-cli/tests/net_inproc.rs`.
**Design constraints:** SPEC 6.5 ("an in-memory network of three domains built on the 0.2 in-process harness"), SPEC 3.21, 3.22, Decisions (network naming). `NetInProcEnv::new(settings)`: sequencers `coop`, `bank`, `main` (labels through `domain.label`), each with its own governance keys and clock; give each domain's clock a different start so no code can lean on equal record times; participants a, b, c as `Domains` over `InMemoryLink`s per the topology, escrow as the 0.2 in-process environment does; `settle` ticks every sequencer and syncs every node until nothing is pending, running the orchestrator's `step`. An in-process `ParticipantApi` adapter over `Arc<Mutex<Domains>>` implements the new methods of P2-05. The runner uses this environment for `Network` scenarios.
**Acceptance tests:** `crates/hw-cli/tests/net_inproc.rs`: `network_has_three_domains_with_distinct_ids_and_labels`, `participants_follow_the_documented_domains`, `establish_links_links_coop_and_bank_with_main_both_ways`, `a_reassignment_runs_end_to_end_in_process`, `a_quantum_day_is_scheduled_on_one_domain_only`.
**Out of scope:** Compose (P2-10, P2-11).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-08

### P2-10: deploy/compose.network.yaml and demo.sh topology selection

**Goal:** Add the network topology in compose and make `demo.sh` bring up the right topology per scenario, one at a time.
**Files touched:** `deploy/compose.network.yaml`, `scripts/demo.sh`, `crates/hw-cli/tests/demo_script.rs`, `crates/hw-crypto/tests/repo_docs.rs`.
**Design constraints:** SPEC 4 (network topology table, links not in genesis), SPEC 5 (every key forwarded by both compose files), SPEC 6.5 (one topology at a time; `all` runs S1 to S12 then the rest), SPEC 9 question 3. Services `sequencer-coop`, `sequencer-bank`, `sequencer-main` (each `HW_DOMAIN_LABEL`, its own data and governance volumes, governance initialised and made readable as in `compose.yaml`), `participant-a` (`HW_PARTICIPANT_DOMAINS=coop=http://sequencer-coop:7000,main=http://sequencer-main:7000`), `participant-b` (`bank`, `main`), `participant-c` (`main`), each with `restart: on-failure` (Decisions: S17), a shared escrow volume and healthchecks; `demo` with `HW_NETWORK` naming the three sequencers, the three participant URLs, every governance volume mounted at `/governance/<label>` and `HW_GOVERNANCE_DIR=/governance`. One bridge network; loopback-published ports with empty defaults as in `compose.yaml`. `x-hw-env` forwards every `Config` key, `HW_DEBUG_DROP` and `HW_DEBUG_REASSIGN_PAUSE`, empty by default. `demo.sh` reads the third column of `hw demo --list`: `single` uses `deploy/compose.yaml`, `network` and `compose-only` use `deploy/compose.network.yaml`; each scenario's stack is taken down (`down -v`) before the next comes up; the project name is derived from the checkout as now. Constraint `reassign-pause-only-in-s17`: no value of `1` for the pause switch in either compose file.
**Acceptance tests:** `crates/hw-cli/tests/demo_script.rs` (fake `docker`): `network_ids_use_the_network_compose_file`, `single_ids_use_the_0_1_compose_file`, `one_topology_is_up_at_a_time`, `all_runs_in_list_order`. `crates/hw-crypto/tests/repo_docs.rs`: `both_compose_files_forward_every_config_key`, `network_compose_has_the_three_domains_and_three_participants`.
**Out of scope:** The HTTP environment (P2-11); scenarios.
**Verification:** `kukulu_verify` with the files above. Bring the network stack up once by hand (`docker compose -f deploy/compose.network.yaml up -d --wait`), check `hw domains` on each participant, then `down -v`.
**Depends on:** P2-09

### P2-11: The network environment over HTTP

**Goal:** Implement `NetEnv` over compose, reading the network map, the participant URLs and the governance directories.
**Files touched:** `crates/hw-cli/src/demo/net_http_env.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/src/envnames.rs`, `crates/hw-cli/tests/net_http_env.rs`.
**Design constraints:** SPEC 6.5, Decisions (network naming), CLAUDE.md codebase notes (HTTP timeouts through `hw_sequencer::boot::http_timeout`). Environment names in `envnames.rs` (`HW_NETWORK` and its compose default). `settle` polls until every participant reports, for every domain it follows, the height of that domain's sequencer. Links and quantum days are signed with the governance keys under `/governance/<label>/` using the library functions of P2-06. The runner uses this environment for `Network` and `ComposeOnly` scenarios outside `--in-process`. Tests use stub servers on loopback only.
**Acceptance tests:** `crates/hw-cli/tests/net_http_env.rs`: `settles_when_every_participant_reaches_every_followed_head`, `reads_the_network_map`, `signs_links_with_the_domain_governance_directory`.
**Out of scope:** Scenarios.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-10

### P2-12: Scenario S13: one identity, three domains

**Goal:** Automate S13 with the adversary's cross-domain key reuse, its assertions, negative controls and golden.
**Files touched:** `crates/hw-cli/src/demo/s13.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-adversary/src/forge.rs`, `crates/hw-adversary/tests/core.rs`, `crates/hw-cli/tests/common/mod.rs`, `crates/hw-cli/tests/common/net.rs`, `crates/hw-cli/tests/negative_controls_net.rs`, `crates/hw-cli/tests/scenarios.rs`, `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/golden.rs`, `deploy/scenarios/S13.env`, `docs/transcripts/S13.txt`, `README.md`.
**Design constraints:** `docs/scenarios.md` network preamble and S13 (five `Expect:` lines, `S13-E1` to `S13-E5`); SPEC 4 (adversary row), 6.5. Follow the scenario protocol (network addendum), the golden protocol and the vocabulary protocol. This task creates `NetTamper` in `tests/common/net.rs` (declared from `tests/common/mod.rs`), the network counterpart of `Tamper`, wrapping `NetInProcEnv`, and `negative_controls_net.rs`. `hw_adversary::forge::cross_domain_reuse(…)` builds a submission for a lane on one domain signed with a key recovered from another domain's batch (keys only from the escrow file, constraint `adversary-no-keystore`). `S13.env`: `HW_ADVERSARY_ESCROW=true`. E1 registrations on `coop` and `main` accepted (the second is the same envelope, relayed) and the party id is equal, printed once; E2 the root signed exactly three times; E3 the `coop` delegation on `main` is `E_WRONG_DOMAIN`; E4 the `coop` submission on `main` byte for byte is `E_WRONG_DOMAIN`; E5 the adversary's submission on M's `main` lane is `E_COMMITMENT_MISMATCH`, with the printed note. Remove `S13` from `NOT_YET_BUILT`; golden row; README line; bless with `./scripts/bless-transcripts.sh S13`.
**Acceptance tests:** `crates/hw-cli/tests/scenarios.rs`: `scenario_s13_in_process`. `crates/hw-cli/tests/negative_controls_net.rs`: `negative_s13_e1` to `negative_s13_e5`, `untampered_network_wrapper_changes_nothing`. `crates/hw-adversary/tests/core.rs`: `cross_domain_reuse_signs_with_the_recovered_key`.
**Out of scope:** Other scenarios.
**Verification:** `kukulu_verify` with the files above (the compose demo runs S13 on the network topology against its golden).
**Depends on:** P2-11

### P2-13: Scenario S14: links are a governance decision

**Goal:** Automate S14 with its assertions, negative controls and golden.
**Files touched:** `crates/hw-cli/src/demo/s14.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/tests/common/net.rs`, `crates/hw-cli/tests/negative_controls_net.rs`, `crates/hw-cli/tests/scenarios.rs`, `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/golden.rs`, `docs/transcripts/S14.txt`, `README.md`.
**Design constraints:** `docs/scenarios.md` S14 (six `Expect:` lines, `S14-E1` to `S14-E6`). Follow the scenario protocol (network addendum), golden and vocabulary protocols. S14 starts with no links (do not call `establish_links`). E1 below-threshold link `E_GOVERNANCE`; E2 threshold met `Accepted` and the link state (as `hw links --domain coop` shows it, read through the participant API) lists `main` active with `Any`; E3 byte-for-byte resubmission `E_DUPLICATE`; E4 a link to `coop`'s own genesis `E_BAD_ARGS`; E5 unassign toward `bank` `E_UNKNOWN_DOMAIN` and the contract still active on `coop`; E6 unassign toward `main` accepted on `coop`, assign `E_UNKNOWN_DOMAIN` on `main` while `main` has no link for `coop`, then after `main` links `coop` the same assign `Accepted`. Remove `S14` from `NOT_YET_BUILT`; golden row; README line; bless S14.
**Acceptance tests:** `crates/hw-cli/tests/scenarios.rs`: `scenario_s14_in_process`. `crates/hw-cli/tests/negative_controls_net.rs`: `negative_s14_e1` to `negative_s14_e6`.
**Out of scope:** Other scenarios.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-12

### P2-14: Scenario S15: a contract moves to the shared domain

**Goal:** Automate S15 with its assertions, negative controls and golden.
**Files touched:** `crates/hw-cli/src/demo/s15.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/tests/common/net.rs`, `crates/hw-cli/tests/negative_controls_net.rs`, `crates/hw-cli/tests/scenarios.rs`, `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/golden.rs`, `docs/transcripts/S15.txt`, `README.md`.
**Design constraints:** `docs/scenarios.md` S15 (five `Expect:` lines). Scenario, golden and vocabulary protocols. The move uses the orchestrator through the participant API (what `hw reassign` calls). E1 unassign accepted on `coop`, the contract absent from `coop`'s store and present in its `outbound` (read through `GET /v1/reassignments`); E2 assign accepted on `main`, a, b and c report the same `main` digest, the id is unchanged; E3 the sizes of the canonical `Unassign` envelope, the evidence bundle and the `Assign` envelope are printed (stable values: `measured_count`) and each is positive and the `Assign` envelope larger than the bundle; E4 the unassign bundle verifies with `verify_evidence` and only `coop`'s ordering key; E5 M's `Transfer` to K on `main` is `Accepted`. Remove `S15` from `NOT_YET_BUILT`; golden row; README line; bless S15.
**Acceptance tests:** `scenario_s15_in_process`; `negative_s15_e1` to `negative_s15_e5`.
**Out of scope:** Other scenarios.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-13

### P2-15: Scenario S16: a reassignment cannot be forged, replayed or bent

**Goal:** Automate S16 with the adversary's forged evidence, its assertions, negative controls and golden.
**Files touched:** `crates/hw-cli/src/demo/s16.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-adversary/src/forge.rs`, `crates/hw-adversary/tests/core.rs`, `crates/hw-cli/tests/common/net.rs`, `crates/hw-cli/tests/negative_controls_net.rs`, `crates/hw-cli/tests/scenarios.rs`, `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/golden.rs`, `docs/transcripts/S16.txt`, `README.md`.
**Design constraints:** `docs/scenarios.md` S16 (eleven `Expect:` lines, `S16-E1` to `S16-E11`), SPEC 4 (adversary row). Scenario, golden and vocabulary protocols. Assigns that the orchestrator would not build are signed in the scenario with `hw_ledger::build` through the participant's authorize route, as 0.2 scenarios build raw submissions. `hw_adversary::forge::reattest_with_fresh_key(evidence, seed) -> Evidence` re-signs the header with a freshly generated ML-DSA-65 key, keeping the domain id. Assertions in the order of the `Expect:` lines: `E_CONTRACT_NOT_ACTIVE`; changed amount `E_BAD_EVIDENCE`; flipped attestation and flipped path node both `E_BAD_EVIDENCE`; evidence of a rejected unassign `E_BAD_EVIDENCE`; fresh-key evidence `E_BAD_EVIDENCE`; K's assign `E_AUTHORIZATION`; M's `Accepted`; again `E_REPLAY` and the contract once in `main`'s store; CU's unassign of M's other `Iou` `E_AUTHORIZATION`; a member's unassign of a `Proposal` `E_NOT_REASSIGNABLE`; an `Iou` whose issuer is unregistered on `main` gives `E_UNKNOWN_PARTY`, then after the issuer's registration is relayed the same assign is `Accepted`. Remove `S16` from `NOT_YET_BUILT`; golden row; README line; bless S16.
**Acceptance tests:** `scenario_s16_in_process`; `negative_s16_e1` to `negative_s16_e11`; `crates/hw-adversary/tests/core.rs`: `reattested_evidence_fails_under_the_genuine_key`.
**Out of scope:** Other scenarios.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-14

### P2-16: Scenario S18: a credit-union member settles with a bank customer

**Goal:** Automate S18 with its assertions, negative controls and golden.
**Files touched:** `crates/hw-cli/src/demo/s18.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/tests/common/net.rs`, `crates/hw-cli/tests/negative_controls_net.rs`, `crates/hw-cli/tests/scenarios.rs`, `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/golden.rs`, `docs/transcripts/S18.txt`, `README.md`.
**Design constraints:** `docs/scenarios.md` S18 (six `Expect:` lines). Scenario, golden and vocabulary protocols. E1 direct `coop`→`bank` is `E_UNKNOWN_DOMAIN`; E2 both reassignments to `main` accepted; E3 the `Swap` create (one submission authorized by M and K) and K's `Settle` accepted, K owns a CU-issued `Iou` and M a BK-issued one, each 100, both originals archived in the same transaction (same batch entry); E4 after BK's registration is relayed to `coop`, M's reassignment of the BK `Iou` to `coop` is accepted and active there; E5 per issuer the active `Iou` amounts summed over the three domains equal setup, with the table of active contracts per domain printed (stable lines only); E6 with fresh contracts, one leg transferred away before `Settle` makes `Settle` `E_CHOICE_FAILED` and neither leg moves. Remove `S18` from `NOT_YET_BUILT`; golden row; README line; bless S18.
**Acceptance tests:** `scenario_s18_in_process`; `negative_s18_e1` to `negative_s18_e6`.
**Out of scope:** Other scenarios.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-15

### P2-17: Scenario S19: domains reach quantum day at different times

**Goal:** Automate S19 with its assertions, negative controls and golden.
**Files touched:** `crates/hw-cli/src/demo/s19.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/tests/common/net.rs`, `crates/hw-cli/tests/negative_controls_net.rs`, `crates/hw-cli/tests/scenarios.rs`, `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/golden.rs`, `docs/transcripts/S19.txt`, `README.md`.
**Design constraints:** `docs/scenarios.md` S19 (eight `Expect:` lines), PROTO §16, SPEC 3.21. Scenario, golden and vocabulary protocols. Each domain's quantum day is scheduled and judged by that domain's record time only; a participant learns it is effective only from a batch at or after it (codebase note), so sequence a throwaway registration after the effective time. The multi-domain proposal uses the same library function as `hw governance quantum-day --domains`. E1 unassign accepted on `coop`, assign `E_QUANTUM_DAY` on `main`, `Refused` in `main`'s reassignments; E2 the same assign again `E_REPLAY`; E3 reclaim accepted and `coop`'s digest equals its value before the unassign; E4 the second reclaim `E_CONTRACT_NOT_ACTIVE`, and an `E_UNKNOWN_PARTY` assign's evidence as a reclaim `E_BAD_EVIDENCE`; E5 static unassign and assign both accepted; E6 static unassign accepted, chain assign `E_QUANTUM_DAY` with `Refused`, reclaim accepted and the contract active on `coop` only; E7 one accepted record per domain for `coop` and `bank`, each signed only by its members, and after the time a classical submission is `E_QUANTUM_DAY` on all three; E8 on each domain the digest immediately before and after its effective time is equal. Remove `S19` from `NOT_YET_BUILT`; golden row; README line; bless S19.
**Acceptance tests:** `scenario_s19_in_process`; `negative_s19_e1` to `negative_s19_e8`.
**Out of scope:** Other scenarios.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-16

### P2-18: Scenario S21: a contract left in transit

**Goal:** Automate S21, whose verdict shows a known limitation, with its assertions, negative controls and golden.
**Files touched:** `crates/hw-cli/src/demo/s21.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/src/demo/transcript.rs`, `crates/hw-cli/tests/common/net.rs`, `crates/hw-cli/tests/negative_controls_net.rs`, `crates/hw-cli/tests/scenarios.rs`, `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/golden.rs`, `docs/transcripts/S21.txt`, `README.md`.
**Design constraints:** `docs/scenarios.md` S21 (three `Expect:` lines), PROTO §15.5, SPEC 2 (no task may make the limitation go away), constraint `honest-transcript` (the verdict sentence lives in `transcript.rs`). Add `known_limitation_verdict()` beside `known_gap_verdict()` and use the same mechanism S12 uses, so the verdict line reads exactly `[S21] PASS known limitation demonstrated: a contract waits in transit while its target refuses the link`. E1 after `main` unlinks `coop`, the assign is `E_UNKNOWN_DOMAIN`, the contract is active on no domain, and `coop`'s reassignments show it outbound; E2 the rejected assign presented as a reclaim on `coop` is `E_BAD_EVIDENCE`; E3 after `main` relinks `coop` the assign is `Accepted`. Remove `S21` from `NOT_YET_BUILT` (only `S17` remains); golden row; README line; bless S21.
**Acceptance tests:** `scenario_s21_in_process`; `s21_verdict_line_is_the_known_limitation_sentence`; `negative_s21_e1` to `negative_s21_e3`. `readme.rs` checks the S21 verdict sentence is in the README.
**Out of scope:** Other scenarios.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-17

### P2-19: Scenario S17: the participant finishes what it started (compose only)

**Goal:** Automate S17 over compose, with checks that run on recorded observations, negative controls on a committed recording, and a golden blessed from a compose run.
**Files touched:** `crates/hw-cli/src/demo/s17.rs`, `crates/hw-cli/src/demo/mod.rs`, `crates/hw-cli/tests/negative_controls_net.rs`, `crates/hw-cli/tests/fixtures/S17.observations.json`, `crates/hw-cli/tests/coverage.rs`, `crates/hw-cli/tests/golden.rs`, `deploy/scenarios/S17.env`, `docs/transcripts/S17.txt`, `README.md`.
**Design constraints:** `docs/scenarios.md` S17 (two `Expect:` lines), SPEC 6.5 (compose only), Decisions (S17). `S17.env`: `HW_DEBUG_REASSIGN_PAUSE=1` (the only place it is `1`). The scenario is `ComposeOnly`: it starts `hw reassign`'s route on participant a (the request may fail when the process exits; tolerate that), waits until participant a is healthy again (compose restarts it), polls `GET /v1/reassignments` until the entry is final, and collects `Observations` (journal states in order, assign outcomes and their count on `main`, the domains where the contract is active). A pure `judge(&Observations, &mut Transcript)` makes the assertions: E1 the assign is `Accepted` exactly once on `main` after the restart; E2 the contract is active on `main` and on no other domain, journal states printed in order. The scenario writes `S17.observations.json` beside its transcript. Golden: run `./scripts/demo.sh S17` (it writes `out/transcripts/S17.norm.txt` and fails for want of a golden), then `./scripts/bless-transcripts.sh --from out/transcripts S17`, then `./scripts/demo.sh S17` passes. Copy that run's `S17.observations.json` to the test fixture. `negative_s17_e1` and `negative_s17_e2` alter one observed value and check `judge` fails exactly that assertion. `coverage.rs`: delete `NOT_YET_BUILT` and its test and add `every_scenario_in_scenarios_md_is_registered`; for `ComposeOnly` scenarios the "assertion holds" check reads the golden (`[S17] assert S17-E<k> held` lines). `golden.rs` skips compose-only scenarios in its in-process comparisons. README line.
**Acceptance tests:** `crates/hw-cli/tests/negative_controls_net.rs`: `negative_s17_e1`, `negative_s17_e2`. `crates/hw-cli/tests/coverage.rs`: `every_scenario_in_scenarios_md_is_registered`, `every_assertion_holds_in_a_passing_structured_transcript` (covers S17 through its golden). All 97 `Expect:` ids have an assertion and a control.
**Out of scope:** An in-process S17.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-18, P2-04

### P2-20: smoke.sh checks the network topology

**Goal:** After the 0.1 smoke, bring up the network topology and check `GET /v1/domains` on each participant.
**Files touched:** `scripts/smoke.sh`, `crates/hw-cli/tests/smoke_script.rs`.
**Design constraints:** SPEC 7 (`smoke.sh` sentence). Script protocol. A second project (`<base>-smoke-net`) with `deploy/compose.network.yaml`; `hw domains --participant <url>` on a, b and c must list exactly `coop,main`, `bank,main` and `main`; the network stack is taken down in the exit trap whatever happens; waits bounded by the existing `SMOKE_POLLS`/`SMOKE_PAUSE`.
**Acceptance tests:** `crates/hw-cli/tests/smoke_script.rs` (fake `docker` and `hw`): `network_topology_is_checked_after_the_0_1_one`, `fails_when_a_participant_lacks_a_followed_domain`, `network_stack_is_taken_down_on_failure`.
**Out of scope:** Reassignment in smoke.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-10, P2-05

### P2-21: recovery.sh: reassignment across restarts

**Goal:** Add two recovery cases on the network topology: S17's participant restart, and sequencer `main` restarting between unassign and assign.
**Files touched:** `scripts/recovery.sh`, `crates/hw-cli/tests/recovery_script.rs`.
**Design constraints:** SPEC 6.3 (last paragraph). Script protocol. Case 1: stack up with `--env-file deploy/scenarios/S17.env`, links established with `hw link`, an `Iou` issued on `coop`, `hw reassign` (exit 3 or a dropped connection accepted), wait for participant a to come back, poll `hw reassignments --domain main` until `Assigned`; assert the contract is active on `main` only and the assign was accepted exactly once. Case 2, without the pause: stop `sequencer-main`, start a reassignment (unassign accepted on `coop`, assign pending), start `sequencer-main` again, and wait until `Assigned`; same assertions. Each case in its own project, taken down in the exit trap. Waits bounded by `RECOVERY_POLLS`/`RECOVERY_PAUSE`.
**Acceptance tests:** `crates/hw-cli/tests/recovery_script.rs` (fake `docker` and `hw`): `runs_the_participant_restart_reassignment_case`, `runs_the_main_sequencer_restart_case`, `fails_when_the_contract_is_active_on_two_domains`, `fails_when_the_assign_is_accepted_twice`, `network_stacks_are_taken_down_on_failure`.
**Out of scope:** Other recovery cases.
**Verification:** `kukulu_verify` with the files above (runs `recovery.sh` for real).
**Depends on:** P2-19, P2-07

### P2-22: Phase 2 end: preflight green, push

**Goal:** Close Phase 2: full verify green, `./scripts/preflight.sh` green, changelog extended, branch pushed.
**Files touched:** `CHANGELOG.md`.
**Design constraints:** SPEC 8 Phase 2 "Ends with". Phase-end and background-run protocols. Add to `## [0.3.0]` bullets for: `Domains` and the data layout, the new routes, the new `hw` commands, the orchestrator and journal, `compose.network.yaml`, S13 to S19 and S21, the adversary additions, the smoke and recovery additions. Check the S1 to S12 goldens are unchanged as in P0-11.
**Acceptance tests:** none new.
**Out of scope:** Code changes other than a fix needed for a green run.
**Verification:** `kukulu_verify` with no files. `./scripts/preflight.sh` in the background; last line `preflight: PASS`. Log `Manual check: none; covered by ./scripts/preflight.sh`.
**Depends on:** P2-21

## Phase 3 — Numbers and claims

### P3-01: Reassignment sizes

**Goal:** Measure the canonical sizes of the 0.3 records on a P-256 and an ML-DSA-44 lane and gate them exactly.
**Files touched:** `crates/hw-bench/src/reassign_sizes.rs`, `crates/hw-bench/src/lib.rs`, `crates/hw-bench/src/main.rs`, `crates/hw-bench/src/model.rs`, `crates/hw-bench/src/report.rs`, `crates/hw-bench/tests/reassign_sizes.rs`, `docs/bench/thresholds.toml`.
**Design constraints:** SPEC 6.7 (sizes bullet). Static measurement (part of the `static` step, quick and full): the canonical `DomainLink` record (with the threshold of approvals), the `Unassign` envelope, the evidence bundle of an unassign in batches of 1, 16 and 256 entries, the `Assign` envelope and the `Reclaim` envelope, each for a `p256` lane and an `ml-dsa-44` lane, and the share of the `Assign` envelope that is the ML-DSA-65 attestation (parts per million). Keys `reassign_sizes.<lane>.<record>_bytes`, `reassign_sizes.<lane>.evidence_<n>_bytes`, `reassign_sizes.<lane>.assign_attestation_share_ppm`, resolvable by `hw_cli::benchkeys`. Write them into `[sizes]` with `hw-bench thresholds --only reassign_sizes.` from a quick run. Each size must equal its value across two runs (sizes are deterministic).
**Acceptance tests:** `crates/hw-bench/tests/reassign_sizes.rs`: `every_reassignment_size_is_measured_for_both_lanes`, `sizes_are_identical_across_runs`, `evidence_grows_with_the_batch_size`, `attestation_share_is_printed`. `hw-bench check` passes.
**Out of scope:** Throughput.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P1-06

### P3-02: Reassignment round-trip benchmark

**Goal:** Measure reassignment round trips per second and the p50 and p99 of unassign-submitted to assign-accepted, `coop` to `main`.
**Files touched:** `crates/hw-bench/src/reassign.rs`, `crates/hw-bench/src/lib.rs`, `crates/hw-bench/src/main.rs`, `crates/hw-bench/src/model.rs`, `crates/hw-bench/src/report.rs`, `crates/hw-bench/src/sweeps.rs`, `deploy/compose.bench.yaml`, `scripts/bench.sh`, `crates/hw-bench/tests/reassign.rs`, `crates/hw-bench/tests/bench_script.rs`.
**Design constraints:** SPEC 6.7 (reassignment bullet, last sentence), SPEC 3.21 (latency from the benchmark's wall clock, never from two domains' record times). `compose.bench.yaml` gains `sequencer-coop`, `sequencer-main` and a participant following both, behind a `network` profile, so the 0.2 measurements run unchanged. The measurement issues `bench.reassign_count` contracts on `coop`, links the domains, and drives `POST /v1/reassign` at the default batch interval; keys `reassign.coop-main.round_trips_per_second`, `.p50_ms`, `.p99_ms`. In `--quick` the count is divided by a constant in `sweeps.rs`. `bench.sh` brings the profile up only for this step. Script protocol for the `bench.sh` change.
**Acceptance tests:** `crates/hw-bench/tests/reassign.rs` (in-process rig): `reassign_measurement_reports_rate_p50_and_p99`, `latency_uses_the_wall_clock`. `crates/hw-bench/tests/bench_script.rs`: `network_profile_is_started_only_for_the_reassign_step`.
**Out of scope:** Tuning the count (P3-05).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-04, P3-01

### P3-03: Domain scaling benchmark

**Goal:** Measure aggregate accepted transactions per second with 1, 2 and 3 domains on one host under the 0.2 end-to-end workload.
**Files touched:** `crates/hw-bench/src/domain_scaling.rs`, `crates/hw-bench/src/lib.rs`, `crates/hw-bench/src/main.rs`, `crates/hw-bench/src/model.rs`, `crates/hw-bench/src/report.rs`, `deploy/compose.bench.yaml`, `scripts/bench.sh`, `crates/hw-bench/tests/domain_scaling.rs`, `crates/hw-bench/tests/bench_script.rs`.
**Design constraints:** SPEC 6.7 (domain scaling bullet), SPEC 6.8 (the one driver of P0-09, unchanged parameters). For each count in `bench.domain_sweep`, run the e2e driver against that many sequencers (one participant set per domain) and sum accepted transactions per second; keys `domains.<n>.tps`. The results table states the core count from the machine description and says in words that domains on one host share its cores, so the number is a floor on what separate hosts would give, not a prediction.
**Acceptance tests:** `crates/hw-bench/tests/domain_scaling.rs`: `one_row_per_domain_count_in_the_sweep`, `rows_use_the_shared_driver_parameters`, `table_states_the_cores_and_the_shared_core_caveat`.
**Out of scope:** Separate hosts.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P3-02, P0-09

### P3-04: Accumulating authorization benchmark

**Goal:** Measure the total envelope bytes and wall time of a complete 2-of-3 and 5-of-7 round.
**Files touched:** `crates/hw-bench/src/accumulating.rs`, `crates/hw-bench/src/lib.rs`, `crates/hw-bench/src/main.rs`, `crates/hw-bench/src/model.rs`, `crates/hw-bench/src/report.rs`, `crates/hw-bench/tests/accumulating.rs`, `docs/bench/thresholds.toml`.
**Design constraints:** SPEC 6.4 (benchmark row), SPEC 6.7 (last bullet). In process: a round is `Propose`, k `Approve`s and `Execute` on `p256` lanes against an existing `Treasury` (the create is reported separately). Keys `accumulating.<k>-of-<n>.envelope_bytes` (exact; into `[sizes]` with `--only accumulating.`) and `accumulating.<k>-of-<n>.wall_ms` (a timing).
**Acceptance tests:** `crates/hw-bench/tests/accumulating.rs`: `two_of_three_and_five_of_seven_rounds_are_measured`, `round_bytes_are_identical_across_runs`, `round_bytes_grow_with_k`.
**Out of scope:** Threshold signatures (none exist).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P0-06

### P3-05: Tuning: bench.reassign_count

**Goal:** Tune `bench.reassign_count` so the full reassignment measurement takes about a minute.
**Files touched:** `docs/tuning/reassign-count.md`, and `crates/hw-types/src/config.rs` with `crates/hw-types/tests/config_defaults.rs` only if the rule changes the default.
**Design constraints:** SPEC 5 (⚠️ `bench.reassign_count`, default 200). Follow the tuning protocol in CLAUDE.md. Before: the full reassignment step at 200 (three runs, wall time and the three keys). After: `HW_BENCH_REASSIGN_COUNT` at 100 and 400. Rule: choose the value among the three whose median wall time is closest to 60 s, unless its p99 varies by more than 20 % across its three runs, in which case take the next larger value. Table in `docs/tuning/reassign-count.md`.
**Acceptance tests:** `config_defaults.rs` passes (and asserts the new default if changed).
**Out of scope:** Any other key.
**Verification:** `kukulu_verify` with the files above. Measurements in the background.
**Depends on:** P3-02

### P3-06: Tuning: reassign.wait_ms

**Goal:** Tune `reassign.wait_ms` against measured unassign sequencing latency.
**Files touched:** `docs/tuning/reassign-wait.md`, and `crates/hw-types/src/config.rs` with `crates/hw-types/tests/config_defaults.rs` only if the rule changes the default.
**Design constraints:** SPEC 5 (⚠️ `reassign.wait_ms`, default 5000). Tuning protocol. Before: with the default, 50 reassignments over the network compose stack; record the time from `POST /v1/reassign` to the answer and how many answered `Started`. After: the same with `HW_BATCH_INTERVAL_MS=1000` (the widest interval a scenario uses) and with `HW_REASSIGN_WAIT_MS` at 2000 and 10000. Rule: the default is kept if, at both batch intervals, it is at least three times the p99 of unassign-to-batch latency; otherwise the default becomes the next multiple of 1000 ms above three times the larger p99.
**Acceptance tests:** `config_defaults.rs` passes.
**Out of scope:** Any other key.
**Verification:** `kukulu_verify` with the files above. Measurements in the background; compose taken down after each.
**Depends on:** P2-04

### P3-07: Tuning: limits.max_record_bytes

**Goal:** Record the measured `Reclaim` envelope size on an ML-DSA-44 lane against `limits.max_record_bytes` and add the claim SPEC 5 asks for if the default was raised.
**Files touched:** `docs/tuning/record-bytes.md`, `docs/CLAIMS.md`, and `crates/hw-types/src/config.rs` with `crates/hw-types/tests/config_defaults.rs` only if the rule changes the default.
**Design constraints:** SPEC 5 (record-size paragraph). Tuning protocol. Before and after: the sizes of `reassign_sizes.ml-dsa-44.reclaim_bytes` and the largest record of S13 to S21 against the default (and against the default P1-06 left). Rule: if the default is below the measured `Reclaim` size, raise it to the next power of two above twice that size (P1-06 may already have done so; then record it). If raised, add a claim stating the measured size and the new default, evidenced by the size key.
**Acceptance tests:** `crates/hw-cli/tests/claims.rs` passes.
**Out of scope:** Other limits.
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P3-01

### P3-08: Evidence run and baselines for the 0.3 measurements

**Goal:** Run `evidence.sh`, write baselines for every new key only, and regenerate `docs/bench/RESULTS.md`.
**Files touched:** `docs/bench/thresholds.toml`, `docs/bench/RESULTS.md`.
**Design constraints:** SPEC 6.7 (median of three runs through `evidence.sh`), Decisions (benchmarks). Background-run protocol: `./scripts/evidence.sh` (no `--write-baselines`), log `out/logs/P3-08-evidence.log`. Then `hw-bench thresholds --only` for `reassign_sizes.`, `accumulating.` (`[sizes]`), `reassign.`, `domains.` (`[full]`, `[timings]`), and `[quick]` for the same throughput prefixes from three `./scripts/bench.sh --quick` runs reduced with `hw-bench median`. Every other key stays as it was. `RESULTS.md` as `evidence.sh` wrote it.
**Acceptance tests:** `hw-bench check` passes; `crates/hw-cli/tests/claims.rs` passes.
**Out of scope:** Claims (P3-09).
**Verification:** `kukulu_verify` with the files above. Commit body: wall time and last line of the evidence run.
**Depends on:** P3-03, P3-04, P3-05, P3-06, P3-07

### P3-09: Claims C-39 on, C-36 superseded, the storyboard sentence

**Goal:** Add a claim for every new 0.3 property and number, retire C-36 by supersession, add the limitation claims for PROTO §13's additions, and correct the storyboard's limits sentence.
**Files touched:** `docs/CLAIMS.md`, `crates/hw-cli/tests/claims.rs`, `docs/video/storyboard.toml`.
**Design constraints:** SPEC 6.9, SPEC 3.17 (narration has no digit, one line; constraints `no-digits-in-narration`, `narration-on-one-line`), SPEC 2 (the storyboard is not extended). Claims from C-39, each tied to a test, an assertion id or a bench key: one identity across domains (S13), keys bound to one domain (S13-E5), links by governance (S14), reassignment provable by the source attestation (S15-E4 and a ledger test), forgery and replay rejected (S16), restart completes (S17), settlement across tributaries (S18), staggered quantum day (S19), accumulating authorization (S20), the in-transit limitation (S21), invariants I9 to I12 (the fixed-seed test), and every new size and measurement key. Limitation claims, one per PROTO §13 addition (peer history, in transit, ordering-key rotation, bookkeeping pruning), evidenced by `readme_states_every_protocol_section_13_limitation`. C-36's `kind` cell becomes `superseded by C-nn` naming the new reassignment claim; `claims.rs` accepts that kind, checks the named claim exists and is not itself superseded, and keeps checking the row's evidence. Storyboard: in the `limits` scene replace "There is no payload confidentiality or cross-domain reassignment." with a sentence stating only what PROTO §13 still says (no payload confidentiality inside a domain); `hw tour check` must pass.
**Acceptance tests:** `crates/hw-cli/tests/claims.rs`: existing tests plus `a_superseded_claim_names_a_live_claim`, `every_0_3_scenario_has_a_claim`. `crates/hw-cli/tests/tour_check.rs` passes.
**Out of scope:** README numbers (P3-10).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P3-08

### P3-10: README and API reference for the network

**Goal:** Describe the network topology and how to run S18 in the README, and review `docs/api.md` for every 0.3 route.
**Files touched:** `README.md`, `crates/hw-cli/tests/readme.rs`, `docs/api.md`.
**Design constraints:** SPEC 6.9, SPEC 6.2, SPEC 3.17 (every README number carries `<!-- claim: C-nn -->`), CLAUDE.md reviewer rule on naming no network or company. README: a section on the network topology (three domains, three participants, links set by the demo runner) and the commands to bring it up and run S18 (`./scripts/demo.sh S18`, and the `hw` commands for a manual walk-through); 0.3 numbers with claim ids. `docs/api.md`: every route of SPEC 6.2's table and the two relay routes with request and answer fields as the handlers have them, the `?domain=` rule and its 400 answer. `readme.rs`: `readme_describes_the_network_topology_and_s18`.
**Acceptance tests:** `crates/hw-cli/tests/readme.rs`: all, plus `readme_describes_the_network_topology_and_s18`. `crates/hw-cli/tests/api_doc.rs` passes.
**Out of scope:** The guide (Phase 4).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P3-09

### P3-11: Phase 3 end: preflight with the benchmark, push

**Goal:** Close Phase 3: full verify green, `./scripts/preflight.sh --bench` green, changelog extended, branch pushed.
**Files touched:** `CHANGELOG.md`.
**Design constraints:** SPEC 8 Phase 3 "Ends with". Phase-end and background-run protocols. Add to `## [0.3.0]` bullets for the new measurements, the three tuning results (say where SPEC 5's table now disagrees), the claims and the README and API updates.
**Acceptance tests:** none new.
**Out of scope:** Code changes other than a fix needed for a green run.
**Verification:** `kukulu_verify` with no files. `./scripts/preflight.sh --bench` in the background; last line `preflight: PASS`. Log `Manual check: none; covered by ./scripts/preflight.sh`.
**Depends on:** P3-10

## Phase 4 — Guide, figures, spike

### P4-01: Guide skeleton for 0.3: pages, flows, names, glossary, code map

**Goal:** Register the five new guide pages and five new flows in the guide test, add the new diagram names, glossary terms and code-map rows, and create each new page with its heading, paragraph and required flow diagrams.
**Files touched:** `crates/hw-cli/tests/guide.rs`, `docs/guide/17-domains-and-links.md`, `docs/guide/18-reassignment.md`, `docs/guide/19-quantum-day-across-domains.md`, `docs/guide/20-accumulating-authorization.md`, `docs/guide/21-running-the-network.md`, `docs/guide/02-actors.md`, `docs/guide/glossary.md`, `docs/guide/12-code-map.md`, `docs/guide/README.md`.
**Design constraints:** SPEC 6.10, Decisions (network naming). Follow the guide page protocol in CLAUDE.md. `guide.rs`: `PAGES` gains the five names, `FLOWS` the five ids, the diagram-name list the ten new lifelines; delete `PENDING_GUIDE_SECTIONS` and its test so every PROTO §14 to §16 heading must be cited and mapped. Each new page: one `# ` heading (no working name) and one paragraph saying what it covers and citing its PROTO sections; then its required flows, each a correct `sequenceDiagram` after `<!-- flow: <id> -->` (page 17 `link-establishment`; page 18 `reassignment` and `reassignment-refused-reclaim`; page 20 `accumulating-authorization-round`; page 21 `cross-domain-settlement`); the wave fills in the rest. `02-actors.md`: the domains, their ordering services, governance groups and the participants of the network, and the new names in `## Names used in diagrams`. `glossary.md`: domain, tributary domain, shared domain, domain link, peer, reassignment, unassign, assign, reclaim, in transit, reassigners, accumulating authorization, inbound policy, journal. `12-code-map.md`: a row for every heading of PROTO §14 to §16 naming a real file and function (`links.rs`, `reassign.rs`, the orchestrator). `README.md` (guide index): links to the five pages in reading order. Check each touched page with `./scripts/check-docs.sh <file>`.
**Acceptance tests:** every test of `crates/hw-cli/tests/guide.rs` passes with the lists extended and the pending list gone.
**Out of scope:** Full page content (P4-02 to P4-09).
**Verification:** `kukulu_verify` with the files above.
**Depends on:** P2-04, P1-06

### P4-02: Guide page: domains and links

**Goal:** Write `docs/guide/17-domains-and-links.md` in full.
**Files touched:** `docs/guide/17-domains-and-links.md`
**Design constraints:** SPEC 6.10, PROTO §14. Guide page protocol (in short: reference style; first paragraph cites `PROTO §n`; codes, tags, keys, routes and commands in backticks as the code has them; lifelines from `02-actors.md`; bold only for a term's first use; no network, company or production ledger named; nothing the protocol does not state; numbers from the code or a claim id). Stream protocol: touch only this file. Content: what a domain is, tributary and shared domains, one identity on every domain and lanes bound to one, the `DomainLink` record field by field and its signing input, the five acceptance conditions with their codes and the test named after each (`link_rule_<n>_…`), replacement and unlinking, one-directional links, and what a link means (§14.3) as a stated trust. Keep the `link-establishment` flow; add a `flowchart` of the network topology.
**Acceptance tests:** the checks of `crates/hw-cli/tests/guide.rs` pass with this page.
**Out of scope:** Any other file.
**Verification:** `kukulu_verify` with the file above; `./scripts/check-docs.sh docs/guide/17-domains-and-links.md` passes.
**Depends on:** P4-01
**Stream:** guide

### P4-03: Guide page: reassignment

**Goal:** Write `docs/guide/18-reassignment.md` in full.
**Files touched:** `docs/guide/18-reassignment.md`
**Design constraints:** SPEC 6.10, PROTO §15. Guide page protocol (restated in short in P4-02). Stream protocol. Content: `contract_digest` and `reassignment_id`; the `outbound` and `inbound` maps and why they are outside `state_digest`; Unassign, Assign and Reclaim step by step, each step with its code and the test named after it (`unassign_step_…`, `assign_step_…`, `reclaim_step_…`, copied from `crates/hw-ledger/tests/`); which rejections decide nothing; why it is safe (§15.4) and the in-transit limitation (§15.5, S21); the orchestrator's journal states and its resume rule (S17); the exit contract of `hw reassign`. Keep both required flows; add a `stateDiagram-v2` of the journal states.
**Acceptance tests:** the checks of `guide.rs` pass with this page.
**Out of scope:** Any other file.
**Verification:** `kukulu_verify` with the file above; `./scripts/check-docs.sh docs/guide/18-reassignment.md` passes.
**Depends on:** P4-01
**Stream:** guide

### P4-04: Guide page: quantum day across domains

**Goal:** Write `docs/guide/19-quantum-day-across-domains.md` in full.
**Files touched:** `docs/guide/19-quantum-day-across-domains.md`
**Design constraints:** SPEC 6.10, PROTO §16, §15.2 step 6, §6.1 rule 11. Guide page protocol; stream protocol. Content: each domain's own quantum day and governance; why no rule compares two domains' clocks; the `Assign` exemption from rule 11 and the step 6 refusal with its recorded `Refused`; the reclaim-and-move-again path from a `Static` lane (S19); `PqOnly` links; `hw governance quantum-day --domains` and what it does and does not coordinate. A `sequenceDiagram` of S19's refused assign and reclaim may reuse lifelines only.
**Acceptance tests:** the checks of `guide.rs` pass with this page.
**Out of scope:** Any other file.
**Verification:** `kukulu_verify` with the file above; `./scripts/check-docs.sh docs/guide/19-quantum-day-across-domains.md` passes.
**Depends on:** P4-01
**Stream:** guide

### P4-05: Guide page: accumulating authorization

**Goal:** Write `docs/guide/20-accumulating-authorization.md` in full.
**Files touched:** `docs/guide/20-accumulating-authorization.md`
**Design constraints:** SPEC 6.4, 6.10, PROTO §10. Guide page protocol; stream protocol. Content: the pattern by name; a walk through S20's contract ids step by step (taken from `docs/transcripts/S20.txt`, tokens explained); `Renew` and its two conditions with their test names; what the pattern gives that a threshold signature does not (each approval separately ordered, time-stamped and provable; members on different lane algorithms; no key ceremony) and what it costs (one transaction per approver; the approval set is public to the domain); the 2-of-3 and 5-of-7 measurements by claim id.
**Acceptance tests:** the checks of `guide.rs` pass with this page.
**Out of scope:** Any other file.
**Verification:** `kukulu_verify` with the file above; `./scripts/check-docs.sh docs/guide/20-accumulating-authorization.md` passes.
**Depends on:** P4-01
**Stream:** guide

### P4-06: Guide page: running the network

**Goal:** Write `docs/guide/21-running-the-network.md` in full.
**Files touched:** `docs/guide/21-running-the-network.md`
**Design constraints:** SPEC 4 (network topology), SPEC 5, SPEC 6.2, 6.5, 7. Guide page protocol; stream protocol. Content: `deploy/compose.network.yaml` service by service; `participant.domains`, `HW_NETWORK` and the governance directories; the participant data directory layout and 0.2 compatibility; establishing links with `hw link`; running S13 to S21 with `./scripts/demo.sh`; the commands `hw domains`, `hw links`, `hw reassign`, `hw reassignments`, `hw reclaim`, `hw register` and `hw governance quantum-day`; `smoke.sh` and `recovery.sh` coverage of the network; the S18 settlement walked through with the `cross-domain-settlement` flow kept.
**Acceptance tests:** the checks of `guide.rs` pass with this page.
**Out of scope:** Any other file.
**Verification:** `kukulu_verify` with the file above; `./scripts/check-docs.sh docs/guide/21-running-the-network.md` passes.
**Depends on:** P4-01
**Stream:** guide

### P4-07: Guide: protocol pages updated for 0.3

**Goal:** Update the protocol pages where 0.3 changes a fact.
**Files touched:** `docs/guide/05-submissions.md`, `docs/guide/06-ordering-and-evidence.md`, `docs/guide/07-contracts.md`, `docs/guide/08-quantum-day.md`
**Design constraints:** SPEC 6.10 (list of pages to update). Guide page protocol; stream protocol. `05`: the three new commands, rule 11's exemption for `Assign`, rule 12 on the moved contract, the 28 codes with causes. `06`: record time per domain, evidence as the cross-domain proof, link records in batches. `07`: `reassigners`, `Swap`, `Renew` and the pointer to page 20. `08`: the quantum day is per domain, with a pointer to page 19. Only facts that changed; no rewrite of what still holds.
**Acceptance tests:** the checks of `guide.rs` pass.
**Out of scope:** Any other file.
**Verification:** `kukulu_verify` with the files above; `./scripts/check-docs.sh` on each.
**Depends on:** P4-01
**Stream:** guide

### P4-08: Guide: adversary, limitations, operating and verification pages updated

**Goal:** Update the adversary, limitations, running and verification pages for 0.3.
**Files touched:** `docs/guide/09-adversary.md`, `docs/guide/10-limitations.md`, `docs/guide/11-running-and-operating.md`, `docs/guide/13-verification.md`
**Design constraints:** SPEC 6.10. Guide page protocol; stream protocol. `09`: S13's cross-domain key reuse and S16's forged evidence. `10`: the four new PROTO §13 items ranked with the others, S21 as the shown limitation, the claim ids. `11`: prose around the vocabulary added by earlier tasks (keys, routes, commands), the network compose file and the data layout, pointing to page 21. `13`: S13 to S21 and their 53 assertions, the network negative controls and S17's recorded-observation controls, I9 to I12 and the sabotage tests, the 0.3 mutation pass, the 0.2 log replay and appended-variant tests.
**Acceptance tests:** the checks of `guide.rs` pass.
**Out of scope:** Any other file.
**Verification:** `kukulu_verify` with the files above; `./scripts/check-docs.sh` on each.
**Depends on:** P4-01
**Stream:** guide

### P4-09: Guide: code map, paper map, prior art, rationale and index updated

**Goal:** Update the remaining pages and the guide index for 0.3.
**Files touched:** `docs/guide/12-code-map.md`, `docs/guide/14-white-paper-map.md`, `docs/guide/15-prior-art.md`, `docs/guide/16-design-rationale.md`, `docs/guide/glossary.md`, `docs/guide/README.md`
**Design constraints:** SPEC 6.10 (the `15-prior-art` paragraph and the `14-white-paper-map` sentence). Guide page protocol; stream protocol. `12`: the new crates' modules and prose around the rows P4-01 added. `14`: the new pages mapped (the only page that mentions the white paper). `15`: credit Daml for the signatory, controller and observer model and Canton for the unassign and assign vocabulary and the idea of a network of synchronization domains, and one paragraph each on how this design differs (post-quantum roots with single-use classical lanes; ordering-attested evidence as the cross-domain proof; full replication inside a domain instead of sub-transaction privacy). `16`: the decisions a reader would question (no timeout in transit, link one-directional, evidence verified in `apply`, journal before submit). `glossary.md`: complete for terms the wave used. Guide `README.md`: the one-page design now covers domains and reassignment, and drops "no cross-domain reassignment".
**Acceptance tests:** the checks of `guide.rs` pass.
**Out of scope:** Any other file.
**Verification:** `kukulu_verify` with the files above; `./scripts/check-docs.sh` on each.
**Depends on:** P4-01
**Stream:** guide

### P4-10: Daml-LF: the four templates in Daml and the DAR

**Goal:** Write `Iou`, `Treasury`, `Proposal` (with `Renew`) and `Swap` in Daml and compile them to a committed DAR with a pinned upstream compiler in a container.
**Files touched:** `spikes/daml-lf/daml/`, `spikes/daml-lf/build-dar.sh`, `spikes/daml-lf/dar/`, `docs/spikes/daml-lf.md`
**Design constraints:** SPEC 6.11 (first two bullets), SPEC 3.25 (outside the workspace; constraint `spikes-outside-workspace`), SPEC 9 question 8, the ⚠️ ASSUMPTION that the compiler runs without a JVM. Follow the spike protocol and the stream protocol in CLAUDE.md. The Daml mirrors `hw-contracts` choice for choice (signatories, observers, controllers, consuming flags, the checks each body makes). `build-dar.sh` (bash, strict mode, executable) builds inside a container from the upstream compiler release pinned by version and image digest, and writes the DAR and `<name>.dar.sha256`; package and file names avoid the working name. Record in a first section of `docs/spikes/daml-lf.md`: the compiler version and digest, whether it ran without a JVM (if not, what the release needed, which is the finding), the DAR's SHA-256 and size. If the compiler cannot be fetched or run (question 8), write the sources, say so, and continue in P4-11 with an upstream DAR fixture if one is published.
**Acceptance tests:** none (spike). The DAR, its SHA-256 file and the build transcript are committed.
**Out of scope:** Anything under `crates/`; the reader (P4-11).
**Verification:** `kukulu_verify` with the files above (workspace checks only; nothing under `spikes/` is a verify command).
**Depends on:** none
**Stream:** daml-spike

### P4-11: Daml-LF: a Rust reader for the DAR

**Goal:** Build a Rust reader outside the workspace that decodes the DAR's Daml-LF archive and prints each template's structure, and compare its output with the native templates.
**Files touched:** `spikes/daml-lf/reader/`, `spikes/daml-lf/reader-output.txt`, `spikes/daml-lf/comparison.md`, `docs/spikes/daml-lf.md`
**Design constraints:** SPEC 6.11 (third and fourth bullets), SPEC 3.25, Decisions (spike reader). Spike and stream protocols. `reader/Cargo.toml` has an empty `[workspace]` table so it is its own workspace, and `reader/.gitignore` ignores its `target/`; the upstream Daml-LF protobuf definitions are vendored at a pinned upstream commit with their licence file under `reader/proto/`, and code is generated at build time. It opens the DAR (a zip), finds the main archive, decodes it, and prints for each template: name, fields, signatory and observer expressions, and each choice with its controllers, consuming flag and the kinds of expression its body uses. Commit its output verbatim as `reader-output.txt` (produced by running it; never written by hand, question 8). `comparison.md`: a table of reader output against the native templates' declarations. Add the reader's findings (Daml-LF version read, which forms the templates use, as counts) to `docs/spikes/daml-lf.md`. `.rs` files carry the SPDX header.
**Acceptance tests:** none (spike). `cargo build` inside `spikes/daml-lf/reader/` succeeds and its run produced the committed output.
**Out of scope:** Executing Daml; anything under `crates/`.
**Verification:** `kukulu_verify` with the files above; `cargo build --manifest-path spikes/daml-lf/reader/Cargo.toml` and one run, recorded in the commit body.
**Depends on:** P4-10
**Stream:** daml-spike

### P4-12: Spike: Daml-LF report

**Goal:** Complete `docs/spikes/daml-lf.md` so it answers every question of SPEC 6.11 with a verified fact or a mark that it is unverified.
**Files touched:** `docs/spikes/daml-lf.md`
**Design constraints:** SPEC 6.11 (report paragraph), SPEC 8 Phase 4 (manual check line). Spike and stream protocols. Sections: the Daml-LF version read and how stable its encoding has been across upstream releases; the expression and update forms the four templates use, counted against the forms the format defines; an estimate in forms to implement of an interpreter for these four templates and of one for the standard library; what the ledger would have to add that Daml assumes (contract keys, `fetch`, time, exceptions, interfaces); how `reassigners` and the authorization rules map onto Daml's; licences of everything vendored; a recommendation with a proposed scope for a later flight. Each statement is marked verified (by running the reader or the compiler) or unverified. Headings carry no working name (constraint `working-name-not-in-new-headings`). Log `Manual check: owner reads docs/spikes/daml-lf.md` followed by `Manual check: NOT VERIFIED (human)`.
**Acceptance tests:** none (spike).
**Out of scope:** Any code.
**Verification:** `kukulu_verify` with the file above.
**Depends on:** P4-11
**Stream:** daml-spike

### P4-13: Figures: Mermaid sources and their parse check

**Goal:** Add the six standalone figure sources under `docs/figures/` and make `check-docs.sh` parse them.
**Files touched:** `docs/figures/network-topology.mmd`, `docs/figures/identity-and-lanes.mmd`, `docs/figures/submission-lifecycle.mmd`, `docs/figures/reassignment.mmd`, `docs/figures/accumulating-authorization.mmd`, `docs/figures/quantum-day-staggered.mmd`, `docs/figures/README.md`, `scripts/check-docs.sh`, `crates/hw-cli/tests/check_docs_script.rs`.
**Design constraints:** SPEC 6.10 (figures paragraph). Each source stands alone on a printed page: at most twelve nodes or seven participants, labels of at most five words, no colour that carries meaning, nothing that relies on a dark background; facts as in the guide and PROTO. `README.md` lists each figure and what it shows. `check-docs.sh` also takes every `docs/figures/*.mmd` (whole file is one diagram) and fails if it finds none there. Script protocol for the change. A test in `check_docs_script.rs` checks the size rules by reading the sources (node or participant count, label word count).
**Acceptance tests:** `crates/hw-cli/tests/check_docs_script.rs`: `figure_sources_are_parsed`, `fails_when_no_figure_source_is_found`, `figure_sources_respect_the_print_rules`.
**Out of scope:** Rendering (P4-14).
**Verification:** `kukulu_verify` with the files above; `./scripts/check-docs.sh docs/figures/*.mmd` passes.
**Depends on:** none

### P4-14: scripts/figures.sh

**Goal:** Render every figure source to PDF and PNG with the pinned `mermaid-cli` image, with its exit contract, preflight step and evidence export.
**Files touched:** `scripts/figures.sh`, `scripts/preflight.sh`, `scripts/evidence.sh`, `crates/hw-cli/tests/figures_script.rs`, `crates/hw-cli/tests/preflight_script.rs`, `crates/hw-cli/tests/evidence_script.rs`, `docs/figures/README.md`.
**Design constraints:** SPEC 6.10 (`figures.sh` sentence), SPEC 7 (preflight row, exit contracts), SPEC 9 question 7. Script protocol. `./scripts/figures.sh [<file>…]` renders each `docs/figures/*.mmd` to `out/figures/<name>.pdf` (vector) and `out/figures/<name>.png` (at least 2000 pixels wide, white background) with the image `check-docs.sh` pins; it fails when a source yields no output or an output smaller than one kilobyte, and when it finds no source. If the image cannot write PDF, follow question 7 (SVG then a converter already in the image, else PNG only at 3000 pixels wide with the PDF requirement out of the exit contract) and record the outcome in `docs/figures/README.md` and the commit body. `preflight.sh`: one row `figures` after `docs`. `evidence.sh` runs it and copies `out/figures/` to `out/evidence/figures/`.
**Acceptance tests:** `crates/hw-cli/tests/figures_script.rs` (fake `docker`): `renders_pdf_and_png_for_every_source`, `fails_when_an_output_is_missing`, `fails_when_an_output_is_under_one_kilobyte`, `fails_when_no_source_is_found`, `script_starts_with_strict_mode`. `crates/hw-cli/tests/preflight_script.rs`: `figures_step_follows_docs`. `crates/hw-cli/tests/evidence_script.rs`: `evidence_copies_the_figures`.
**Out of scope:** Figure content.
**Verification:** `kukulu_verify` with the files above (from this task it runs `./scripts/figures.sh`).
**Depends on:** P4-13

### P4-15: Phase 4 end: fresh clone and the CI dispatch

**Goal:** Close the flight: full verify green, `./scripts/fresh-clone.sh` green, one CI dispatch green, changelog completed, branch pushed.
**Files touched:** `CHANGELOG.md`.
**Design constraints:** SPEC 8 Phase 4 "Ends with". Phase-end, background-run and CI dispatch protocols. Add to `## [0.3.0]` bullets for the guide pages and updates, the figures and `figures.sh`, and the Daml-LF spike. Run `./scripts/fresh-clone.sh` in the background (`out/logs/P4-15-fresh-clone.log`); push; dispatch `gh workflow run preflight.yml --ref <branch>` and watch it under the background-run protocol; record the fresh-clone wall time and last line, and the run URL and conclusion, in the commit body. Check the S1 to S12 goldens are unchanged as in P0-11. Confirm `docs/spikes/daml-lf.md` is committed.
**Acceptance tests:** none new.
**Out of scope:** Code changes other than a fix needed for a green run.
**Verification:** `kukulu_verify` with no files; `fresh-clone.sh` last line `preflight: PASS`; the dispatched run's conclusion `success`. Log `Manual check: none; covered by ./scripts/preflight.sh`.
**Depends on:** P4-14, P4-12

## Spec issues

1. The main branch is red before the flight: the owner's amendments to `docs/protocol.md` and `docs/scenarios.md` break `coverage.rs`, `guide.rs`, `readme.rs` and `tour_build.rs`, and `hw-bench`'s machine description reads `/proc`, which this macOS host lacks. P0-01 fixes all five with self-checking interim lists.
2. SPEC 6.2 writes the new routes without the `/v1/` prefix every participant route has. They get it.
3. SPEC 7 says `preflight.sh` "gains two rows" and names one (`figures`). One row is added.
4. S17's negative control is to "run against compose", but `cargo test` cannot start Docker (no network in tests, SPEC 3.14). The controls run on observations recorded from a compose run and committed as a fixture; the golden comes from compose.
5. `hw evidence verify --ordering-pk` already exists in 0.2; SPEC 6.2 asks for it as new. P2-07 adds the S15 test and nothing else.
6. SPEC 6.2 asks for `hw governance quantum-day --domains`; 0.2's command is `hw quantum-day schedule`. The new subcommand is added under `hw governance`; the old one stays.
7. SPEC 8 lists the config keys in Phase 2, but `sim.domains` is needed by the Phase 1 simulation; all seven land in P1-01. The participant's shared keystore and relay also move to Phase 1 (P1-07).
8. SPEC 7's extra verify for the ledger crates assumes a possible in-process mode of `demo.sh`; there is none (question 2), so it is dropped.
9. The storyboard narration says there is no cross-domain reassignment, which 0.3 makes false; SPEC 2 forbids extending the storyboard. P3-09 corrects that one sentence and changes nothing else.
10. The 0.2 baselines in `docs/bench/thresholds.toml` were measured on a Linux x86 machine; this flight runs on macOS with Docker Desktop. P0-01 re-baselines `[quick]` only if the unchanged code fails the throughput check here.
11. SPEC 6.6 puts the "participant crash between unassign and assign" fault in the simulation, which bypasses the orchestrator (it predates `Domains`). The fault restarts nodes from disk and re-presents the assign; the orchestrator's own resume is covered by P2-03, P2-04, S17 and `recovery.sh`.
12. PROTO §14.2 gives `Inbound` and `active` no canonical encoding of their own; `Inbound` is an enum (one byte) and `active` is one byte 0 or 1 (Decisions (e)).
13. PROTO §15.3 step 3 does not say how S, T and `t_u` are taken from the nested evidence; Decisions (d) records the reading.
14. SPEC 6.1 asks for "one test per numbered step of PROTO §14.2", whose conditions are a sentence, not numbered steps; they are numbered 1 to 5 in sentence order.
15. SPEC 6.4 asks for "rule-named tests" for `Renew`'s two conditions; PROTO §10 has no numbered rules, so they are named `rule_10_renew_…`.

## Review fixes (round 1)

### R1-01: Orchestrator: test the E_REPLAY, earlier-refusal and re-signed-submission paths

**Goal:** Make the orchestrator tests reach and pin the three mechanics of crates/hw-participant/src/reassign/mod.rs that mutants showed untested: E_REPLAY on resume counted as Assigned once the contract is active on the target (SPEC 6.3), an earlier E_QUANTUM_DAY settling the step as Refused even when a later duplicate assign got E_REPLAY (the `settles` list in `seen`), and `follow()` adopting the id under which the node re-signed a submission.
**Files touched:** crates/hw-participant/tests/reassign.rs, crates/hw-participant/src/reassign/mod.rs
**Design constraints:** SPEC 6.3, PROTO 15.2 step 3, SPEC 3.21 (no comparison of two domains' record times). Tests first; change reassign/mod.rs only if a new test exposes a defect, under the defect protocol (say so under Interpretation). The orchestrator stays free of validity decisions: every state it records is read back from a domain's ledger. Use ml-dsa-65 roots and in-memory sequencers as the existing Rig does; no network beyond in-memory links.
**Acceptance tests:** crates/hw-participant/tests/reassign.rs: rewrite `replay_on_resume_counts_as_assigned_when_active_on_target` so the orchestrator's own assign is the submission rejected E_REPLAY (e.g. take the target wire down with `swallow` so nothing is tracked, deliver another assign of the same evidence first, then resume) and assert that through `node.submission(id)` on the entry's last `assign_submissions` id before asserting `Assigned` and `last_code == None`. Add `an_earlier_refusal_settles_refused_when_a_later_assign_gets_replay` (quantum day effective on the target; the assign is sent twice; the first gets E_QUANTUM_DAY, the second E_REPLAY; the entry ends `Refused` and `reclaim_reassignment` succeeds). Add `a_re_signed_submission_is_followed_by_the_journal` (force the node's holder-rule re-sign of the unassign or the assign; the entry's submission list gains the new id and the reassignment completes).
**Out of scope:** Changing when the orchestrator resends an assign rejected with codes other than E_UNKNOWN_PARTY (a spec issue for the owner); routes; CLI; compose scripts; CLAUDE.md.
**Verification:** kukulu_verify with the files touched. Then each of these mutants must be killed with kukulu_mutate targeted `cargo` and filter ["reassign", "resume", "replay_on", "refusal", "re_signed"]: in crates/hw-participant/src/reassign/mod.rs replace `Seen::Rejected(Reject::Replay) if active => {` with `Seen::Rejected(Reject::Replay) if active && false => {`; replace `&& settles.contains(&code)` with `&& settles.contains(&code) && false`; replace `let Some(again) = node.resubmitted_as(&last.id) else {` with `let Some(again) = node.resubmitted_as(&last.id).filter(|_| false) else {`.
**Depends on:** none
