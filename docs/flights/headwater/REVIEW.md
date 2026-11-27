# Review: build/2026-11-27
Round: 3

Base `c7dc19f1f788`, head `737d9d9`. Last review commit `f79c0d4`. Both round-2 fix tasks, R2-01 and R2-02, are done. All 77 tasks are done, and none is blocked or skipped.

## Verdict

APPROVED

Since `f79c0d4` the branch has changed only two test files (`crates/hw-cli/tests/http_env.rs` and `crates/hw-cli/tests/cli.rs`), plus `docs/HANDOFF.md`, `docs/PROGRESS.md` and `.kukulu/state.json`. The round made no source change and no edit to `.gitignore`, `.gitattributes`, editor config or CI config. Rounds 1 and 2 reviewed the rest of the branch, and nothing outside these files has changed since.

I ran `kukulu_verify` with both test files and it is green:

- All 13 constraint rules pass their self-tests (fixture `null`) and find no hits.
- `cargo check`, `cargo fmt --check`, `clippy -D warnings`, `check-headers.sh` (180 files), `check-deps.sh` (9 members) and `cargo test --workspace --locked` all pass.
- `./scripts/demo.sh all` passes all 12 scenarios over compose.

`prChecks` reads `unknown: no checks reported on the 'build/2026-11-27' branch`. That is not a finding. Clean-room mode is not active.

## Findings

None.

### R2-01 verified

`http_adversary_retries_404_within_its_config_window` (`crates/hw-cli/tests/http_env.rs:268`) sets up a stub `POST /v1/forge/delegation` that answers 404 K times and then 200. It checks two cases:

- With a wide window, the call succeeds after exactly K+1 calls and takes at least K × `batch.interval_ms`.
- With a narrow window, the call fails after exactly `observe_retries + 1` calls.

I ran `kukulu_mutate` (commands `["cargo test --workspace --locked"]`) on `crates/hw-cli/src/demo/adversary_api.rs`:

| Mutation | Result | Failing test and assertion |
|---|---|---|
| `retries: observe_retries(config),` → `retries: 0,` | killed (confirmed with `confirmKill`) | the new test, at `is_ok` |
| `pause: observe_pause(config),` → `pause: Duration::ZERO,` | killed | the new test, at the elapsed check (2.8 ms) |
| `status == 404 &&` → `status == 405 &&` | killed | the new test, at `is_ok` |
| `http_timeout`: `Duration::from_secs(...)` → `Duration::from_millis(...)` | killed | `http_adversary_observe_window_follows_config` and the new test |
| `attempt < self.retries` → `attempt <= self.retries` | survived | none (see Notes) |

### R2-02 verified

`sequencer_status_timeout_follows_max_scenario_secs` (`crates/hw-cli/tests/cli.rs:342`) runs the `hw` binary as a subprocess against a `/v1/health` stub that sleeps 1.5 s. The environment variable is set on the child process only.

On `crates/hw-cli/src/commands.rs`, the mutant `Duration::from_secs(config.demo.max_scenario_secs.max(1))` → `Duration::from_millis(...)` is killed. The failure is the new test's success assertion, with `hw: transport: timeout: global`.

## Spec issues

These carry over from rounds 1 and 2 and are still open for the owner:

- **Notice default.** SPEC 5 lists `quantum_day.min_notice_ms` = 3000, but the code default is 1000 (changed in P3-11 under the tuning protocol). Either update the SPEC 5 table or revert the default.
- **Who holds the treasury party.** SPEC 4's compose-topology sentence says "Governance keys and the treasury party live in the demo service's volume". That contradicts "The participant is the only process that holds lane seeds and root keys". The build puts T on participant a. SPEC should drop "and the treasury party".
- **Targeted mutation command.** `docs/kukulu.json` `mutation.targeted.cargo` pipes through `tee /dev/stderr`, which earlier reviews found fails under `kukulu_mutate`. This review again passed `commands: ["cargo test --workspace --locked"]` instead. Changing it to `tee /dev/fd/2` would fix it.
- **Known-gap candidates:** none.

## Manual checks still owed

From HANDOFF.md and the phase-end log entries:

- **Phase 0:**
  - Read `docs/spikes/P0-crypto-crates.md`.
  - Run `cargo test --workspace --locked -- sizes --nocapture` and compare the output with PROTO §3.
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
- **Rounds 1 and 2:** none of the human checks for R1-01, R1-02, R2-01 and R2-02 has been done. The implementer could not use `kukulu_mutate` and applied the mutants by hand. This review has now re-run them with the tool (see above).

`Manual check: NOT VERIFIED (human)` for all of the above.

## Notes

- **Advisory survivor in `crates/hw-cli/src/demo/adversary_api.rs:169`.** The mutant `attempt < self.retries` → `attempt <= self.retries` survives. It is close to equivalent. On the last attempt it adds one extra `pause` and then falls out of the loop to `Err("adversary: the key was never observed")` instead of returning the 404 text. The call count and the `Err` result do not change.
  - This round is past `review.mutationFixRounds` (2), so it is not a task.
  - A test that wanted to pin it would assert the narrow-window error message, or that the elapsed time is below `(retries + 1) × pause`.
- **Repeated timeout formula.** `Duration::from_secs(config.demo.max_scenario_secs.max(1))` still appears in four places: `commands::http_timeout`, `adversary_api::http_timeout`, inline in `http_env.rs:40`, and `hw_adversary::upstream::timings`. This is readability only.
- **Long observe window.** `HttpAdversary`'s observe window is still the whole scenario budget, as R1-01 specified. Only the failure path pays for it.
