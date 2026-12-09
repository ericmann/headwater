# Review

Round: 2

Branch `build/2026-12-08`, base `22f2783`, head `adbdc94`. There are 75 tasks: the 74 of the plan and R1-01. All are done; none is blocked or skipped. This round covers what changed since the round 1 review commit `2996d7b`. That is commit `be737b6` (R1-01), which touches only `crates/hw-participant/tests/reassign.rs`, plus the pipeline's own bookkeeping files.

## Verdict

APPROVED

Categories 1 to 3 are clean across the branch, and no task is blocked or skipped.

## What was checked

- **CI checks.** `prChecks` from `kukulu_status` reads `unknown: no checks reported on the 'build/2026-12-08' branch`. This is not a finding. The only workflow runs on `workflow_dispatch` alone, so a push starts no check. The P4-15 dispatch, run 48203578135, concluded `success`.
- **`kukulu_verify` with no files.** All 26 constraints pass, and no fixture failed its self-test. These all pass:
  - typecheck, fmt and clippy;
  - headers (298 files) and deps (10 members);
  - `cargo test --workspace --locked`.
- **Protected files.** None of these changed against the merge base: `docs/protocol.md`, `docs/scenarios.md`, `NOTICE`, `docs/NOTICE.txt`, `.gitignore`, `.gitattributes`, `.github/` and `docs/transcripts/S1.txt`.
- **R1-01 diff.** It changes only tests; `crates/hw-participant/src/reassign/mod.rs` is unchanged.
  - `replay_on_resume_counts_as_assigned_when_active_on_target` now makes the orchestrator's own assign the submission that gets `E_REPLAY`. It reads that outcome back through `node.submission(id)` before it asserts `Assigned` and `last_code == None`.
  - `an_earlier_refusal_settles_refused_when_a_later_assign_gets_replay` reads both outcomes back from the target ledger (`E_QUANTUM_DAY`, then `E_REPLAY`). It asserts `Refused`, then that `reclaim_reassignment` returns the contract to the source.
  - `a_re_signed_submission_is_followed_by_the_journal` asserts that the journal's id list is exactly `[first, resubmitted_as(first)]`, that the re-signed id is `Accepted`, and that the reassignment completes.
  - Each test reads outcomes from the ledger and assumes none. Tunables come from `config()`.
- **Mutation.** I ran the three mutants named in R1-01's verification on `crates/hw-participant/src/reassign/mod.rs`. I used the targeted `cargo` command with `confirmKill`, filtered on `reassign`, `resume`, `replay_on`, `refusal` and `re_signed`. Each was killed by exactly the test written for it, and the unmutated tree passed on re-run.

| Mutant | Result |
|---|---|
| `Seen::Rejected(Reject::Replay) if active` made `if active && false` | killed (`replay_on_resume_counts_as_assigned_when_active_on_target`, `left: Unassigned right: Assigned`) |
| `&& settles.contains(&code)` made `&& … && false` | killed (`an_earlier_refusal_settles_refused_when_a_later_assign_gets_replay`, `left: Unassigned right: Refused`) |
| `node.resubmitted_as(&last.id)` filtered to `None` | killed (`a_re_signed_submission_is_followed_by_the_journal`, id list mismatch) |

The full-branch review of round 1 stands for everything before `2996d7b`:

- constraints, boundaries and ledger code read against PROTO §6.1, §14.2, §15.1 to §15.3 and §16;
- `Canonical` is the only `Applier` outside test code;
- the known-answer test builds its bytes by hand;
- the mutation sample over 14 files.

## Findings

None.

## Spec issues

- **Correction to round 1.** Round 1 said `CLAUDE.md` "was never updated for 0.3". That was wrong; I read the file from disk for this round. The planner's commits added 0.3 material, and it includes:
  - a `## Flight headwater-0-3 notes` section with the 0.3 principles, paths and facts;
  - the **Vocabulary protocol**;
  - the four new constraints (`reassign-pause-only-in-s17`, `no-allow-legacy-flag`, `spikes-outside-workspace`, `domain-not-a-global`);
  - the `figures` command line;
  - the `links`, `reassign` and `domains` modules in the 0.3 path table.

  Two stale lines remain, both for the owner. No task is queued, because an agent does not edit `CLAUDE.md` on another agent's say-so.
  - Line 14 of the Principles still reads "exactly the 25 codes of PROTO §6.3". The enum has 28 codes, which `crates/hw-types/src/reject.rs` and `crates/hw-types/tests/vocab.rs` confirm, and the 0.3 path table of the same file also says 28.
  - The 0.2 notes' list of `preflight.sh` steps does not include `figures`, which P4-14 added after `docs` (HANDOFF's codebase notes say the same).
- **SPEC 6.10 against CLAUDE.md's guide protocol and reviewer checklist.** SPEC 6.10 requires `15-prior-art.md` to credit Canton, but CLAUDE.md forbids naming a production ledger. SPEC wins, and Canton appears only on page 15. The checklist should state the exception.
- **SPEC 6.3 does not cover an assign rejected with a code other than `E_UNKNOWN_PARTY` or `E_QUANTUM_DAY`.** One example is `E_UNKNOWN_DOMAIN` after an unlink that is later reversed (PROTO §15.5: "until the link returns").
  - The orchestrator never resends such an assign, and `retry_reassignment` refuses it.
  - The user must then submit the `Assign` command through the generic command route, as S21 does.
  - This does not contradict SPEC. It sits uneasily with the SPEC 5 note "It never abandons one".
- **SPEC 7 says `preflight.sh` gains "two rows" but names only one (`figures`).** PLAN.md recorded this; one row was added.
- **The SPEC 5 default for `bench.reassign_count` is 200, but the code's default is now 400.** The tuning protocol changed it (`docs/tuning/reassign-count.md`), so SPEC's table now disagrees with the code.

## Manual checks still owed

These come from HANDOFF.md and are marked "Manual check: NOT VERIFIED (human)".

- Phase 3: the benchmark baselines come from a mix of machines.
  - The `e2e.*` keys and the 0.3 keys of `docs/bench/thresholds.toml` come from the Apple M4 Max.
  - `[machine]` and the older keys still name the earlier AMD host. Claims C-21 to C-32 still carry its values.
  - A slower host may fail the `e2e.*` floor.
- Phase 4: the owner reads `docs/spikes/daml-lf.md`.
- Phase 4: look at the figures before the white paper includes them. Run `./scripts/figures.sh`, then open `out/figures/`.
- After pull request 5, repeat the "contemporary" search. It should find only HANDOFF.md and the flight's records.

## Notes

- **R1-01 applied its mutants by hand.** The implementer reports that `kukulu_mutate` was not available to it, so it applied the three mutants to `reassign/mod.rs` by hand and reverted them. The file is byte-identical to its round 1 state, and this review re-ran the same three mutants through the tool. This is advisory only.
- **The two domains' clocks are ordered in S19.** At `crates/hw-cli/src/demo/s19.rs:95`, `effective_on` takes the `max` of `coop`'s and `bank`'s current clocks to pick one effective time for both. That orders two domains' clocks, which SPEC 3.21's wording covers broadly.
  - It decides nothing. It is the operational coordination PROTO §16 describes, one time proposed to each domain, and it matches what `hw governance quantum-day --domains` does with the host clock.
  - This is advisory only, as in round 1.
- **The white-paper title.** It is the owner's fixed title, "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed", verbatim wherever it appears. `NOTICE` and `docs/NOTICE.txt` keep the earlier title on purpose until pull request 5; no fix is queued for them.
- **Interpretation choices.** Each of HANDOFF's interpretation choices remains the reading most consistent with SPEC and PROTO:
  - nesting bound 4;
  - step 6 also refuses a classical `Static` lane;
  - soak alternates by position;
  - a "delayed" fault is held to at-most-once;
  - R1-01's restart-based test setups.
