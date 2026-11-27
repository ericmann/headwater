# Review: build/2026-11-27
Round: 2

Base `c7dc19f1f788`, head `318dd28`. Last review commit `f14de9d`. The round-1 fix tasks R1-01 and R1-02 are both done. 75 of 75 tasks are done, none blocked or skipped.

## Verdict

CHANGES REQUESTED

I ran `kukulu_verify` with every file the fix round touched, and it is green:

- All 13 constraint rules self-test (fixture `null`) and scan clean. That includes the new `no-literal-durations`.
- `cargo check`, `cargo fmt --check`, `clippy -D warnings`, `check-headers.sh` (180 files), `check-deps.sh` (9 members) and `cargo test --workspace --locked` all pass.
- `./scripts/demo.sh all` passes 12 of 12 scenarios over compose, and `./scripts/bench.sh --quick` passes.

`prChecks` reads `unknown: no checks reported on the 'build/2026-11-27' branch`. That is not a finding.

R1-02 is verified: I re-ran both canon mutants with `kukulu_mutate`, and each is killed by its new test. R1-01 removed every literal that F1 listed, and the new rule enforces this. Two of R1-01's own files still have survivors: the new tests check the derivation functions, but not that the HTTP clients use what they derive.

## Findings

### F1. Category 3 (tests, mutation): `HttpAdversary` does not provably use its Config-derived observe window. `crates/hw-cli/src/demo/adversary_api.rs:131-170`. Task R2-01

R1-01 added `observe_retries` and `observe_pause` and stored them in `HttpAdversary`. `http_adversary_observe_window_follows_config` (`crates/hw-cli/tests/http_env.rs:222`) tests only those two pure functions. Nothing tests that `HttpAdversary::call` retries a 404 that many times with that pause.

| Mutation (`crates/hw-cli/src/demo/adversary_api.rs`) | Commands | Result |
|---|---|---|
| `retries: observe_retries(config),` → `retries: 0,` | `cargo test --workspace --locked` | **survived** |
| same | `./scripts/demo.sh all` | **survived** |
| `if status == 404 && attempt < self.retries {` → `status == 405` | `cargo test --workspace --locked` | **survived** |
| `pause: observe_pause(config),` → `pause: Duration::ZERO,` | `cargo test --workspace --locked` | **survived** |
| `observe_retries`: `.checked_div(pause_ms)` → `.checked_div(pause_ms.saturating_mul(2))` | `cargo test --workspace --locked` | killed (`http_adversary_observe_window_follows_config`) |

What breaks: F1 of round 1 was about exactly this window ("`HttpAdversary`'s fixed 6 s observe window" not following `batch.interval_ms`). A later change could drop the retry loop or the derived values and nothing would fail. The demo would then fail only when the adversary loses the race with the batch feed.

Minimal fix: test only. In `crates/hw-cli/tests/http_env.rs`, add a stub axum server that answers `POST /v1/forge/delegation` with 404 for its first K calls and then 200 with `{"envelope_hex":"00"}`, counting the calls. Then assert three things:

- With a Config whose `observe_retries` is at least K, `forge_delegation` succeeds after exactly K+1 calls.
- The elapsed time is at least K × `batch.interval_ms`.
- With a Config whose `observe_retries` is below K, the call returns `Err` after exactly `observe_retries + 1` calls.

### F2. Category 3 (tests, mutation): the `hw` CLI's HTTP timeout is not tested against its Config key. `crates/hw-cli/src/commands.rs:550-559`. Task R2-02

| Mutation (`crates/hw-cli/src/commands.rs`) | Commands | Result |
|---|---|---|
| `http_timeout`: `Duration::from_secs(config.demo.max_scenario_secs.max(1))` → `Duration::from_millis(...)` | `cargo test --workspace --locked` | **survived** |

`commands::http_timeout` sets the timeout for every `hw` command over HTTP (`http_participant`, `sequencer_status`, `run_treasury`) and for `hw-bench`'s rig. The mutant shrinks it from 60 s to 60 ms, and the suite stays green.

What breaks: the CLI could time out early, or ignore `HW_DEMO_MAX_SCENARIO_SECS`, and no test would notice.

Minimal fix: test only. Add a test in `crates/hw-cli/tests/cli.rs` that runs the `hw` binary (`env!("CARGO_BIN_EXE_hw")`) as `hw status --sequencer <url>` against a local axum server whose `/v1/health` handler sleeps about 1.5 s before answering. Assert:

- With `HW_DEMO_MAX_SCENARIO_SECS=1`, the command exits nonzero.
- With `HW_DEMO_MAX_SCENARIO_SECS=5`, it exits zero and prints the height.

## Spec issues

These are carried from round 1 and still open for the owner:

- SPEC 5 lists `quantum_day.min_notice_ms` = 3000, but the code default is 1000 (P3-11, through the tuning protocol). Either update the SPEC 5 table or revert the default.
- SPEC 4's compose-topology sentence says "Governance keys and the treasury party live in the demo service's volume". This contradicts "The participant is the only process that holds lane seeds and root keys". The build puts T on participant a. SPEC should drop "and the treasury party".
- `docs/kukulu.json` `mutation.targeted.cargo` pipes through `tee /dev/stderr`, which fails under `kukulu_mutate`. This review again passed `commands: ["cargo test --workspace --locked"]` instead. Changing it to `tee /dev/fd/2` would fix it.
- Known-gap candidates: none.

## Manual checks still owed

From HANDOFF.md:

- **Phase 0:**
  - Read `docs/spikes/P0-crypto-crates.md`.
  - Run `cargo test --workspace --locked -- sizes --nocapture` and compare with PROTO §3.
  - Read each `tests/vectors/*/SOURCE.md`.
- **Phase 1:** run `cargo test -p hw-ledger -- scenario --nocapture` and read the five transcripts.
- **Phase 2:** run `docker compose -f deploy/compose.yaml up`. Issue an `Iou` from A to B, transfer it to C with `hw`, and confirm that `hw status` reports the same `state_digest` on all three participants.
- **Phase 3:**
  - Run `./scripts/demo.sh S8` and read `out/transcripts/S8.txt`. Confirm that the `Iou` B held before the cutover is exercised on a `Static` lane under the same contract id, and that `state_digest_D1` equals `state_digest_D2`.
  - Run `./scripts/demo.sh S10` and confirm that T's lane uses are 1 after the create and still 1 after the execute.
- **Phase 4:**
  - Run `./scripts/bench.sh` on the target machine and read `docs/bench/RESULTS.md`.
  - Run `./scripts/demo.sh all` from a fresh clone on a second machine.
  - Read `README.md` against `docs/protocol.md` §13.
- **Round 1:** none of R1-01's and R1-02's human checks has been done.

`Manual check: NOT VERIFIED (human)` for all of the above.

## Notes

- Mutants checked this round:
  - `crates/hw-types/src/canon.rs`:
    - `Reader::count` `n > self.max_len` → `n > self.max_len.saturating_mul(2)`: killed by `length_prefix_above_max_is_too_long_even_when_input_fits` (TooLong vs Overrun, confirmed with `confirmKill`).
    - Deleting the `n > r.remaining()` guard in `decode_items`: killed by `list_count_above_remaining_input_is_overrun`.
  - `crates/hw-adversary/src/upstream.rs`: `timings` `retry_pause` from `submit.max_sequencing_ms` in place of `batch.interval_ms`: killed by `adversary_timings_follow_config`.
- I did not mutate the plumbing in `crates/hw-adversary/src/main.rs` and `tap.rs` (the feed wait and the tap's forward timeout). Those are in the binary, and only the compose demo reaches them.
- The "derive a timeout from `demo.max_scenario_secs`" formula `Duration::from_secs(config.demo.max_scenario_secs.max(1))` now appears four times:
  - `hw_cli::commands::http_timeout`
  - `hw_cli::demo::adversary_api::http_timeout`
  - inline in `crates/hw-cli/src/demo/http_env.rs:40`
  - `hw_adversary::upstream::timings`

  `HttpEnv::new` could call one of the helpers. This is readability only.
- R1-01 also edited `crates/hw-bench/src/main.rs`, which was outside its listed files, for the new `HttpParticipant::new` signature. The change is logged in HANDOFF and is mechanical. `hw-bench` may import `hw-cli`.
- `HttpAdversary`'s observe window is now the whole scenario budget (`demo.max_scenario_secs`). One adversary call for a key that is never observed can therefore use the scenario's whole time budget before it fails. That matches R1-01's instruction, and only the failure path pays it.
- R1-01's tests use literal `Duration::from_secs(30)` and literal intervals. They sit in exempt `tests/` directories.
