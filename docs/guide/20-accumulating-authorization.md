# Accumulating authorization

This page covers how several parties authorize one action over time, each in a transaction of their own, what a lapsed proposal can still do and what such a round costs. It explains the `Treasury` and `Proposal` templates of `PROTO §10`.

## The pattern

In **accumulating authorization** a contract collects one authorization per transaction until it has enough: k-of-n control is built from ordinary single-party authorizations, with no threshold cryptography, no combined signature, and no need for the members to be online together.

The pattern is the `Proposal` template. Each approval is one member's own submission, which archives the proposal and recreates it with that member added to `approvals`. The approvals therefore accumulate in ledger state. `Execute` counts them.

| Choice | Controller | Requires | Effect |
|---|---|---|---|
| `Propose { action, expires_at }` on the `Treasury` | One member, named in the argument | Nothing more | Creates a `Proposal` with no approvals. The `Treasury` is not consumed |
| `Approve { member }` | That member | The member is in `members` and not in `approvals` | Recreates the proposal with the member added |
| `Execute { member }` | That member | At least `threshold` approvals, and record time before `expires_at` | Performs `action` |
| `Expire { member }` | That member | Record time at or after `expires_at` | Archives the proposal |
| `Renew { member, expires_at }` | That member | The two conditions below | Recreates the proposal with no approvals and the new expiry |

Every `Proposal` choice is consuming. The member named in a choice argument must be in `members`, and a condition that fails is `E_CHOICE_FAILED`. Proposing is not approving: the proposer approves like anyone else if the count is to include them. [Contracts](07-contracts.md) has the templates in full, including how the treasury party signs once, when the `Treasury` is created, and never again.

## A round

<!-- flow: accumulating-authorization-round -->

```mermaid
sequenceDiagram
  participant M as Treasury member
  participant A as Participant a
  participant B as Participant b
  participant S as Sequencer
  M->>A: POST /v1/commands (Propose)
  A->>S: POST /v1/submit
  M->>A: POST /v1/commands (Approve)
  A->>S: POST /v1/submit
  M->>B: POST /v1/commands (Approve)
  B->>S: POST /v1/submit
  M->>B: POST /v1/commands (Execute)
  B->>S: POST /v1/submit
  Note over S: the action runs on the last submission
```

## Renewing a lapsed proposal

After `expires_at` a proposal can no longer be executed. It is still active, and a member can close it with `Expire` or return it to the unsigned state with `Renew`. `Renew` has two conditions (`PROTO §10`), and either failing is `E_CHOICE_FAILED`:

| Condition | Test |
|---|---|
| Record time is at or after the current `expires_at`: only a lapsed proposal is renewed | `rule_10_renew_requires_the_proposal_to_have_lapsed` |
| The new `expires_at` is later than the record time | `rule_10_renew_requires_a_later_expiry` |

The recreated proposal keeps the treasury, members, threshold, proposer and action, takes the new expiry and has empty `approvals` (`renew_recreates_with_empty_approvals_and_the_new_expiry`). Approvals given before the renewal no longer count (`approvals_before_a_renew_no_longer_count`): whoever approved the old window has to approve the new one.

## The contract ids of S20

S20 runs a treasury of party T with members A, B and C and a threshold of 2, and lets one proposal lapse. Its transcript is `docs/transcripts/S20.txt`. Values that differ between runs are replaced there by tokens:

| Token | Stands for |
|---|---|
| `<t0>`, `<t1>`, ... | A time, numbered in order of first appearance: the record time of a submission, or an expiry |
| `<contract-1>`, `<contract-2>`, ... | A contract id, numbered in order of first appearance; the same id always gets the same token |
| `<batch>` | The batch height an outcome was read from |
| `<dur>` | An elapsed time |

The proposal's id changes with every accepted choice, because each one archives a contract and creates another (`S20-E1`):

| Step | Outcome | Proposal after it | `approvals` |
|---|---|---|---|
| A proposes `IssueIou { owner: C, amount: 50 }` with a short expiry | `Accepted` | `<contract-1>` | 0 |
| B approves | `Accepted` | `<contract-2>` | 1 |
| B executes, after `expires_at` | `E_CHOICE_FAILED` | `<contract-2>` | 1 |
| C renews to a time that is not later than the record time | `E_CHOICE_FAILED` | `<contract-2>` | 1 |
| C renews to a later time | `Accepted` | `<contract-3>` | 0 |
| A executes | `E_CHOICE_FAILED` | `<contract-3>` | 0 |
| A approves | `Accepted` | `<contract-4>` | 1 |
| C approves | `Accepted` | `<contract-5>` | 2 |
| C executes | `Accepted` | Archived; an `Iou` issued by T to C for 50 exists | none |

A rejected step leaves the contract and its id as they were; the lane link that signed it is still consumed (`PROTO §6.1`). S20 also verifies the evidence bundle of B's approval offline (`S20-E2`) and shows that every submission after the `Treasury` create, nine of them, carried exactly one authorization and that T's lane was used once (`S20-E7`, `C-51`).

## Compared with a threshold signature

A threshold signature scheme would give one signature that k of n key holders produced together. What accumulating authorization gives that it does not:

- Each approval is separately ordered, time-stamped and provable: it has its own record time and an evidence bundle that says which member approved what, and when (`PROTO §8`).
- Members can be on different lane algorithms. Each signs its own submission with its own lane, whether `p256`, `ed25519` or a `Static` lane, and the contract only counts parties.
- There is no key ceremony. No shared key is generated or distributed, and the members are named by their party ids in the contract.

What it costs:

- One transaction per approver, besides the proposal and the execution. Each is sequenced, stored and replayed by every participant of the domain.
- The approval set is public to the domain. Every participant sees every contract on it (`PROTO §13`), so who has approved and who has not is visible while the proposal is open.

## What a round costs

One complete round is the proposal, the approvals and the execution, so a 2-of-3 round is four transactions and a 5-of-7 round is seven. Measured on `p256` lanes:

| | 2-of-3 | 5-of-7 |
|---|---|---|
| Envelopes of one round, in bytes | 1449 (`C-74`) | 2499 (`C-76`) |
| Envelope creating the treasury, once, in bytes | 1059 (`C-75`) | 2023 (`C-77`) |
| Signing and applying one round in process, median ms | 1.44 (`C-78`) | 2.52 (`C-79`) |

The wall times are for one thread of an Apple M4 Max and leave out ordering: over a real stack each step also waits for its batch. The rows come from `docs/bench/RESULTS.md`.
