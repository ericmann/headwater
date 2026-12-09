# Review

Round: 1

Branch `build/2026-12-08`, base `22f2783`, head `af27e8b`. 74 tasks, all done, none blocked or skipped.

## Verdict

CHANGES REQUESTED

One category 3 finding. Categories 1 and 2 are clean.

## What was checked

- `kukulu_verify` with no files: all 26 constraints pass, and no fixture failed its self-test. typecheck, fmt, clippy, headers (298 files), deps (10 members) and `cargo test --workspace --locked` are all green.
- Files that must not change: `docs/protocol.md`, `docs/scenarios.md`, `NOTICE`, `docs/NOTICE.txt`, `.gitignore`, `.gitattributes` and `.github/` are unchanged against the merge base. `docs/transcripts/S1.txt` to `S12.txt` are unchanged. Only `S13.txt` to `S21.txt` were added.
- Ledger code was read against PROTO §6.1, §14.2, §15.1 to §15.3 and §16: `crates/hw-ledger/src/links.rs`, `reassign.rs`, and the diffs to `submission.rs`, `apply.rs`, `quantum_day.rs` and `state.rs`. Every step comes in protocol order with the protocol's code:
  - Rule 11 is skipped for `Assign` only.
  - Rule 12 uses the moved contract.
  - Assign step 6 records `Refused` before it returns `E_QUANTUM_DAY`.
  - Reclaim accepts a link that is on file but inactive.
  - Nonces are kept when a link record is replaced.
  - A foreign record time appears only inside `reassignment_id`.
  - Evidence is verified inside `apply` with `hw_ledger::evidence::verify_evidence`, the function `hw evidence verify` calls.
- `Canonical` is the only `Applier` outside test code.
- The known-answer test `reassign_vectors.rs` builds its bytes by hand and does not call `canon` or the functions under test.
- Every acceptance test named in PLAN.md exists, except `not_yet_built_is_exactly_the_unregistered_scenarios` and `pending_guide_sections_are_still_uncited`. Both were removed on purpose with their interim lists (P2-19, P4-01).
- Mutation sample, all with the targeted `cargo` command:

| File | Mutant | Result |
|---|---|---|
| `crates/hw-ledger/src/reassign.rs` | assign step 3 removed | killed (`assign_step_3_replay`) |
| | step 6 ignores the source's authorizations | killed |
| | reclaim requires an active link | killed |
| `crates/hw-ledger/src/links.rs` | nonces dropped on replacement | killed |
| `crates/hw-ledger/src/submission.rs` | rule 11 applied to `Assign` | killed |
| `crates/hw-contracts/src/swap.rs` | `Settle` expiry `>=` changed to `>` | killed |
| `crates/hw-contracts/src/proposal.rs` | `Renew` later-expiry check weakened | killed |
| `crates/hw-types/src/canon.rs` | bool byte 2 accepted | killed |
| | nesting bound lifted | killed |
| `crates/hw-sim/src/invariants.rs` | I9 disabled | killed |
| `crates/hw-sim/src/oracle.rs` | assign step 7 dropped | killed |
| `crates/hw-participant/src/domains.rs` | 0.2 layout ignored | killed |
| | ambiguous domain resolved silently | killed |
| `crates/hw-cli/src/network.rs` | `Refused` exits 1 | killed |
| `crates/hw-sequencer/src/core.rs` | label hard-coded | killed |
| `crates/hw-bench/src/e2e.rs` | driver in-flight formula | killed |
| `crates/hw-adversary/src/forge.rs` | re-attestation skipped | killed |
| `crates/hw-participant/src/reassign/mod.rs` | 6 mutants | 4 survived (below) |

## Findings

### 1. Category 3: the orchestrator's E_REPLAY, earlier-refusal and re-sign paths are untested (R1-01)

`crates/hw-participant/src/reassign/mod.rs`. Three mechanics are untested. Each mutant survived the orchestrator, restart, scenario and network tests (`reassign`, `resume`, `restart`, `scenario_s1*`, `scenario_s2*`, `net_inproc`, `negative_s1*`, `negative_s2*`, `faults`).

- **Line 322, `Seen::Rejected(Reject::Replay) if active => Assigned`.** SPEC 6.3 says the orchestrator "treats `E_REPLAY` on resume as 'already done' after confirming the contract is active on the target". I made this arm `if active && false`, and then made it `panic!()`. Both mutants survived, so no test ever reaches the arm.
  - `replay_on_resume_counts_as_assigned_when_active_on_target` (`crates/hw-participant/tests/reassign.rs:478`) passes without it. When the wire comes back, the orchestrator's own tracked assign is the one sequenced and accepted. The test's "somebody else" assign is the one that gets `E_REPLAY`, and the orchestrator never sees it.
  - What breaks: if the arm is lost, or never worked, a resumed reassignment whose assign another party delivered stays `Unassigned` with `last_code = E_REPLAY` forever. `hw reassign` then exits 3 for a contract that has arrived. No test notices.
- **Line 81, `settles.contains(&code)`.** This code lets an `E_QUANTUM_DAY` on an earlier assign settle the step as `Refused` even when a later duplicate got `E_REPLAY`. Disabling it (`&& false`) survived.
  - What breaks: a refused reassignment whose assign was sent twice is stuck in `Unassigned`. `reclaim_reassignment` then refuses it with `WrongState`, and the owner cannot reclaim through the API.
- **Line 106, `follow()`.** This adopts the id under which the node re-signed a submission (holder rule). Making `resubmitted_as` always `None` survived.
  - What breaks: after a re-sign, the journal tracks an id that will never be sequenced. Whether the step still completes is not shown.

Minimal fix: tests only, unless a test exposes a defect (then fix it in `reassign/mod.rs` under the defect protocol).

1. Rewrite `replay_on_resume_counts_as_assigned_when_active_on_target` so that the orchestrator's own assign is the submission rejected `E_REPLAY`. For example, take the wire down with `swallow` so nothing is tracked, deliver the other assign first, then resume. Assert that status explicitly through `node.submission(id)` for the entry's last `assign_submissions` id before checking `Assigned` and `last_code == None`.
2. Add `an_earlier_refusal_settles_refused_when_a_later_assign_gets_replay`.
3. Add `a_re_signed_submission_is_followed_by_the_journal`. Force a re-sign through the node's holder-rule path. Assert that the entry's submission list gains the new id and that the reassignment completes.

## Spec issues

- **CLAUDE.md was never updated for 0.3.** SPEC 8 Phase 0 lists "`CLAUDE.md` flight notes", but no task in PLAN.md writes them, and `CLAUDE.md` still reads as the 0.2 file:
  - The heading is "Flight headwater-0-2 notes".
  - It says "exactly the 25 codes of PROTO §6.3", but there are now 28.
  - Its module map has no `links`, `reassign` or `domains`.
  - Its preflight step list has no `figures`.
  - It has no "vocabulary protocol", although PLAN.md cites one about a dozen times.
  - The four constraints added in `docs/kukulu.json` (`reassign-pause-only-in-s17`, `no-allow-legacy-flag`, `spikes-outside-workspace`, `domain-not-a-global`) are not listed under its `## Constraints`.

  This is for the owner. No fix task is queued, because an agent may not change `CLAUDE.md` on another agent's say-so.
- **SPEC 6.10 against CLAUDE.md's guide protocol and reviewer checklist.** SPEC 6.10 requires `15-prior-art.md` to credit Canton, but CLAUDE.md forbids naming a production ledger. SPEC wins, and Canton appears on page 15 only. The checklist should state the exception.
- **SPEC 6.3 is silent on an assign rejected with a code other than `E_UNKNOWN_PARTY` or `E_QUANTUM_DAY`.** For example, `E_UNKNOWN_DOMAIN` after an unlink that is later reversed (PROTO §15.5: "until the link returns"). The orchestrator never resends such an assign, and `retry_reassignment` refuses it. The user must submit the `Assign` command through the generic command route, as S21 does. This does not contradict SPEC, but it sits uneasily with the SPEC 5 note "It never abandons one".
- **SPEC 7 says `preflight.sh` gains "two rows" but names one (`figures`).** PLAN.md recorded this; one row was added.
- **SPEC 5 `bench.reassign_count` default is 200; the code's default is now 400.** This was changed under the tuning protocol (`docs/tuning/reassign-count.md`), so SPEC's table now disagrees.

## Manual checks still owed

From HANDOFF.md, Manual check: NOT VERIFIED (human).

- Phase 3: the benchmark baselines come from a mix of machines.
  - The `e2e.*` keys and the 0.3 keys of `docs/bench/thresholds.toml` come from the Apple M4 Max.
  - `[machine]` and the older keys still name the earlier AMD host, and claims C-21 to C-32 are still its values.
  - A slower host may fail the `e2e.*` floor.
- Phase 4: the owner reads `docs/spikes/daml-lf.md`.
- Phase 4: look at the figures (`./scripts/figures.sh`, then `out/figures/`) before the white paper includes them.
- After pull request 5: repeat the "contemporary" search. It should find only HANDOFF.md and the flight's records.

## Notes

- `crates/hw-cli/src/demo/s19.rs:95`: `effective_on` takes the `max` of `coop`'s and `bank`'s current clocks to pick one effective time for both. This orders two domains' clocks, which SPEC 3.21 words broadly.
  - It decides nothing. It is the operational coordination PROTO §16 describes (one time proposed to each domain), as `hw governance quantum-day --domains` does with the host clock. Over compose the two clocks are the same clock.
  - Advisory only. A later edit could use the host clock, as the CLI does.
- The white-paper title change was folded into the P1-05 (`Assign`) commit and also edited the archived `docs/flights/headwater-0-2/SPEC.md` and `PLAN.md`. The owner directed the change. The title is verbatim everywhere it appears. `NOTICE` and `docs/NOTICE.txt` keep the earlier title on purpose (pull request 5); no fix is queued for them.
- HANDOFF's interpretation choices are each the reading most consistent with SPEC and PROTO:
  - Nesting bound 4: the deepest record, `Reclaim`, nests two.
  - Step 6 also refuses a classical `Static` lane: only bench config can create one, and §16 says no classical authorization is accepted.
  - Soak alternation by position.
  - "Delayed" fault held to at-most-once.
- Three earlier phase-end pushes failed on the SSH agent. The P4-15 push succeeded, so the remote now has the branch.
