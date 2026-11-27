# Review: build/2026-11-27
Round: 1

Base `c7dc19f1f788`, head `1d165a8` (plus the feedback commit `883dead`). 73 of 73 tasks done, none blocked or skipped.

## Verdict

CHANGES REQUESTED

`kukulu_verify` (no files) is green: all 12 constraint rules self-test and scan clean, and `cargo check`, `cargo fmt --check`, `clippy -D warnings`, `check-headers.sh` (180 files), `check-deps.sh` (9 members) and `cargo test --workspace --locked` all pass. `NOTICE` is byte-identical to `docs/NOTICE.txt` and only P0-01 touched it. The only `.gitignore` edit is Kukulu's own `.kukulu/worktrees/` line. No task edited CI or editor config. Two findings stop approval: a SPEC 3.6 constraint that the line rules cannot see, and a canon test gap that a mutant exposed.

## Findings

### F1. Category 1 (constraint, SPEC 3.6 / CLAUDE.md "the rest of SPEC 3.6 the reviewer checks by reading"): literal durations and retry counts in binary sources. Task R1-01

SPEC 3.6 says no numeric literal for a duration, size limit, count or threshold may appear outside `crates/hw-types/src/config.rs`, test files and benchmark sweep definitions. CLAUDE.md names this as a reviewer check for the shapes `no-hardcoded-tunables` cannot see. These lines break it:

- `crates/hw-adversary/src/main.rs:22` `const FEED_WAIT_MS: u64 = 1_000;`
- `crates/hw-adversary/src/main.rs:24` `const FEED_TIMEOUT: Duration = Duration::from_secs(10);`
- `crates/hw-adversary/src/main.rs:73` and `:92` `std::thread::sleep(Duration::from_millis(500))`
- `crates/hw-adversary/src/tap.rs:17` `const FORWARD_TIMEOUT: Duration = Duration::from_secs(120);`
- `crates/hw-adversary/src/upstream.rs:15` `const HTTP_TIMEOUT: Duration = Duration::from_secs(30);`
- `crates/hw-cli/src/client.rs:159` `.timeout_global(Some(Duration::from_secs(60)))`
- `crates/hw-cli/src/commands.rs:476` `.timeout_global(Some(Duration::from_secs(10)))`
- `crates/hw-cli/src/demo/adversary_api.rs:27` (`HTTP_TIMEOUT` 60 s), `:30` (`OBSERVE_RETRIES` 60), `:32` (`OBSERVE_PAUSE` 100 ms)

What breaks: these timings do not change when the operator changes `batch.interval_ms`, `submit.max_sequencing_ms` or `demo.max_scenario_secs`. For example, a wider batch interval (S12 runs at 1000 ms) leaves the adversary's 1 s feed poll and `HttpAdversary`'s fixed 6 s observe window (60 × 100 ms) where they were. The rest of the branch already does this correctly: `crates/hw-participant/src/main.rs:41-45` takes its retry and timeout from `batch.interval_ms` and `submit.max_sequencing_ms`; `crates/hw-cli/src/demo/http_env.rs:41` takes its timeout from `demo.max_scenario_secs`; and `hw-bench` keeps its poll timings in `sweeps.rs`, which is exempt.

Minimal fix: take each value from existing `Config` keys, the way the participant and `HttpEnv` do. HTTP timeouts come from `demo.max_scenario_secs` or a multiple of `submit.max_sequencing_ms`. Feed waits come from `submit.max_sequencing_ms`. Retry pauses come from `batch.interval_ms`. The observe window comes from `demo.max_scenario_secs` divided by the pause. Add no new `Config` key.

The mechanical rules miss this whole class: `no-hardcoded-tunables` only sees `name = N` shapes. So the fix also adds a constraint to `docs/kukulu.json` for `Duration::from_(secs|millis|micros)(<digit>` under `crates/`, with the same exemptions as `no-hardcoded-tunables`, and uses this diff's own lines as `shouldMatch` fixtures (F-14).

### F2. Category 3 (tests, mutation): `crates/hw-types/src/canon.rs` length checks not isolated by tests. Task R1-02

Mutants on `crates/hw-types/src/canon.rs`, run with `cargo test --workspace --locked`:

| Mutation | Result |
|---|---|
| `Reader::count`, line 191: `if n > self.max_len` → `if n > self.max_len.saturating_mul(2)` | **survived** |
| `decode_items`, lines 351-353: delete `if n > r.remaining() { return Err(CanonError::Overrun); }` | **survived** |
| `Reader::variant`: `v >= count` → `v > count` | killed (`rejects_unknown_variant`) |
| `from_bytes`: delete the total-input `TooLong` check | killed (`rejects_length_above_max`) |

`rejects_length_above_max` (`crates/hw-types/tests/canon.rs:72`) only hits the per-prefix check in cases where the total-input check, or a 0xffffffff prefix, already rejects. No test gives a prefix above `max_len` inside an input that fits under `max_len`. That case is `TooLong` today and would become `Overrun` under the mutant. P0-04 requires "any length (or total input) above `max_len`" to be rejected as `TooLong`.

The guard that a list count cannot exceed the remaining input is what P0-04 calls "never allocates from an unchecked length". It is observable with a zero-width list item: a count of 5 over an empty remainder must be `Overrun`, and the mutant returns `Ok`. What breaks: a later change can drop either guard and the suite stays green. `decode_batches`, the feed framing every replica reads, relies on the prefix bound.

Minimal fix: add tests only. No source change is expected unless a test exposes a defect.

## Spec issues

- SPEC 5 lists `quantum_day.min_notice_ms` = 3000. The code default is now 1000 (P3-11, through PLAN's tuning decision rule; the 1000 ms runs passed and saved 28.0% of S8's wall time, per `docs/tuning/quantum-day-notice.md`). This is sanctioned by the tuning protocol, not a finding. The owner should update the SPEC 5 table or revert the default.
- SPEC 4 says "Governance keys and the treasury party live in the demo service's volume", and in the same section "The participant is the only process that holds lane seeds and root keys". The build keeps the boundary rule and puts treasury party T on participant a (P3-10). That is the more consistent reading, but SPEC should drop "and the treasury party" from the compose-topology sentence.
- `docs/kukulu.json` `mutation.targeted.cargo` pipes through `tee /dev/stderr`. That fails under `kukulu_mutate` ("No such device or address"), so every targeted mutant reads as killed. Logged as feedback. This review used the full `cargo test --workspace --locked` instead. Changing it to `tee /dev/fd/2` or dropping the `tee` would fix it. This is not a SPEC defect, but it misleads any later reviewer who trusts targeted kills.
- Known-gap candidates: none.

## Manual checks still owed

From HANDOFF.md:

- Phase 0: read `docs/spikes/P0-crypto-crates.md`; run `cargo test --workspace --locked -- sizes --nocapture` and compare with PROTO §3; read each `tests/vectors/*/SOURCE.md`.
- Phase 1: `cargo test -p hw-ledger -- scenario --nocapture` and read the five transcripts.
- Phase 2: `docker compose -f deploy/compose.yaml up`; issue an `Iou` from A to B, transfer to C with `hw`, and confirm `hw status` reports the same `state_digest` on all three participants.
- Phase 3: `./scripts/demo.sh S8` and read `out/transcripts/S8.txt`: the `Iou` B held before the cutover is exercised on a `Static` lane under the same contract id, and `state_digest_D1` equals `state_digest_D2`. `./scripts/demo.sh S10`: T's lane uses are 1 after the create and still 1 after the execute.
- Phase 4: `./scripts/bench.sh` on the target machine and read `docs/bench/RESULTS.md`; `./scripts/demo.sh all` from a fresh clone on a second machine; read `README.md` against `docs/protocol.md` §13.

`Manual check: NOT VERIFIED (human)` for all of the above.

## Notes

- Mutation sample (one or more per module), all killed except the two canon survivors above:
  - hw-ledger:
    - `submission.rs`: Chain lane close on bad signature, Static `seen` insert, `max_uses` off by one.
    - `quantum_day.rs`: effective `<=` changed to `<`.
    - `identity.rs`: supersedes revoke.
  - hw-contracts `proposal.rs`: Execute threshold.
  - hw-crypto `ecdsa_lane.rs`: low-S check.
  - hw-sequencer `core.rs`: record time `max(now, prev+1)`. Killed first by `hw-bench` e2e because cargo stops at the first failing binary; `record_time_follows_clock_when_clock_is_ahead` and `stalled_clock_still_increments_by_one` in `crates/hw-sequencer/tests/core.rs` test it directly.
  - hw-participant `lanes.rs`: the holder rule's `stopped = true`. Killed by an S12 failure, and S7 hung until the 30-minute timeout.
  - hw-cli `transcript.rs`: verdict `holds()`.
  - hw-adversary `escrow.rs`: the observe-before-release gate.
  - hw-bench `arithmetic.rs`: seconds per day.
- Every numbered rule of PROTO §6.1, §4.2, §4.3 and §9 has a `rule_…` test (59 in all). The sampled ones fail when their rule is removed.
- Boundaries hold on reading:
  - `apply` is the only validity decision. The sequencer only decodes and stamps; the participant's lane picking is client-side filtering.
  - Only the participant derives lane or root keys. S2 and the adversary get `sk_i` only through the escrow. The governance keys in hw-cli are the demo's own, as SPEC 5 places them.
- `crates/hw-contracts/src/interpreter.rs:15` `MAX_NESTING = 32` is a recursion guard, not a SPEC 5 tunable. `crates/hw-ledger/src/identity.rs:17` (64-byte label) is the PROTO §4.1 constant. The scenario files' own constants follow CLAUDE.md's scenario protocol. None of these is in F1.
- Every `decode_batches` caller passes `u32::MAX`, as does `hw-adversary`'s genesis decode (`crates/hw-adversary/src/main.rs:70`, `upstream.rs:13`). The frame size is bounded by nothing but memory. No SPEC key covers batch bytes, so this is not a finding.
- P0-13 replaced the planned proptest `different_indexes_and_seeds_give_different_keys` with a deterministic 8×8 sweep, because hw-crypto has no proptest dev-dependency. It is logged and adequate.
- The ledger scenario tests for S8 and S9 patch governance keys into `State` after genesis (`s8::install_governance`) instead of building them into `Genesis`. The compose and in-process demo S8 uses a real genesis, so the protocol path is covered.
- `deploy/compose.yaml:63` makes the demo governance seeds world-readable (`chmod a+r`), so the host-uid demo container can sign. These are demo-only keys, and the choice is documented in HANDOFF.
