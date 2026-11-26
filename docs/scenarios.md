# Headwater demo scenarios

Each scenario is an automated test with a transcript. "Expect" lines are assertions; a scenario passes only if every one holds. Parties A, B and C live on participants a, b and c. Codes are the strings in `docs/protocol.md` §6.3.

Transcript format, one event per line:

```text
[S3] t=1764612000123456 submit Iou.Transfer party=A lane=7f3a… index=4
[S3] t=1764612000173456 outcome=E_EXPIRED batch=12
[S3] PASS expired delegation rejected by record time
```

## S1: register, delegate, transact

- Setup: fresh domain.
- Action: A registers a root, creates one `Chain` lane, creates `Iou { issuer: A, owner: B, amount: 100 }`.
- Expect: registration `Accepted`; delegation `Accepted`; create `Accepted`.
- Expect: the revealed key, signature and next commitment on the create total 129 bytes (33 + 64 + 32); print that and the size of the whole canonical authorization, identifiers and length prefixes included.
- Expect: participants a, b and c report the same `state_digest`.
- Expect: the root key signed exactly twice (registration, delegation); print the count.

## S2: a key is good once

- Setup: S1.
- Action: resubmit the S1 create envelope byte for byte. Then submit a new command signed with the same `sk_1`.
- Expect: both `E_COMMITMENT_MISMATCH`.
- Expect: lane `uses` is still 1 and status `Open`.

## S3: record time decides expiry

- Setup: A has a lane with `not_after` two seconds ahead.
- Action: wait until the sequencer's record time passes `not_after`. Submit a correctly signed command whose envelope carries a `max_sequencing_time` far in the future.
- Expect: `E_EXPIRED`.
- Expect: the link is consumed (`uses` incremented), per consume-on-sequencing.
- Action: on a fresh lane with a future `not_before`, submit now.
- Expect: `E_NOT_YET_VALID`.

## S4: revocation and supersession

- Setup: A has lanes L1 and L2.
- Action: A revokes L1 with a root-signed `Revocation`. Submit on L1.
- Expect: `E_REVOKED`.
- Action: A issues L3 with `supersedes = L2`. Submit on L2, then on L3.
- Expect: L2 `E_REVOKED`; L3 `Accepted`.

## S5: evidence without trusting classical signatures

- Setup: an accepted `Iou` create from S1.
- Action: fetch its evidence bundle. Verify it offline with only the ordering public key.
- Expect: verification succeeds and prints record time, outcome and batch height.
- Action: flip one bit in the entry; flip one bit in the attestation; swap in another batch's header.
- Expect: each verification fails with a distinct error.

## S6: authority follows the contract

- Setup: `Iou { issuer: A, owner: B, amount: 100 }`.
- Action: C tries `Transfer`. B tries to create `Iou { issuer: A, owner: B, amount: 1000000 }` directly. B exercises `Transfer { new_owner: C }`.
- Expect: `E_AUTHORIZATION`; `E_AUTHORIZATION`; `Accepted`.
- Expect: the new `Iou` has signatory A although A signed nothing in that transaction; print the authorizing parties of the submission and the signatories of the created contract.
- Expect: no contract in the store contains any key or delegation id; assert by scanning the canonical contract bytes for every registered public key and commitment.

## S7: lanes, pipelining and an abandoned submission

- Setup: A has 4 lanes, `lane.pipeline_depth` 8.
- Action: A submits 400 creates as fast as the participant allows.
- Expect: all `Accepted`; every lane was used; no lane has two accepted submissions with the same index.
- Action: the demo drops submission `i` on one lane before it reaches the sequencer (participant debug hook `HW_DEBUG_DROP=lane:index`), while `i+1` and later are sent.
- Expect: `i+1` and later on that lane are `E_COMMITMENT_MISMATCH`.
- Expect: the participant stops using the lane and a delegation with `supersedes` set to it is `Accepted`; print the time from the first mismatch to that record's record time.
- Expect: a late delivery of submission `i` is `E_REVOKED`.
- Expect: the commands that failed are re-signed on another lane and `Accepted`, and the final contract count is 400.

## S8: quantum day

- Setup: A, B and C each hold an `Iou`; governance has 3 members, threshold 2.
- Action: one member alone signs a `QuantumDay`.
- Expect: `E_GOVERNANCE`.
- Action: two members sign a `QuantumDay` effective in `quantum_day.min_notice_ms` plus one second.
- Expect: `Accepted`. Transfers on `Chain` lanes keep being `Accepted` until the effective time.
- Action: after the effective time, B submits on a `Chain` lane; A tries to create a new `Chain` delegation.
- Expect: both `E_QUANTUM_DAY`.
- Action: record `state_digest` D1 from the last batch before the effective time and D2 from the batch holding those two rejections.
- Expect: D1 equals D2.
- Action: B creates a `Static` lane and exercises `Transfer` on the `Iou` it held before the cutover.
- Expect: `Accepted`, on the same contract id that existed before the cutover.
- Expect: print authorization bytes before (chain) and after (static) the cutover.

## S9: moving the date

- Setup: a pending quantum day at T.
- Action: governance signs a second record at T' earlier than T (still honouring the notice period).
- Expect: `Accepted`; classical submissions are rejected from T', not T.
- Action: after T', governance signs a record with a later time.
- Expect: `E_DUPLICATE`.

## S10: two-of-three without threshold signatures

- Setup: a treasury party T and members A, B, C with threshold 2.
- Action: one submission carrying authorizations from T, A, B and C creates the `Treasury`.
- Expect: `Accepted`; four links consumed, one per party.
- Action: A exercises `Propose { IssueIou { owner: C, amount: 50 }, expires_at }`. A approves. A tries `Execute`.
- Expect: `E_CHOICE_FAILED` (one approval).
- Action: A tries to approve again. B approves. B exercises `Execute`.
- Expect: `E_CHOICE_FAILED`; `Accepted`; `Accepted`, and `Iou { issuer: T, owner: C, amount: 50 }` exists.
- Expect: T's keys signed nothing after the treasury was created; print T's lane `uses`.
- Action: a second proposal collects one approval and passes `expires_at`. C tries `Approve` then `Execute`; A exercises `Expire`.
- Expect: `Approve` `Accepted` (approval has no deadline); `Execute` `E_CHOICE_FAILED` (past `expires_at`); `Expire` `Accepted`.
- Action: repeat propose, approve, approve, execute after a quantum day, on `Static` lanes.
- Expect: all `Accepted`, with no change to the `Treasury` contract id.
- Expect: no threshold, MPC or aggregate signature primitive is linked; assert the dependency list of the workspace contains none of a fixed list of crate names.

## S11: an adversary who has the key

`adversary.escrow = true`. The adversary obtains each classical private key `adversary.tau_ms` after first observing its public key in a batch.

- Action: after A's transfer is sequenced, the adversary signs a new transfer of A's other `Iou` with the recovered `sk_i`.
- Expect: `E_COMMITMENT_MISMATCH`.
- Action: the adversary builds a submission with the recovered key and a backdated `max_sequencing_time` and claimed index.
- Expect: `E_COMMITMENT_MISMATCH`; print that nothing the submitter claims about time is consulted.
- Action: the adversary forges a `Delegation` for A signed with a classical key in place of the root signature.
- Expect: `E_BAD_ROOT_SIGNATURE`.
- Action: the adversary presents a forged "historical" transfer, validly signed with a recovered key, as an evidence bundle.
- Expect: `hw evidence verify` fails; the genuine bundle for the same lane index verifies.
- Action: with `submit.sealed = true`, the adversary taps the network between participant and sequencer.
- Expect: it observes no public key before the batch containing it is published; print the count of keys seen early (0).
- Action: repeat the tap with `submit.sealed = false`.
- Expect: it observes keys early; print the count. Its forgeries still fail unless it also wins the race in S12.

## S12: the gap this proof of concept does not close

`HW_DEBUG_QUEUE=1`. The adversary plays a dishonest ordering operator: it reads a submission from the pre-ordering queue, obtains the private key after `adversary.tau_ms`, and inserts its own submission using that key ahead of the honest one.

- Action: run with `adversary.tau_ms` below `batch.interval_ms`.
- Expect: the forged submission is `Accepted` and the honest one is `E_COMMITMENT_MISMATCH`. The scenario's verdict line reads `PASS known gap demonstrated: a dishonest ordering operator with a fast machine wins`.
- Action: run with `adversary.tau_ms` above `batch.interval_ms`.
- Expect: the honest submission is `Accepted` and the forgery is `E_COMMITMENT_MISMATCH`; print both intervals.

This scenario exists so the limitation is shown and measured. Closing it needs a fault-tolerant ordering group and encrypt-then-order, which are out of scope for this build.
