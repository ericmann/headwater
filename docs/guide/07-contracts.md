# Contracts

This page covers the contract model: what a template declares, how the interpreter decides whether a command is authorized, the four built-in templates `Iou`, `Treasury`, `Proposal` and `Swap`, which templates can move between domains, and how k of n members control the treasury with no threshold signature. It explains `PROTO §10` (contracts and authorization) and, for the contract-store digest, `PROTO §8`. How a command reaches the interpreter is on `05-submissions.md`; the template code is in `crates/hw-contracts/`.

## Templates

The contract model follows the signatory, controller and observer structure of Daml, which `15-prior-art.md` cites. A **template** is native Rust, registered at build time. There is no contract language and no VM. A **contract** is

```text
Contract { id: [32], template: string, args: bytes, signatories: set<party>, observers: set<party>, created_at: u64 }
contract_id = H("hw/contract-id/v1", submission_id || u32(create index within the transaction))
```

so a contract id is fixed by the submission that creates it and the position of the create inside it. A template declares:

- its argument type, decoded from `args` (an argument that does not decode is `E_BAD_ARGS`);
- `signatories(args)`: the parties that must authorize its creation and whose authority its choice bodies carry;
- `observers(args)`: parties that may see it without authorizing it. In this protocol every participant sees every contract regardless (`PROTO §13`);
- an optional `amount(args)`, which `scope.max_amount` bounds (rule 12 of `PROTO §6.1`);
- its **reassigners**, `reassigners(args)`: the parties who may move one of its contracts to another domain, all of whom must authorize the move. An empty set means the template is not reassignable (`PROTO §15.1`, `18-reassignment.md`);
- a list of **choices**, each with `controllers(args, choice_args)`, a `consuming` flag and a body.

The traits are `Template` and `Choice` in `crates/hw-contracts/src/template.rs`; the registry is `Registry::builtin()`.

A **signatory** must authorize the creation of a contract and is bound by it. A **controller** is a party that may exercise a choice. An **observer** is named in the contract and nothing more.

## The interpreter

The interpreter (`crates/hw-contracts/src/interpreter.rs`) runs a command with an **authority set**: the parties of the submission's authorizations at the start. Its rules (`PROTO §10`):

- **Create.** Every signatory of the new contract must be in the current authority set, else `E_AUTHORIZATION`. An unknown template is `E_UNKNOWN_TEMPLATE`, and arguments the template refuses are `E_BAD_ARGS`.
- **Exercise.** The contract must be active, else `E_CONTRACT_NOT_ACTIVE`. The choice must exist, else `E_UNKNOWN_CHOICE`. The choice's controllers must be non-empty and all in the current authority set, else `E_AUTHORIZATION`.
- **Authority inside a choice body.** The authority set becomes the contract's signatories plus the choice's controllers. Creates and nested exercises in the body are checked against that set. This is how a choice can create a contract that its controller alone could not: the signatories' authority comes from the contract being exercised.
- **Consuming choices.** A **consuming choice** archives its contract before the body runs. A contract that has been archived is not active.

A transaction is atomic: any failure discards every create and archive in it, and the contract store is unchanged. The links consumed earlier in the submission stay consumed (`05-submissions.md`). A body's own logic failing is `E_CHOICE_FAILED`, which is also what a nested exercise past the interpreter's fixed depth limit yields.

The state of the store is summarized by the **state digest**: `H("hw/state/v1", canonical list of active contracts ordered by id)`. Every batch header carries it (`06-ordering-and-evidence.md`), and a replica that replays the batch must reach the same value.

## Built-in templates

| Template | Signatories | Observers | Choices |
|---|---|---|---|
| `Iou { issuer, owner, amount }` | the issuer | the owner | `Transfer { new_owner }`, controller the owner, consuming: creates `Iou { issuer, new_owner, amount }`. `Redeem {}`, controller the owner, consuming |
| `Treasury { treasury_party, members, threshold, label }` | the treasury party and all members | none | `Propose { action, expires_at }`, controller one member (the choice argument names which), non-consuming: creates a `Proposal` |
| `Proposal { treasury, treasury_party, members, threshold, proposer, action, expires_at, approvals }` | the treasury party and all members | none | `Approve { member }`, `Execute { member }`, `Expire { member }` and `Renew { member, expires_at }`, each with that member as controller and consuming |
| `Swap { party_a, party_b, iou_a, iou_b, expires_at }` | `party_a` and `party_b` | none | `Settle { by }` and `Cancel { by }`, controller `by`, consuming |

The reassigners of an `Iou` are its owner (`iou_reassigner_is_the_owner`). `Treasury`, `Proposal` and `Swap` have none, so unassigning one is `E_NOT_REASSIGNABLE` (`treasury_proposal_and_swap_are_not_reassignable`).

The choices of `Proposal` in detail:

- `Approve { member }`: `member` must be in `members` and not already in `approvals`. It recreates the proposal with the member added. Approval has no deadline.
- `Execute { member }`: requires `len(approvals) >= threshold` and record time before `expires_at`. It performs `action`.
- `Expire { member }`: requires record time at or after `expires_at`.
- `Renew { member, expires_at }`: requires record time at or after the current `expires_at` and a new `expires_at` later than the record time. It recreates the proposal with `approvals` empty and the new expiry.

A condition that fails is `E_CHOICE_FAILED`. `action` is an enum with one variant in the proof of concept: `IssueIou { owner, amount }`, which creates `Iou { issuer: treasury_party, owner, amount }`.

A `Treasury` create whose `threshold` is outside `1..=len(members)`, or whose `members` list has a duplicate, is rejected with `E_BAD_ARGS`.

A `Swap` exchanges two `Iou`s in one transaction. It is created by a submission carrying both parties' authorizations. `by` must be `party_a` or `party_b`. `Settle` requires record time before `expires_at`, `iou_a` to be an active `Iou` owned by `party_a` and `iou_b` one owned by `party_b`; it then exercises `Transfer` on both, giving `iou_a` to `party_b` and `iou_b` to `party_a`. Because the transaction is atomic, both legs move or neither does. `Cancel` archives the swap and moves nothing. A failed condition is `E_CHOICE_FAILED`. The tests are `swap_create_needs_both_parties`, `rule_10_swap_settle_by_must_be_a_party`, `rule_10_swap_settle_requires_record_time_before_expiry`, `rule_10_swap_settle_requires_both_legs_active_and_owned` and `swap_cancel_archives_and_moves_nothing`; S18 settles one (`21-running-the-network.md`).

## k of n control with no threshold signature

This pattern is called **accumulating authorization**; `20-accumulating-authorization.md` walks a round, including a lapsed and renewed one.

A **treasury party** is an ordinary registered party that stands for the treasury as an issuer. It signs exactly once, as one of the authorizations on the submission that creates the `Treasury`; that submission also carries an authorization from every **treasury member**. After that the treasury party's keys are never needed again: it is a signatory of every `Proposal`, so the body of `Execute` carries its authority, and that authority is what allows the `Iou` to be created.

So a proposal is executed when `threshold` distinct members have each signed an `Approve` with their own lanes, each as its own sequenced submission, and one member then signs `Execute`. No single member, and no holder of the treasury party's keys, can issue alone. The threshold is counted by the contract, from the `approvals` list, not by any signature primitive: there is no threshold, multi-party-computation or aggregate signature anywhere in the code, which scenario S10 asserts by inspecting the workspace's dependency list.

The submission that creates the `Treasury` has four authorizations and so consumes four links, one per party. Scenario S10 shows that the treasury party's lanes are used once only.

<!-- flow: multi-party-authorize -->

```mermaid
sequenceDiagram
    participant O as Operator
    participant Pa as Participant a
    participant Pb as Participant b
    participant Pc as Participant c
    participant S as Sequencer
    Note over O: choose submission_id, max_sequencing_time and the command
    O->>Pa: POST /v1/authorize
    Pa-->>O: authorization of the party on participant a
    O->>Pb: POST /v1/authorize
    Pb-->>O: authorization of the party on participant b
    O->>Pc: POST /v1/authorize
    Pc-->>O: authorization of the party on participant c
    Note over O: assemble one submission with every authorization
    O->>S: POST /v1/submit
    Note over S: one record time, one authority set of all three parties
```

Each authorization signs the same `submission_id`, `max_sequencing_time` and command hash, together with its own party, lane, index and next commitment (`PROTO §5`).

<!-- flow: treasury-propose-approve-execute -->

```mermaid
sequenceDiagram
    participant T as Treasury party T
    participant M as Treasury member
    participant P as Participant a
    participant S as Sequencer
    T->>P: authorization on the creating submission, the only one
    M->>P: authorizations of every member on the same submission
    P->>S: POST /v1/submit
    Note over S: create the Treasury, four links consumed
    M->>P: POST /v1/commands
    Note over P: Propose IssueIou, creates the Proposal
    P->>S: POST /v1/submit
    M->>P: POST /v1/commands
    Note over P: Approve by one member
    P->>S: POST /v1/submit
    M->>P: POST /v1/commands
    Note over P: Execute with one approval
    P->>S: POST /v1/submit
    Note over S: E_CHOICE_FAILED, the threshold is not met
    M->>P: POST /v1/commands
    Note over P: Approve by a second member
    P->>S: POST /v1/submit
    M->>P: POST /v1/commands
    Note over P: Execute by a member
    P->>S: POST /v1/submit
    Note over S: Accepted, the Iou is created with the treasury party as issuer
```

## Contracts hold parties, never keys

The arguments of every built-in template contain party ids, contract ids, amounts, times and labels; none contains a public key, a key hash or a delegation id. A contract names who is bound by it, and which key currently speaks for that party is a matter of the lanes, which are replaced all the time. That is why the cutover to `Static` lanes at the quantum day changes no contract: the contract-store digest immediately before and after the effective time is identical when no command lands in between (`PROTO §9`; `08-quantum-day.md`; scenario S8). Scenario S10 shows the same for the `Treasury`, whose contract id does not change when its members move to `Static` lanes.
