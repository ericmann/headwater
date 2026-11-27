# Handoff: initial build

- Branch: `build/2026-11-27`
- Base commit: `c7dc19f1f788` (merge base with `main`)
- Head commit when this was written: `ac77b53`
- Tasks: 73 done, 0 blocked, 0 skipped, 0 open (`kukulu_status`).
- Verification at the end: constraints, `cargo fmt`, `clippy -D warnings`, header and dependency checks and `cargo test --workspace --locked` green; `./scripts/demo.sh all` 12 of 12 scenarios passing over compose; `./scripts/bench.sh --quick` green; one full `./scripts/bench.sh` run committed as `docs/bench/RESULTS.md`.

## Blocked and skipped tasks

None.

## Interpretation choices

Tasks P0-01 to P3-04 and their choices are in `docs/PROGRESS.md` (each task's log entry carries an `Interpretation:` line). The ones from the last stretch of the run, with task ids:

- P3-05: the threshold-crate check in S10 reads `Cargo.lock` through `include_str!`, because the `ledger-purity` constraint bans `std::fs` in the ledger tests. The existing test `rule_6_1_12_empty_scope_allows_every_template` used `Treasury` as its unknown template and now uses `Nonesuch`, since `Treasury` is registered.
- P3-06: a `Static` lane's key is `derive_lane_key(seed, 0)` from a 32-byte keystore seed. "Effective" means `state.quantum_day <= latest verified record time`. Chain lanes are preferred before the cutover and only `Static` lanes are used after it. A command rejected `E_QUANTUM_DAY` that is not pinned to a lane is queued for re-signing on a `Static` lane. Classical lanes are not re-anchored after the cutover.
- P3-07: `hw governance init` without `--if-missing` refuses to overwrite existing key files. `DemoEnv::schedule_quantum_day` returns `E_MALFORMED` when the record cannot be submitted or is never sequenced. `deploy/compose.yaml` now makes the member seeds world-readable (`chmod a+r`), because `scripts/demo.sh` runs the demo container as the host user (see Codebase notes).
- P3-08: `treasury_create` takes a `TreasuryTerms` struct to stay under clippy's argument limit. There is no `Busy` retry while collecting co-authorizations, since a retried `authorize` would consume a second link.
- P3-09: S8 reads D1 as the digest of the last batch whose `last_time` precedes the effective time and D2 from the later of the two rejection batches. S9 offsets (T' = notice + 1 s, T = notice + 6 s, later record = notice + 5 s) are named constants.
- P3-10: T and A share participant a, so the four-party create goes through a `Via` wrapper (a `RefCell` over the demo environment) so one participant can be lead and co-signer at once. After the quantum day a throwaway registration is sequenced so every participant sees the cutover and moves to `Static` lanes before the Static-lane run.
- P3-11: the quantum-day notice default changed from 3000 to 1000 ms (see the table below).
- P4-01: `observe_body` takes an explicit `sealed` flag; the forged delegation's lane seed is the recovered secret itself; `recover` sleeps tau through an injected sleeper before reading the escrow.
- P4-02: `QueueAccess` takes `&self` and `front_run` takes `&dyn QueueAccess`. The front-run forgery's next commitment is all zeros, one nobody can open. `Observed::counts` was added (outside the task's files) for `GET /v1/observed`.
- P4-03: `LocalAdversary` repeats the API handlers over the `hw_adversary` library, advancing the test clock by tau instead of sleeping. The in-process tap is a `TapLink` around `InMemoryLink`, active when `HW_PARTICIPANT_SEQUENCER_URL` is set. `HttpAdversary` retries a 404 for up to six seconds because the service follows the batch feed in the background.
- P4-04: an in-process `Pacer` stands in for the sequencer's batch timer (`wait_ms` steps time and ticks once per whole `batch.interval_ms`; a settle counts as a tick). `LocalAdversary::front_run` (in `adversary_api.rs`, outside the task's files) refuses the in-memory queue unless `HW_DEBUG_QUEUE=1`. The S12 warm-up polls the batch feed several times per interval instead of using `settle`, because the HTTP settle waits a full quiet interval and loses the tick phase.
- P4-06: `model.rs` holds an optional section and row type for all nine measurements from the start, because the later bench tasks do not list it. Verify time is the repeated verification of one signature; sign time uses a distinct message per operation.
- P4-07: `Counts` gained `transactions` (full 20,000, quick 200). `measure_exact` runs a mode under a config exactly as given, which is how the allow-flag test shows `direct-ecdsa` is refused under the default config. `hw-bench` needed `serde_json`'s `float_roundtrip` feature (a P4-06 flake, fixed here, outside the task's files).
- P4-08: report numbers print with Rust's shortest round-trip formatting (the same text `serde_json` writes), units sit in column headers, and prose outside headings carries no digits, so a test can check every number against the JSON text.
- P4-09: workers each own one participant; each records (submission id, send time) and the follower records (submission id, batch arrival time); the two are joined after the run. Only submissions published inside the measured window count toward throughput and latency. `compose.bench.yaml` repeats the `Config` key list for the `bench` service because YAML anchors do not cross files.
- P4-10 and P4-11: the ten tuning runs ran in one background script, each a separate `bench.sh --quick` call. `docs/bench/RESULTS.md` is committed exactly as generated; `grep -c '^## '` gives 11, not 9, because the generator also writes "Machine and run" and "What this report is" as level-two headings (the nine measurement sections are the `## Measurement` ones).
- P4-12: README scenario entries are checked against the titles `hw demo --list` registers.

## ⚠️ ASSUMPTION config keys

| Key | Current default | Tuned |
|---|---|---|
| `batch.interval_ms` | 50 | Yes (P4-10): kept. 200 gave +14% throughput but a worse p99 (201.8 ms against about 92 ms); 10 halved throughput |
| `batch.max_entries` | 2000 | Yes (P4-10): kept; 500 and 8000 within noise |
| `lane.pipeline_depth` | 8 | Yes (P4-10): kept; 1 loses 43% of throughput, 32 gains 1% |
| `lane.max_uses` | 10000 | Yes (P2-11, `docs/tuning/lanes.md`): kept |
| `lane.ttl_secs` | 3600 | Yes (P2-11): kept |
| `lane.lanes_per_party` | 4 | Yes (P2-11): kept |
| `submit.max_sequencing_ms` | 2000 | Yes (P2-11): kept |
| `quantum_day.min_notice_ms` | **1000** | Yes (P3-11): **changed from 3000**. 1000 passed all runs of S8 and S9 and saved 28.0% of S8's wall time (over the 20% bar). SPEC 5's table still says 3000 and now disagrees with `crates/hw-types/src/config.rs` |
| `demo.max_scenario_secs` | 60 | Yes (P2-18): kept; the slowest scenario is S12 at about 16.6 s |
| `adversary.tau_ms` | 200 | Yes (P4-05): kept; nine runs of S11 and S12 passed at 20, 200 and 1000 |
| `bench.target_tps` | 10000 | Not tunable (arithmetic only); measured `headwater-p256` is about 418 tps in the quick runs and 305.5 in the full run |

## What a human must check by hand

- Phase 1 and 2 checks are listed in their phase-end log entries in `docs/PROGRESS.md` (P1 and P2 final tasks).
- Phase 3: run `./scripts/demo.sh S8` and read `out/transcripts/S8.txt`: the `Iou` B held before the cutover is exercised on a `Static` lane under the same contract id, and `state_digest_D1` equals `state_digest_D2`. Also run `./scripts/demo.sh S10` and read T's lane uses (1 after the create, still 1 after the execute). `Manual check: NOT VERIFIED (human)`.
- Phase 4: run `./scripts/bench.sh` on the target machine and read `docs/bench/RESULTS.md`; run `./scripts/demo.sh all` from a fresh clone on a second machine; read `README.md` against `docs/protocol.md` section 13. `Manual check: NOT VERIFIED (human)`.

## Codebase notes

- `scripts/demo.sh` runs the demo container as the host uid, but the sequencer container creates the governance seeds as uid 10001 with mode 0600. The demo then cannot sign a `QuantumDay` (symptom: `E_MALFORMED` from `schedule_quantum_day`). The compose sequencer command therefore runs `chmod a+r /governance/member-*.key`. These are demo-only keys.
- A participant only learns that a quantum day is effective when a batch with record time at or after it is applied. Tests and scenario S10 sequence a throwaway record (a registration) after the effective time so every node switches to `Static` lanes.
- `RefCell<&mut dyn DemoEnv>` is invariant in its lifetime: build such a cell in its own function that takes the environment by reborrow, or the borrow checker will not release it.
- `serde_json` needs the `float_roundtrip` feature for an `f64` results file to round-trip exactly (`hw-bench`).
- Over compose a quantum day is one-shot per ledger, so S8 and S9 cannot share an environment; `demo.sh` gives each scenario a fresh one.
- `COMPOSE_PROFILES` in a scenario's `.env` file (S11, S12) activates the `adversary` service through `demo.sh`'s `--env-file`.
- Raising `HW_BATCH_INTERVAL_MS` slows every `HttpEnv::settle` (it waits a quiet interval), so S12's wider interval makes it the slowest scenario at about 16.6 s.
- The ledger recomputes `state_digest` over every active contract in each batch, so end-to-end throughput falls as a long benchmark run accumulates contracts (the first mode measured in a run sees the highest rate). `docs/bench/RESULTS.md` reports what was measured.
- A shell helper that assigns a variable another loop uses will silently clobber it; the first attempt at the P4-05 loops did this (reported in `docs/tuning/adversary-tau.md`).

## For a reviewer who has not seen this code

- Layout: `hw-types` (canonical encoding, records, `Config`), `hw-crypto` (every scheme behind a trait, Falcon for benchmarks only), `hw-contracts` (`Iou`, `Treasury`, `Proposal`), `hw-ledger` (pure validation, batches, evidence), `hw-sequencer`, `hw-participant` (keystore, lanes, holder rule, `Static` lanes and the automatic switch), `hw-cli` (`hw`, scenarios S1 to S12, `treasury`, `governance`, `quantum-day`), `hw-adversary` (observation log, escrow reader, forgeries, tap, front-runner, control API) and `hw-bench` (measurements 1 to 9 and the report).
- The `adversary-no-keystore` constraint is why `hw-adversary` reads keys only from the escrow file; the escrow is off unless a scenario's settings turn it on.
- `HW_DEBUG_QUEUE=1` appears only in `deploy/scenarios/S12.env`.
- The pipelining leak is recorded, not fixed: `docs/spikes/pipelining.md`. Its first idea (detect the leak when submission `i` is finally sequenced, because the commitment of a rejected reveal is the next open commitment) looks promising and needs a protocol change.
- SPEC 5's `quantum_day.min_notice_ms` row (3000) disagrees with the code default (1000); decide whether to edit SPEC or revert the default.

## Round 1

Review-fix round: 2 tasks, both done, none blocked. Head at the end of the round: 284b9c3 (after run_finish, see the PR).

- R1-01 (F1): adversary and CLI HTTP timeouts, feed wait, retry pauses and observe window now come from Config (`hw_adversary::upstream::timings`, `hw_cli::demo::adversary_api::{http_timeout, observe_pause, observe_retries}`, `hw_cli::commands::http_timeout`). No new Config key and no default changed. Interpretation: feed wait = submit.max_sequencing_ms, feed timeout = 4x that, retry pause = batch.interval_ms, HTTP timeout = demo.max_scenario_secs, retries = max_scenario_secs*1000/interval_ms. New constructor signatures: `HttpParticipant::new(base, timeout)`, `HttpUpstream::new(base, timeout)`, `Tap::new(upstream, observed, timeout)`, `HttpAdversary::new(base, &Config)`; hw-bench/src/main.rs (outside the listed files) updated to match. New constraint `no-literal-durations` in docs/kukulu.json. Tests: `adversary_timings_follow_config`, `http_adversary_observe_window_follows_config`.
- R1-02 (F2): two tests in crates/hw-types/tests/canon.rs kill the two surviving canon.rs mutants. canon.rs unchanged. I applied each mutant by hand (kukulu_mutate was not available to me); a reviewer should re-run kukulu_mutate.
- Human check: NOT VERIFIED (human) for both.

## Round 2

Branch build/2026-11-27, head ec161be. Tasks: 77 done, 0 blocked, 0 skipped.

- R2-01: test-only. `http_adversary_retries_404_within_its_config_window` in crates/hw-cli/tests/http_env.rs kills the `retries: 0`, `pause: Duration::ZERO` and `404 -> 405` mutants in adversary_api.rs.
- R2-02: test-only. `sequencer_status_timeout_follows_max_scenario_secs` in crates/hw-cli/tests/cli.rs kills the `from_secs -> from_millis` mutant in commands.rs `http_timeout`.
- No source changes, no Interpretation choices, no config keys touched.
- kukulu_mutate was not available to the implementer; each mutation was applied by hand and restored, and each made its test fail.
- Manual check: none beyond the above.
