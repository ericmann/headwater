# Reassignment

This page covers how a contract moves from one domain to another, how a move is refused and taken back, and what happens in between. It explains `PROTO §15`: the unassign on the source (`PROTO §15.1`), the assign on the target (`PROTO §15.2`), the reclaim (`PROTO §15.3`), why no contract is ever active twice (`PROTO §15.4`) and the time in transit (`PROTO §15.5`).

## A move

A **reassignment** is two transactions: an **unassign** on the source domain S, then an **assign** on the target domain T that carries the evidence bundle of the first (`PROTO §8`). A contract is active on at most one domain. It keeps its `id`, `args`, parties and `created_at` when it moves.

Both are ordinary submissions with a `Command` of their own, signed on lanes of the domain they are sent to:

| Command | Sent to | Carries |
|---|---|---|
| `Unassign { contract_id, target, contract_digest }` | The source | The contract to move, where to, and a hash of the whole contract |
| `Assign { contract, evidence }` | The target | The contract in full and the proof that the source accepted the unassign |
| `Reclaim { evidence }` | The source | The proof that the target refused the assign |

The submission rules of `PROTO §6.1` run first, as for any command, and the steps below are the interpretation stage. A lane link is therefore consumed even when a step rejects. For all three commands rule 12 checks the template and the amount of the contract being moved, so a lane scoped to other templates or to a smaller amount gets `E_OUT_OF_SCOPE`. Rule 11 applies to `Unassign` and `Reclaim` and not to `Assign`, whose quantum-day gate is its own step 6.

The two links the move needs, one on each side, are described in [domains and links](17-domains-and-links.md).

<!-- flow: reassignment -->

```mermaid
sequenceDiagram
  participant O as Operator
  participant A as Participant a
  participant SC as Sequencer coop
  participant SM as Sequencer main
  O->>A: POST /v1/reassign
  A->>SC: POST /v1/submit (Unassign)
  A->>SC: GET /v1/batches
  SC-->>A: the batch holding the unassign
  Note over A: journals the evidence bundle
  A->>SM: POST /v1/submit (Assign with the evidence)
  A->>SM: GET /v1/batches
  SM-->>A: the batch holding the assign
  A-->>O: the journal entry
```

S15 follows a move from `coop` to `main` (`C-39`). The assign envelope on a `p256` lane, with evidence from a one-entry batch, is 4319 bytes (`C-63`).

## Two hashes

```text
contract_digest  = H("hw/contract/v1", canonical Contract)
reassignment_id  = H("hw/reassign-id/v1", S || T || contract_id || u64(t_u))
```

`contract_digest` fixes every field of the contract. The unassign names it, and the assign is accepted only for a contract with that digest, so the contract that arrives is the one that left.

`reassignment_id` names one move. `t_u` is the record time S assigned to the accepted unassign. It is a value from the source's clock that the target hashes and never compares with anything (`PROTO §7`; the test `outcomes_are_unchanged_with_the_source_clock_shifted_by_a_year`). Moving a contract out and back gives two different ids (`round_trip_returns_an_equal_contract_with_two_distinct_reassignment_ids`). Both hashes have known-answer tests, `contract_digest_known_answers` and `reassignment_id_known_answers`.

## What each domain remembers

Besides its contract store, a domain keeps two maps:

| Map | Holds |
|---|---|
| `outbound: map<reassignment_id, Contract>` | Contracts unassigned from here |
| `inbound: map<reassignment_id, enum { Assigned, Refused }>` | Reassignments decided here |

Neither is part of `state_digest`, whose definition (`PROTO §10`) is the digest of the contract store and does not change. Replicas still agree on both maps, because both are a deterministic function of the batch log and what they hold decides outcomes that replicas compare (`reassignment_maps_are_not_in_the_state_digest`). An accepted reclaim removes its `outbound` entry; nothing else prunes either map (`C-57`). `GET /v1/reassignments` and `hw reassignments --domain <d>` show them.

## Which parties may move a contract

A template declares its **reassigners**: the parties who may move one of its contracts. For `Iou` it is the owner. `Treasury`, `Proposal` and `Swap` declare none and cannot be reassigned (`PROTO §10`).

## Unassign, on the source

Interpreted at record time `t` with authority set `A`, in this order (`PROTO §15.1`). A rejection changes no contract and neither map. The tests are in `crates/hw-ledger/tests/reassign_unassign.rs`.

| Step | Condition | Otherwise | Tests |
|---|---|---|---|
| 1 | The contract is active | `E_CONTRACT_NOT_ACTIVE` | `unassign_step_1_contract_not_active` |
| 2 | `target` differs from this domain, and `contract_digest` equals the digest of the stored contract | `E_BAD_ARGS` | `unassign_step_2_target_is_this_domain`, `unassign_step_2_digest_mismatch` |
| 3 | This domain holds an active link for `target` | `E_UNKNOWN_DOMAIN` | `unassign_step_3_no_link_for_target`, `unassign_step_3_inactive_link` |
| 4 | The template's `reassigners` is non-empty | `E_NOT_REASSIGNABLE` | `unassign_step_4_not_reassignable` |
| 4 | Every reassigner is in `A` | `E_AUTHORIZATION` | `unassign_step_4_reassigner_not_authorizing` |

Effect: the contract leaves the contract store and `outbound[reassignment_id]` holds it (`unassign_moves_the_contract_to_outbound`).

## Assign, on the target

Let `e` be `evidence.entry`. Interpreted at record time `t` with authority set `A`, in this order (`PROTO §15.2`). An input that fails two steps gets the code of the earlier one (`assign_steps_1_and_2_yield_step_1` and the others of that family). The tests are in `crates/hw-ledger/tests/reassign_assign.rs`.

| Step | Condition | Otherwise | Tests |
|---|---|---|---|
| 1 | `evidence.header.domain` is a peer with an active link here | `E_UNKNOWN_DOMAIN` | `assign_step_1_unknown_peer`, `assign_step_1_inactive_link` |
| 2 | The evidence verifies under that peer's ordering key; `e.outcome` is `Accepted`; `e.envelope` is a submission of an `Unassign` whose `target` is this domain and whose `contract_id` and `contract_digest` match `contract` | `E_BAD_EVIDENCE` | `assign_step_2_bad_attestation`, `assign_step_2_bad_merkle_path`, `assign_step_2_outcome_not_accepted`, `assign_step_2_not_an_unassign`, `assign_step_2_target_mismatch`, `assign_step_2_contract_id_mismatch`, `assign_step_2_digest_mismatch` |
| 3 | `reassignment_id`, computed from the evidence with `t_u = e.record_time`, is not in `inbound` | `E_REPLAY` | `assign_step_3_replay` |
| 4 | Every signatory and observer of the contract is registered on this domain | `E_UNKNOWN_PARTY` | `assign_step_4_unregistered_stakeholder` |
| 5 | `A` contains at least one signatory or observer of the contract | `E_AUTHORIZATION` | `assign_step_5_no_stakeholder_authorizes` |
| 6 | If the link's `inbound` is `PqOnly`, or a quantum day is effective here at `t`: every authorization of the source submission and of this one used a `Static` lane | `E_QUANTUM_DAY`, and `inbound[reassignment_id] = Refused` | `assign_step_6_refused`, `assign_step_6_pq_only_link_refuses_a_classical_source` |
| 7 | No contract with this id is active here | `E_DUPLICATE` | `assign_step_7_duplicate_active_id` |

Effect: the contract is active on this domain and `inbound[reassignment_id] = Assigned` (`assign_accepted_activates_the_contract_and_records_assigned`).

Three points about the build:

- The evidence is verified inside the ledger, by the same function `hw evidence verify` calls. Nothing is accepted because a participant checked it first. The proof is the source's ML-DSA-65 attestation (`C-43`, `C-44`, `C-45`).
- An `Authorization` with an empty `pk` used a `Static` lane. For its own submission the target also requires the lane's algorithm to be post-quantum, which matters only when the `bench.allow_classical_static` switch is on (`assign_step_6_refuses_a_classical_static_lane`).
- A contract of a template the target does not know is rejected with `E_UNKNOWN_TEMPLATE`, between steps 2 and 3 (`assign_unknown_template_is_rejected`). It cannot happen where every domain runs the same build.

### Which rejections decide nothing

A rejection at step 1, 2, 4 or 5 decides nothing: neither map changes and the same reassignment can be presented again (`assign_rejected_at_steps_1_2_4_5_can_be_presented_again`). So an assign that arrives before the target has linked the source, or before a party's registration has been relayed, is only early.

Step 3 changes nothing either: it reports that the target has already decided. Step 6 is the one rejection that decides: it records `Refused`, for good. And because rule 11 does not apply to an `Assign`, `E_QUANTUM_DAY` on an assign always means this step (`no_quantum_day_outcome_on_an_assign_without_a_refusal`).

S16 shows forged, altered, replayed and unauthorized assigns refused, and the genuine one accepted exactly once (`C-46`).

## Reclaim, on the source

A refused reassignment returns home with a **reclaim**. Let `e` be `evidence.entry`, an entry of the target's batch log. Interpreted with authority set `A`, in this order (`PROTO §15.3`). The tests are in `crates/hw-ledger/tests/reassign_reclaim.rs`.

| Step | Condition | Otherwise | Tests |
|---|---|---|---|
| 1 | `evidence.header.domain` is a peer this domain holds a link record for, active or not | `E_UNKNOWN_DOMAIN` | `reclaim_step_1_unknown_peer`, `reclaim_step_1_accepts_an_inactive_link` |
| 2 | The evidence verifies under that peer's ordering key; `e.envelope` is a submission of an `Assign`; `e.outcome` is `E_QUANTUM_DAY` | `E_BAD_EVIDENCE` | `reclaim_step_2_bad_attestation`, `reclaim_step_2_not_an_assign`, `reclaim_step_2_outcome_not_quantum_day` |
| 3 | The `reassignment_id` computed from the inner `Assign` is in `outbound` | `E_CONTRACT_NOT_ACTIVE` | `reclaim_step_3_not_in_outbound` |
| 4 | `A` contains at least one signatory or observer of the contract | `E_AUTHORIZATION` | `reclaim_step_4_no_stakeholder_authorizes` |

Effect: the contract is active on this domain again, unchanged, and the `outbound` entry is removed (`reclaim_restores_the_contract_unchanged_and_removes_outbound`). A second reclaim of the same refusal stops at step 3.

<!-- flow: reassignment-refused-reclaim -->

```mermaid
sequenceDiagram
  participant O as Operator
  participant A as Participant a
  participant SC as Sequencer coop
  participant SM as Sequencer main
  A->>SC: POST /v1/submit (Unassign on a Chain lane)
  SC-->>A: accepted
  A->>SM: POST /v1/submit (Assign with the evidence)
  SM-->>A: E_QUANTUM_DAY, recorded as Refused
  O->>A: POST /v1/reclaim
  A->>SC: POST /v1/submit (Reclaim with the refusal's evidence)
  SC-->>A: accepted, the contract is active on coop
```

S19 shows the refusal and the reclaim, after which the source's state digest is what it was before the unassign (`C-49`, `C-50`). The reclaim envelope on a `p256` lane is 8076 bytes (`C-64`); it nests two evidence bundles.

## Why no contract is active twice

For one `reassignment_id` the target decides exactly once, `Assigned` or `Refused`, and never changes its mind (step 3 of the assign). The source reactivates the contract only on proof of `Refused`. So a contract is never active on two domains, given that both ordering keys are honest (`PROTO §14.3`, `PROTO §15.4`).

The proof the target relies on is the source's ML-DSA-65 attestation over a batch header. It does not depend on any classical signature staying unforgeable, so a reassignment made before a quantum day stays provable after it. The multi-domain simulation checks these properties over a fixed list of seeds (`C-53`).

## In transit

Between an accepted unassign and its accepted assign the contract is active nowhere: it is **in transit**, held in the source's `outbound` map. If the target has unlinked the source, or cannot be reached, it stays that way until the link returns. There is no timeout, because a timeout would compare two domains' clocks (`PROTO §7`). This is a stated limitation (`PROTO §15.5`, `C-55`).

S21 demonstrates it: the target unlinks the source, the assign is rejected with `E_UNKNOWN_DOMAIN`, the same rejected assign offered as a reclaim is `E_BAD_EVIDENCE`, and the assign is accepted once the link returns (`C-52`).

## The participant's journal

A participant moves a contract for its party when asked (`POST /v1/reassign`, `hw reassign`). It makes no validity decision of its own: every state it records is read back from a domain's ledger. Each reassignment has one entry in a **journal** (`reassign.journal` in the data directory), appended and flushed to disk before each submission that the next state depends on.

```mermaid
stateDiagram-v2
  [*] --> Started: unassign journaled, then submitted
  Started --> Unassigned: source accepted, evidence stored
  Started --> Failed: source rejected the unassign
  Unassigned --> Assigned: target accepted
  Unassigned --> Refused: target answered E_QUANTUM_DAY
  Refused --> Reclaimed: reclaim asked for and accepted
  Assigned --> [*]
  Reclaimed --> [*]
  Failed --> [*]
```

| State | Meaning |
|---|---|
| `Started` | The unassign has been journaled and submitted |
| `Unassigned` | The source accepted it; the entry holds the evidence bundle. Any other rejection of the assign is noted as the entry's code and the state stays |
| `Assigned` | The contract is on the target |
| `Refused` | The target recorded a refusal; the contract can be reclaimed |
| `Reclaimed` | The contract is back on the source |
| `Failed` | The source rejected the unassign, with the code kept in the entry |

The participant never reclaims on its own: a reclaim happens only when asked (`POST /v1/reclaim`, `hw reclaim`). An assign rejected with `E_UNKNOWN_PARTY` is sent again only when asked too: after the missing registration has been relayed, asking for the same move again retries it. After any other rejection, such as `E_UNKNOWN_DOMAIN`, the participant does not send the assign again and asking for the same move does not either, because the contract is no longer active on the source. The reassignment is still undecided on the target, so an `Assign` built from the same evidence can be submitted as an ordinary command (`POST /v1/commands`).

### Resuming after a restart

On start the participant takes up every unfinished entry:

- For `Started` it looks for the unassign in the source's log before deciding anything.
- For `Unassigned` it sends the assign, unless the target's log already answers one it sent.

Sending an assign twice is safe, because step 3 lets the target decide only once. An `E_REPLAY` for a contract that is active on the target is therefore read as already done. A submission that was lost is sent again once its own domain's record time has passed its `max_sequencing_time`.

S17 stops a participant between the unassign and the assign with the debug switch `HW_DEBUG_REASSIGN_PAUSE`, restarts it and shows the assign accepted exactly once (`C-47`).

## The exit status of `hw reassign`

`hw reassign --participant <url> --contract <id> --from <d> --to <d> --party <p>` starts the move and watches the journal for at most `reassign.wait_ms`.

| Exit status | Meaning |
|---|---|
| `0` | The assign was accepted |
| `3` | The unassign was accepted and the assign is pending or was rejected. The reassignment id and the code, or `pending`, are printed |
| `1` | Anything else, such as a rejected unassign |

A status of `3` abandons nothing: the journal entry stays, and `hw reassignments` shows where it stands. As for every `hw` command, a command line that does not parse exits with `2`.
