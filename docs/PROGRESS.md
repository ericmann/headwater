# Headwater 0.3 build progress

Branch: build/2026-12-08
Started: 2026-12-08T01:43:50.291Z

## Tasks

- [x] P0-01 Green baseline against the amended documents and this host
- [x] P0-02 Workspace version 0.3.0 and the 0.3.0 changelog entry
- [x] P0-03 bless-transcripts.sh takes ids, copies from a run, and refuses legacy ids
- [x] P0-04 Fixtures from the v0.2.0 tag: a batch log and the 0.1 variant bytes
- [x] P0-05 Types for domains and reassignment
- [x] P0-06 Proposal.Renew
- [x] P0-07 Scenario S20: accumulating authorization and a lapsed proposal
- [x] P0-08 End-to-end parity: find the cause
- [x] P0-09 End-to-end parity: one load generator for every mode
- [x] P0-10 End-to-end parity: evidence run and re-baseline
- [x] P0-11 Phase 0 end: preflight with the benchmark, push
- [x] P1-01 Config keys of SPEC 5 and the sequencer's domain label
- [x] P1-02 reassigners on every template, and Swap
- [x] P1-03 Domain links (PROTO §14.2)
- [x] P1-04 Unassign (PROTO §15.1) and the reassignment state
- [x] P1-05 Assign (PROTO §15.2)
- [x] P1-06 Reclaim (PROTO §15.3), apply properties and the record-size check
- [x] P1-07 Participant: shared keystore and registration relay
- [x] P1-08 hw-sim: a world of several domains
- [x] P1-09 hw-sim: model and oracle for links and reassignment
- [x] P1-10 hw-sim: link, reassignment and relay workload
- [x] P1-11 hw-sim: swap and renew workload, reassignment faults
- [x] P1-12 hw-sim: invariants I9 to I12 and sabotage tests
- [x] P1-13 hw-sim: multi-domain seeds, soak and simulation docs
- [x] P1-14 Mutation pass over the 0.3 ledger code
- [x] P1-15 Phase 1 end: quick preflight and soak, push
- [x] P2-01 Participant: one node per followed domain
- [x] P2-02 Participant API: domain selection, domains, links, registration relay
- [x] P2-03 Reassignment orchestrator and journal
- [x] P2-04 Orchestrator routes, resume on start and the pause switch
- [x] P2-05 hw CLI: --domain, domains, links, reassignments, register --relay
- [x] P2-06 hw CLI: link and governance quantum-day --domains
- [x] P2-07 hw CLI: reassign, reclaim and evidence verify with only a key
- [x] P2-08 Network scenarios: topology, NetEnv and the runner
- [x] P2-09 The in-process network environment
- [x] P2-10 deploy/compose.network.yaml and demo.sh topology selection
- [x] P2-11 The network environment over HTTP
- [x] P2-12 Scenario S13: one identity, three domains
- [x] P2-13 Scenario S14: links are a governance decision
- [x] P2-14 Scenario S15: a contract moves to the shared domain
- [x] P2-15 Scenario S16: a reassignment cannot be forged, replayed or bent
- [x] P2-16 Scenario S18: a credit-union member settles with a bank customer
- [x] P2-17 Scenario S19: domains reach quantum day at different times
- [x] P2-18 Scenario S21: a contract left in transit
- [x] P2-19 Scenario S17: the participant finishes what it started (compose only)
- [x] P2-20 smoke.sh checks the network topology
- [x] P2-21 recovery.sh: reassignment across restarts
- [x] P2-22 Phase 2 end: preflight green, push
- [x] P3-01 Reassignment sizes
- [x] P3-02 Reassignment round-trip benchmark
- [x] P3-03 Domain scaling benchmark
- [x] P3-04 Accumulating authorization benchmark
- [x] P3-05 Tuning: bench.reassign_count
- [x] P3-06 Tuning: reassign.wait_ms
- [x] P3-07 Tuning: limits.max_record_bytes
- [x] P3-08 Evidence run and baselines for the 0.3 measurements
- [x] P3-09 Claims C-39 on, C-36 superseded, the storyboard sentence
- [x] P3-10 README and API reference for the network
- [x] P3-11 Phase 3 end: preflight with the benchmark, push
- [x] P4-01 Guide skeleton for 0.3: pages, flows, names, glossary, code map
- [x] P4-02 Guide page: domains and links {stream: guide}
- [x] P4-03 Guide page: reassignment {stream: guide}
- [x] P4-04 Guide page: quantum day across domains {stream: guide}
- [x] P4-05 Guide page: accumulating authorization {stream: guide}
- [x] P4-06 Guide page: running the network {stream: guide}
- [x] P4-07 Guide: protocol pages updated for 0.3 {stream: guide}
- [x] P4-08 Guide: adversary, limitations, operating and verification pages updated {stream: guide}
- [x] P4-09 Guide: code map, paper map, prior art, rationale and index updated {stream: guide}
- [x] P4-10 Daml-LF: the four templates in Daml and the DAR {stream: daml-spike}
- [x] P4-11 Daml-LF: a Rust reader for the DAR {stream: daml-spike}
- [x] P4-12 Spike: Daml-LF report {stream: daml-spike}
- [x] P4-13 Figures: Mermaid sources and their parse check
- [x] P4-14 scripts/figures.sh
- [x] P4-15 Phase 4 end: fresh clone and the CI dispatch
- [x] R1-01 Orchestrator: test the E_REPLAY, earlier-refusal and re-signed-submission paths

## Log

(one entry per task, appended by implement)

### P0-01 — 435ffca

Five baseline failures fixed; full verify incl. demo.sh all and quick bench green. coverage.rs NOT_YET_BUILT lists S13-S21 and guide.rs PENDING_GUIDE_SECTIONS lists PROTO 14-16: tasks adding those must shrink the lists. guide.rs check_ids still restricts scenario numbers to 1..=12; claims.rs still requires the C-36 "no cross-domain reassignment" phrase. thresholds.toml unchanged (check passed; this host measures far above the baselines). Docker Desktop was started by the run. kukulu_run_start reported basePush failed (SSH agent signing).
Manual check: none; covered by ./scripts/preflight.sh

### P0-02 — ccd9d61

Version 0.3.0 (only the ten workspace packages changed in Cargo.lock); CHANGELOG has ## [0.3.0] Breaking: yes. Later phase-end tasks extend it.
Manual check: none; covered by ./scripts/preflight.sh

### P0-03 — 6a2d16f

bless-transcripts.sh [--allow-legacy] [--from <dir>] [--root <dir>] [<id>...]; without ids it reads `hw demo --list` and skips legacy and compose-only (third tab field) ids.
Manual check: none; covered by ./scripts/preflight.sh

### P0-04 — 59c3491

Fixtures from v0.2.0 (23f53cb): hw-ledger/tests/fixtures/{batches-0.2.log (24 batches),genesis-0.2.bin,batches-0.2.digest,SOURCE.md}; hw-types/tests/fixtures/variants-0.2.txt. Replay uses Config::default(): a change to a rule-feeding default would break it.
Manual check: none; covered by ./scripts/preflight.sh

### P0-05 — 12442d3

Command::{Unassign,Assign{contract,evidence:Box<Evidence>},Reclaim{evidence:Box<Evidence>}}, Envelope::DomainLink, records::{DomainLink,Inbound}, ids::ReassignmentId, hashes::{domain_link_hash,contract_digest,reassignment_id}. Interpretation: decoder bounds evidence nesting at 4 (canon::MAX_NESTING, CanonError::TooDeep, Reader::nested); CanonError::BadBool. Interim until Phase 1: apply answers DomainLink E_MALFORMED; interpret and command_scope answer the three commands E_MALFORMED; sim model ignores them. Guide pages must not write "PROTO §14/15/16" while PENDING_GUIDE_SECTIONS lists them. Never run the whole workspace test by hand: it exceeds the foreground limit; use kukulu_verify.
Manual check: none; covered by ./scripts/preflight.sh

### P0-06 — 5a551b2

hw_contracts::proposal::RenewArg{member,expires_at}; choice "Renew". The guide (07-contracts) does not mention it yet.
Manual check: none; covered by ./scripts/preflight.sh

### P0-07 — a10da8b

S20 registered, golden blessed, in compose and in process. s10.rs helpers (Members, act, assemble, exercise, lane_uses, only) are now pub(super). honest-transcript constraint: avoid `&Outcome::Accepted` between two string literals on one line (use a const ACCEPTED). guide.rs check_ids still rejects S13+ in guide pages.
Manual check: none; covered by ./scripts/preflight.sh

### P0-08 — f9cd1dd

Cause is the harness: the four e2e modes (and the lane sweep) run in sequence on one ledger; contracts accumulate and state_digest is O(contracts) per batch on sequencer and participants. Throughput follows run position, not mode (reordered run proves it). Fix direction: every mode starts from the same (fresh) state. direct-mldsa44 is signing-limited (not harness). docs/bench/e2e-parity.md.
Manual check: none; covered by ./scripts/preflight.sh

### P0-09 — 9328a5e

One driver (e2e::drive, LaneChoice, model::Driver); bench.sh gives each e2e mode and the lane sweep a fresh ledger (scripts/ edited, not listed). hw-bench thresholds --only <prefix> (rewrite_only). Parity: p256 1453 vs direct-ecdsa 1495 tps. [quick] e2e baselines are now from this Apple-silicon host while [machine] and other keys are from the AMD box; floor (25%) for e2e is ~363-480 tps, close to what the AMD box measured in 0.2 quick runs: a CI or slower host may fail them. Lane sweep still accumulates state across its points.
Manual check: none; covered by ./scripts/preflight.sh

### P0-10 — 6396ec4

evidence.sh exit 0, 1951 s. [full] e2e re-baselined (p256 1069.8, direct-ecdsa 1073.5, mldsa44 1277.5, ed25519 1723.6). C-19=1070, C-20=0.837. RESULTS.md is wholly from this Apple M4 Max (cpu_model 'unknown' inside the Linux VM), while non-e2e thresholds and claims C-21..C-32 are still the AMD values; CLAIMS preamble says so. Docs-only guide pages 01/16 quote AMD timings by claim id, unchanged.
Manual check: none; covered by ./scripts/preflight.sh

### P0-11 — 4e332c3

preflight --bench PASS (993 s). git diff against merge base for docs/transcripts/S1..S12: no change. Changelog extended.
Push: FAILED, SSH agent cannot sign ("communication with agent failed"; Permission denied publickey). Not worked around; the owner must unlock the agent. Later phase ends retry.
Manual check: none; covered by ./scripts/preflight.sh

### P1-01 — 748950f

Config sections domain.label, participant.domains, link.inbound, reassign.wait_ms; bench.domain_sweep, bench.reassign_count, sim.domains. make_genesis uses config.domain.label. compose.yaml forwards them (compose.bench.yaml's bench service does not yet).
Manual check: none; covered by ./scripts/preflight.sh

### P1-02 — 92707e4

Template::reassigners (required); hw_contracts::swap::{SwapArgs, ByArg, SWAP}; Ctx::fetch; Registry::builtin has Swap.
Manual check: none; covered by ./scripts/preflight.sh

### P1-03 — 246b43d

hw_ledger::links::apply_domain_link; State.links: BTreeMap<DomainId, LinkState{ordering_pk,inbound,active,used_nonces}>; build::{new_domain_link, approve_domain_link}; quantum_day::meets_threshold (pub(crate)).
Manual check: none; covered by ./scripts/preflight.sh

### P1-04 — adb28da

hw_ledger::reassign::{interpret, scope_of}; State.outbound/inbound, InboundDecision; build::unassign_command. Test harness hw-ledger/tests/common/mod.rs: Net::new(n) (clocks a year apart), party(n), chain_lane/static_lane, submit -> (Outcome, Evidence), iou(), link/link_both, quantum_day(d), snapshot(d), any() scope. Assign/Reclaim still E_MALFORMED.
Manual check: none; covered by ./scripts/preflight.sh

### P1-05 — 4f280d9

Assign done (reassign::assign; build::assign_command; harness gained unassign() and forge()). Interpretation: step 6 also refuses classical Static lanes (bench-only config).
Title addendum (relayed by the controller): final paper title applied in README.md, walkthrough/index.html, docs/guide/14-white-paper-map.md, hw-cli src/tour/build.rs, hw-cli tests/readme.rs, docs/flights/headwater-0-2/SPEC.md and PLAN.md; CHANGELOG.md says "federated". Search of tracked files for both retired phrases: hits only in NOTICE and docs/NOTICE.txt (1 each), left because no task may edit NOTICE. CLAUDE.md had no hit and was NOT edited (an agent message cannot authorize it). Later README/guide prose about the domain network says "federated".
Manual check: none; covered by ./scripts/preflight.sh

### P1-06 — 60ccf32

Reclaim done; build::reclaim_command. Largest Reclaim envelope (ml-dsa-44 lanes, one-entry batches) 15045 bytes <= 65536: default unchanged (P3-07 records it).
Manual check: none; covered by ./scripts/preflight.sh

### P1-07 — 93004c3

Keystore is Clone (Arc), stores registration-<party>.bin, counts root signatures; root()/lane() return owned. NodeParts{keystore,domain_dir,data_dir}; Participant::open / open_with_applier; registration_bytes, relay_registration.
Manual check: none; covered by ./scripts/preflight.sh

### P1-08 — b1e86e2

World::with_domains, per-domain accessors (node_in, tick_in, genesis_of, batches_of, sequencer_of, governance_of, queued_of, restart_sequencer_of, set_gate_in, inject_in, take_applied_in, feed_held_in); YEAR_MICROS. Runner keeps a Net per domain (model, dir, generator, book, observed) and self.at = the step's domain; Intent.domain; RunResult.logs (per-domain genesis+batches; .batches concatenates). Params.domains; --domains; cli::soak_params already alternates even/odd seeds. Violations name "domain d<k>" with several.
Manual check: none; covered by ./scripts/preflight.sh

### P1-09 — 9473603

Model: link/links(), outbound()/inbound() (Moved, Decision), contract_record(id) (Iou), model::{domain_id, contract_digest, reassignment_id, reclaimed_id}; supply() is per-domain. Oracle: LinkClaim/UnassignClaim/AssignClaim/ReclaimClaim with expect_*; P1-10 adds Step variants that build claims. Swap and Renew are not in the model yet.
Manual check: none; covered by ./scripts/preflight.sh

### P1-10 — 2746577

StepKind::LOCAL(17)/NETWORK(7)/ALL(24); workload::{Network, Move, Forgery}; Generator::next_step_in; World::attest_forgery; Runner keeps moves (rid -> Move) and links_sent. 3-domain runs hold I1-I8 incl. faults and soak. A 2000-step soak seed is slow (500 steps ~28 s release single thread).
Manual check: none; covered by ./scripts/preflight.sh

### P1-11 — bd568cb

SwapCreate/Settle/Renew (NETWORK kinds, now 10); faults::AssignFault (six) with FaultPlan::roll_assign; model handles Swap and Renew. Interpretation: delayed/re-signed network commands get a "delayed" fault record and are only held to at-most-once. Accepted assigns are rare in the workload (~5 per 300 steps over 3 domains).
Manual check: none; covered by ./scripts/preflight.sh

### P1-12 — e58dd83

invariants::{check_i9, DecisionBook (check_i10, check_i11), check_i12}; the runner keeps each domain's replayed State (Net.ledger) when domains > 1. Soak (5 of 10 seeds multi-domain, 2000 steps) passes with I9-I12.
Manual check: none; covered by ./scripts/preflight.sh

### P1-13 — 89be64e

MULTI_DOMAIN_SEEDS (32) in tests/common; soak alternates by index and prints the split; soak 10 seeds (5 multi-domain) 0 failed. fixed_seeds test now ~140 s.
Interpretation: alternation is by position, not seed parity.
Manual check: none; covered by ./scripts/preflight.sh

### P1-14 — a25286d

MUTANTS_SCOPE=reassign: 125 mutants, 105 caught, 12 survived (all now killed by 3 new tests), 8 unviable, 9m38s; mutants.sh --check: 36 caught. cargo-mutants 27.1.0 was installed on this machine by this task.
Manual check: none; covered by ./scripts/preflight.sh

### P1-15 — 1cb17fe

Phase 1 closed: verify green; preflight --quick PASS (10m20s); soak 10 seeds 0 failed (4m06s).
Push: FAILED (ssh agent "communication with agent failed", Permission denied (publickey)); not worked around, retry at later phase ends.
Manual check: none; covered by ./scripts/preflight.sh

### P2-01 — 9094135

hw_participant::{Domains, DomainSpec, DomainSummary, parse_domains}; Domains::open(specs, &config, data_dir, clock, link_fn, entropy_fn) / single(node) / resolve / node(_mut) / ids / label_of / summaries / keystore. ApiState{domains: Arc<Mutex<Domains>>, debug_held}, ApiState::single; handlers go through on_node(state, None, f).
Manual check: none; covered by ./scripts/preflight.sh

### P2-02 — 593d339

Routes GET /v1/domains, /v1/links?domain=, /v1/parties/{id}/registration ({registration}), POST /v1/registrations?domain= ({party_id, submission_id}). on_node(state, &query, f); 400 body {error, domains}.
Manual check: none; covered by ./scripts/preflight.sh

### P2-03 — fc7c812

Domains::{start_reassignment(contract, from, to, party), step_reassignments, resume_reassignments, retry_reassignment(local_id), reclaim_reassignment(rid, party), journal()}; hw_participant::{Journal, JournalEntry, ReassignState, Sent, ReassignError}; journal at <data>/reassign.journal, Journal::states(local_id) gives the history.
An Assign rejected E_QUANTUM_DAY is not re-signed by the lane code.
Manual check: none; covered by ./scripts/preflight.sh

### P2-04 — 1e2b05d

POST /v1/reassign {contract_id, from, to, party} -> {local_id, reassignment_id, contract_id, from, to, party, state, code, states}; repeating it retries an E_UNKNOWN_PARTY move. POST /v1/reclaim {reassignment_id, party}. GET /v1/reassignments?domain= -> {outbound, inbound, journal}. HW_DEBUG_REASSIGN_PAUSE=1 exits 75; Domains::set_reassign_pause in tests.
Manual check: none; covered by ./scripts/preflight.sh

### P2-05 — 53f4fa9

ParticipantApi: select_domain, domains, links, reassignments, reassign, reclaim, registration, relay_registration (defaults refuse); views DomainView, LinkView, ReassignmentEntry, ReassignmentsView; hw_cli::network has the command functions (entry_line).
Manual check: none; covered by ./scripts/preflight.sh

### P2-06 — 071128c

governance::{quantum_day_record, domain_link_record}; network::{Network::new(spec, governance_dir, timeout), members, peer_genesis, link(&Network, &LinkRequest, waiting, out), quantum_day(...)}; envnames::NETWORK. Governance keys at <dir>/<label>/. Test harness crates/hw-cli/tests/cli_network/mod.rs (network(), hw()).
Manual check: none; covered by ./scripts/preflight.sh

### P2-07 — eda323e

hw reassign (exit 0/3/1; CliError::InTransit, CliError::exit_status) and hw reclaim; network::{Move, reassign, reclaim}. evidence verify --ordering-pk existed already.
Manual check: none; covered by ./scripts/preflight.sh

### P2-08 — 6b6eb73

demo::{Topology, Run, select, SelectError, run_scenarios_with, NetFactory, settings_of}; demo::net_env::{Domain (ALL, label, followed_by), NetEnv, establish_links}. A new scenario sets topology and run: Run::Network(run).
Manual check: none; covered by ./scripts/preflight.sh

### P2-09 — eea8e88

demo::net_inproc::NetInProcEnv (domains(who) for direct access); client::DomainsParticipant implements every ParticipantApi method incl. the domain ones; domain clocks 1.3 s apart; NetEnv::adversary() is None.
Manual check: none; covered by ./scripts/preflight.sh

### P2-10 — 5395faf

deploy/compose.network.yaml (sequencer-coop/bank/main, participant-a/b/c, demo with HW_NETWORK and /governance/<label>); demo.sh picks the compose file from the list's third column. Network stack brought up by hand and torn down: healthy, links Accepted.
Manual check: none; covered by ./scripts/preflight.sh

### P2-11 — d24cc5c

demo::net_http_env::NetHttpEnv (from_process_env; envnames::DEFAULT_NETWORK); the runner uses it for network and compose-only scenarios outside --in-process.
Manual check: none; covered by ./scripts/preflight.sh

### P2-12 — 898eebc

S13 passes in process and over compose (14/14). Helpers in demo/net_env.rs: on, register, lane, submit_and_read, send_bytes, entries, last_entry, submission_entry. Tests: tests/common/net.rs NetTamper/NetRules, run_net_tampered; negative_controls_net.rs assert_control/rewritten.
Manual check: none; covered by ./scripts/preflight.sh

### P2-13 — 1f60ff3

S14 passes in process and over compose (15/15). net_env gains id_of, active, issue, evidence, submission_id.
Manual check: none; covered by ./scripts/preflight.sh

### P2-14 — 104a5b9

S15 passes in process and over compose (16/16); unassign 367 B, evidence 3853 B, assign 4319 B. s15::setup(env, t) -> Setup{cu, m, k, iou} is pub(super) for S16 and S21.
Manual check: none; covered by ./scripts/preflight.sh

### P2-15 — a3fa83b

S16 passes in process and over compose (17/17); hw_adversary::forge::reattest_with_fresh_key.
Manual check: none; covered by ./scripts/preflight.sh

### P2-16 — 323f2fb

S18 passes in process and over compose (18/18). fresh_clone_script test no longer uses the host's commit signing (gpg "Cannot allocate memory" failed one verify run).
Manual check: none; covered by ./scripts/preflight.sh

### P2-17 — 2860d40

S19 passes in process and over compose (19/19).
Manual check: none; covered by ./scripts/preflight.sh

### P2-18 — 7996ef9

S21 passes in process and over compose (20/20). transcript::{known_limitation_title, known_limitation_verdict}. Only S17 remains in NOT_YET_BUILT.
Manual check: none; covered by ./scripts/preflight.sh

### P2-19 — 0cc73eb

S17 passes over compose (21/21); golden docs/transcripts/S17.txt and tests/fixtures/S17.observations.json from the same run. All 97 Expect ids have an assertion and a control. s17::{Observations, judge}.
Manual check: none; covered by ./scripts/preflight.sh

### P2-20 — 668f0fe

smoke.sh brings up the network topology after the 0.1 check (project <base>-smoke-net); real run ok in 15 s.
Manual check: none; covered by ./scripts/preflight.sh

### P2-21 — a307d9b

recovery.sh steps 5 and 6 (pause restart; sequencer-main down between unassign and assign); real run 1m10s ok.
Manual check: none; covered by ./scripts/preflight.sh

### P2-22 — d802a52

Phase 2 closed: verify green; ./scripts/preflight.sh PASS (22m00s); S1-S12 goldens equal the merge base.
Push: done (origin build/2026-12-08).
Manual check: none; covered by ./scripts/preflight.sh

### P3-01 — 585171d

reassign_sizes.<lane>.* measured in the static step and gated exactly in [sizes]. p256/ml-dsa-44: domain_link 15758, unassign 367/2690, evidence(1) 3853/6176, (256) 4109/6432, assign 4319/8965, reclaim 8076/15045; attestation share of assign 766149/369102 ppm.
The benchmark key grammar lives twice: hw-cli benchkeys.rs and tour/check.rs.
Manual check: none; covered by ./scripts/preflight.sh

### P3-02 — b5a8fdf

`hw-bench reassign` (rig trait: hw_bench::reassign::{ReassignRig, HttpRig, measure}); keys reassign.coop-main.{round_trips_per_second,p50_ms,p99_ms}; bench.sh runs it last, behind compose profile `network`. In-flight window sweeps::REASSIGN_IN_FLIGHT=8. Quick run (20 moves): 18.0/s, p50 220 ms, p99 444 ms.
Volumes of a profiled service are removed only by a `down` that names the profile (recovery.sh still leaves its two *_transcripts volumes).
Manual check: none; covered by ./scripts/preflight.sh

### P3-03 — 28dc42c

`hw-bench domain-scaling --domains n` (and --list); keys domains.<n>.tps; compose profile `domains` adds domains 2 and 3. Quick (8 cores): 1 domain 1415 tps, 2 domains 2617 tps.
Rows are results.domains[]; report section "Domain scaling" with the shared-core sentence (domain_scaling::SHARED_CORES).
Manual check: none; covered by ./scripts/preflight.sh

### P3-04 — d8d28f7

accumulating.<k>-of-<n>.{envelope_bytes,create_bytes,wall_ms}, part of the static step. Round bytes: 2-of-3 1449, 5-of-7 2499; create 1059 / 2023; quick wall 1.5 / 2.2 ms (Apple host).
Manual check: none; covered by ./scripts/preflight.sh

### P3-05 — 554b881

bench.reassign_count 200 -> 400 (SPEC section 5 table now disagrees). Median wall s / p99 ms range: 200 (before) 14.7 / 533-572; 100 8.3 / 526-575; 400 27.4 / 561-571. Rate 15.5-16.7 round trips/s at every value; no failed run. Even 400 is under half a minute on this host.
docs/tuning/reassign-count.md.
Manual check: none; covered by ./scripts/preflight.sh

### P3-06 — bfaf8c0

reassign.wait_ms kept at 5000. POST /v1/reassign to answer, 50 moves: p99 111 ms at the 50 ms interval, 1020 ms at 1000 ms; same at wait 2000 and 10000; none answered Started. 3 x 1021 = 3064 < 5000.
docs/tuning/reassign-wait.md.
Manual check: none; covered by ./scripts/preflight.sh

### P3-07 — 569f969

limits.max_record_bytes stays 65536 (before and after): Reclaim on ml-dsa-44 15045 bytes; largest record in S13-S21 (S17 not measured) 15758, a DomainLink. Not raised, so no claim.
docs/tuning/record-bytes.md.
Manual check: none; covered by ./scripts/preflight.sh

### P3-08 — d1c5541

evidence.sh 43m11s exit 0 (commit c2cc050). Medians: reassign.coop-main 16.02/s, p50 293 ms, p99 562 ms; domains.1/2/3 1045/2051/2718 tps; accumulating wall 1.44/2.52 ms; e2e p256 1046, ed25519 1733, direct-ecdsa 1052, mldsa44 1273.
thresholds.rs gates reassign/domains rates. New [full]/[quick]/[timings] keys come from the Apple host; [machine] still names the AMD box.
RESULTS.md CPU model is "unknown" (Linux VM).
Manual check: none; covered by ./scripts/preflight.sh

### P3-09 — 9159d37

CLAIMS.md C-39..C-85 added (C-39 reassignment, replaces C-36; limitations C-54..C-57). kind `superseded by C-nn` accepted by claims.rs. Storyboard limits sentence now "There is no payload confidentiality inside a domain."
Guide pages 10, 14 and guide/README still state "no cross-domain reassignment"/C-36: to fix in Phase 4.
Manual check: none; covered by ./scripts/preflight.sh

### P3-10 — ee805a7

README gained "The network of domains" (topology, S18, hand walk-through verified against compose; claims C-39..41, C-59, C-63, C-65, C-81, C-83, C-85). api.md: reassign/reclaim statuses corrected (no 429 on reassign).
Manual check: none; covered by ./scripts/preflight.sh

### P3-11 — 3479705

Phase 3 closed: verify green; ./scripts/preflight.sh --bench PASS (24m05s); S1-S12 goldens equal the merge base.
Push: FAILED (SSH agent: communication with agent failed; Permission denied (publickey)). Not worked around.
Manual check: none; covered by ./scripts/preflight.sh

### P4-01 — d078c77

Pages 17-21 created with their flows; guide.rs PAGES 22, FLOWS 20, 23 lifeline names; PENDING list gone; 02-actors has "## The network"; glossary +13 terms; code map rows for PROTO 14-16.
Guide pages still to update: 10-limitations and 14-white-paper-map still cite C-36 as current.
Manual check: none; covered by ./scripts/preflight.sh

### P4-02 — 73fb30f

Wrote 17-domains-and-links.md in full (record, signing input, five conditions with link_rule_n tests, replacement/unlink, one-way, trust, topology flowchart; flow kept). guide.rs and check-docs pass.
Interpretation: "federated" defined once on the page per the owner's wording (independently governed domains joined by chosen links, not federated Byzantine agreement); flowchart shows the links establish_links records; condition 4 states the genesis threshold as the code has it.
Manual check: none; covered by ./scripts/preflight.sh

### P4-10 — e953098

Daml sources (Iou, Treasury+Proposal in one module, Swap), build-dar.sh, DAR and transcript committed; report section "Compiling the four templates".
damlc 3.4.11 ran with no JVM and --network none in debian:bookworm-slim (digest pinned); DAR 417086 bytes, sha256 8fb1974e...e1ec, reproducible on this host (x86_64 not run).
Interpretation: release tarball pinned by version+SHA-256 inside a digest-pinned base image; enum Action became ProposedAction/IouTerms; Renew takes newExpiresAt.
SDK tarball (772 MB) is cached outside git (DAML_SDK_CACHE, default out/daml-sdk-cache).
Manual check: owner reads docs/spikes/daml-lf.md

### P4-03 — 739685f

Wrote 18-reassignment.md in full (hashes, maps, three commands step by step with tests, undecided rejections, safety, in transit, journal stateDiagram, resume, exit status). guide.rs and check-docs pass.
Interpretation: build-only behaviour is labelled as such (E_UNKNOWN_TEMPLATE between steps 2 and 3; classical Static lane refused at step 6).
For the reviewer: the orchestrator never resends an assign rejected with a code other than E_UNKNOWN_PARTY (e.g. E_UNKNOWN_DOMAIN after a relink, S21), and asking for the same move again fails NotActive; the user must submit an Assign command by hand. The page says so; no code changed.
Manual check: none; covered by ./scripts/preflight.sh

### P4-11 — 91eefa7

Reader in spikes/daml-lf/reader (own workspace; protox 0.10.0, prost 0.14.6, zip 9.9.0; no protoc), vendored protos + LICENSE at daml de513339; reader-output.txt and comparison.md committed.
LF 2.2 main package (27 of 30 packages are 2.1). Uses interned_expr/tapp although the .proto comments say 2.dev only; prost recursion limit disabled.
Reached: 24/41 expr forms, 6/15 update, 8/8 patterns, 16/66 builtins, 2/6 literals, 309 values. Stdlib: 26 expr, 5 update, 66 builtins, 2877 values, 4 exceptions.
Compiler adds an Archive choice to every template. All 30 archive hashes checked by a one-off script, not by the reader.
Interpretation: per-choice kinds follow the template package's own helper values; library values are counted only in the closure.
Corrected P4-10's package count in the report (30, not 29).
Manual check: none; covered by ./scripts/preflight.sh

### P4-04 — 4fe8889

Wrote 19-quantum-day-across-domains.md in full (own day per domain, no cross-domain clock comparison, step 6 and the rule 11 exemption, reclaim and move from Static, PqOnly, `hw governance quantum-day --domains` incl. that it is not atomic). guide.rs and check-docs pass.
Interpretation: the S19 diagram has no flow marker (not a required flow).
Manual check: none; covered by ./scripts/preflight.sh

### P4-12 — 589180d

docs/spikes/daml-lf.md answers SPEC 6.11, each statement marked [compiler], [reader] or [unverified].
Measured: --target=2.1 build reads with identical form counts. Estimate: 56 forms (four templates), 112 (with stdlib), 136 stable defined.
Found by comparing upstream files (unverified by tooling): daml_lf2.proto +41/-48/~37 fields from 3.3 snapshot to 3.4.0-rc2; the v3.5.0-snapshot.20260403.0 tree and assets carry no daml_lf protos.
Recommendation: protocol rules first (value encoding, template identity, fetch authorization, Archive, reassigners/amount declaration), then a 56-form pure interpreter on --target=2.1 with differential tests.
Interpretation: source-read facts are marked unverified; "forms to implement" sums expression, update, pattern, builtin and literal forms.
Authorization mapping's Daml side is from model knowledge, no Daml ledger was run.
Manual check: owner reads docs/spikes/daml-lf.md
Manual check: NOT VERIFIED (human)

### P4-05 — 8f37285

Wrote 20-accumulating-authorization.md in full (pattern, choices, Renew's two conditions with tests, S20 id walk with tokens, comparison with threshold signatures, C-74..C-79). guide.rs and check-docs pass.
07-contracts.md still lists three Proposal choices and three templates (no Renew, Swap); a later 07 update task should fix it.
Note: RESULTS.md accumulating section says "Machine: unknown" while claims C-78/C-79 name an Apple M4 Max; the page follows the claims.
Manual check: none; covered by ./scripts/preflight.sh

### P4-06 — cbde444

Wrote 21-running-the-network.md in full (services, HW_NETWORK and governance dirs, data layout, by-hand start and links, commands, S18 walk with the flow kept, scenarios, smoke and recovery coverage). guide.rs and check-docs pass.
Interpretation: the by-hand compose commands come from the compose file and recovery.sh and were not run in this task.
Manual check: none; covered by ./scripts/preflight.sh

### P4-07 — c34dae8

Updated 05 (five commands, rule 11 exemption, rule 12 on the moved contract, causes for all codes), 06 (record time per domain, links in batches, evidence between domains), 07 (reassigners, Swap, Renew, pointer to 20), 08 (per domain, pointer to 19). guide.rs and check-docs pass.
Manual check: none; covered by ./scripts/preflight.sh

### P4-08 — 8f1f172

Updated 09 (S13 cross-domain key, S16 forged evidence), 10 (eleven ranked limitations with C-54..C-57, C-36 dropped), 11 (network compose, data layout, switches, scripts), 13 (S13-S21 and 53 assertions, controls, I9-I12, sabotage, mutation, 0.2 replay). guide.rs passes; check-docs on 09, 11, 13 (10 has no diagram, so check-docs on it alone would report no block).
Interpretation: ranking order of the new items is a judgement.
Manual check: none; covered by ./scripts/preflight.sh

### P4-09 — cab873f

Updated 12 (new modules), 14 (new pages mapped, C-36 dropped, "federated" defined, title verbatim), 15 (Daml and Canton credit, three differences), 16 (four decisions), glossary (+federated ledger, stale entries), README (domains and reassignment). guide.rs passes; check-docs over all guide pages: 29 blocks, 0 failed.
Interpretation: page 14 keeps its five sentences and adds a separate section for "federated"; Canton is named only on page 15, per SPEC 6.10.
Manual check: none; covered by ./scripts/preflight.sh

### P4-13 — 4be887f

Six sources in docs/figures/ plus README.md; check-docs.sh parses each whole .mmd file and, in a run without file arguments, fails when docs/figures has none.
Tests: figure_sources_are_parsed, fails_when_no_figure_source_is_found, figure_sources_respect_the_print_rules (check_docs_script.rs).
Real parse run: check-docs.sh docs/figures/*.mmd, 6 blocks, 0 failed (container runner).
Interpretation: labels are all visible text, words are whitespace tokens; the size test accepts only a narrow Mermaid subset (a new figure using other syntax must extend it).
For P4-14: sources carry %% comment first lines; they render.
Manual check: none; covered by ./scripts/preflight.sh

### P4-14 — a783f46

scripts/figures.sh renders the six sources to out/figures/*.pdf and *.png (2121 to 2380 px wide); preflight row `figures` after `docs` (late docker); evidence.sh copies them to out/evidence/figures/.
Tests: figures_script.rs (6), preflight_script::figures_step_follows_docs (summary indices shifted by one), evidence_script::evidence_copies_the_figures.
SPEC 9 q7: the pinned image writes PDF, no fallback.
Interpretation: PNG re-rendered at a whole scale until wide enough, narrower fails; image pin read from check-docs.sh.
mermaid-cli 11.4.2 draws an arrowhead on `---`; network-topology.mmd participant edges are now `follows` arrows. The guide's diagrams using `---` render with arrowheads too (17-domains-and-links.md).
CLAUDE.md's preflight step list does not name `figures`; left unedited.
Manual check: none; covered by ./scripts/preflight.sh

### P4-15 — 5a6d264

Flight closed: verify green; fresh-clone.sh at c8e8b38 exit 0, 1461 s, last line preflight: PASS.
CI run https://github.com/ericmann/headwater/actions/runs/48203578135 success (one dispatch used).
S1-S12 goldens equal the merge base; docs/spikes/daml-lf.md committed; CHANGELOG 0.3.0 completed.
Push: done (origin build/2026-12-08).
Manual check: none; covered by ./scripts/preflight.sh

### R1-01 — be737b6

Tests: reassign.rs rewrote replay_on_resume_... (restart, other assign delivered, resume; asserts last assign id got E_REPLAY via node.submission before Assigned/last_code None); added an_earlier_refusal_settles_refused_when_a_later_assign_gets_replay (target quantum day, restart between send and order, two assigns: E_QUANTUM_DAY then E_REPLAY, Refused, reclaim succeeds) and a_re_signed_submission_is_followed_by_the_journal (ids == [first, resubmitted_as(first)], accepted).
Interpretation: no defect, reassign/mod.rs unchanged. The old replay test failed to reach E_REPLAY; a swallowed assign consumes the chain lane index, so the other delivery must come after a restart supersedes the lane.
Mutants: kukulu_mutate was not available in this run, so the three named mutants were applied by hand and reverted; each failed exactly its new test (replay_on_resume..., an_earlier_refusal..., a_re_signed...).
kukulu_verify all green incl. demo, smoke, recovery.
Manual check: none; covered by ./scripts/preflight.sh
