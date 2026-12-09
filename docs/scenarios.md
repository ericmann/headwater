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

## Network scenarios (0.3)

S13 to S19 and S21 run on the network topology of SPEC section 4: tributary domains `coop` and `bank`, shared domain `main`. Links: `coop`↔`main` and `bank`↔`main`, both directions, `inbound = Any`. There is no link between `coop` and `bank`. Participant a follows `coop` and `main`, participant b follows `bank` and `main`, participant c follows `main` only. Parties: `CU` (a credit union, issuer) and `M` (its member) on participant a; `BK` (a bank, issuer) and `K` (its customer) on participant b. Each scenario line names the domain it acts on.

## S13: one identity, three domains

- Setup: fresh network, links in place.
- Action: M registers on `coop`, then the same registration envelope is submitted to `main`. M creates one `Chain` lane on each.
- Expect: both registrations `Accepted`; M's `party_id` is the same on both domains; print it once.
- Expect: the root key signed exactly three times (one registration, two delegations); print the count.
- Action: M's `coop` delegation is submitted to `main`.
- Expect: `E_WRONG_DOMAIN`.
- Action: a submission M signed for `coop` is submitted to `main` byte for byte.
- Expect: `E_WRONG_DOMAIN`.
- Action: with `adversary.escrow = true`, the adversary recovers the key M revealed on `coop` and signs a submission for M's `main` lane with it.
- Expect: `E_COMMITMENT_MISMATCH`; print that a key revealed on one domain opens nothing on another.

## S14: links are a governance decision

- Setup: fresh network with no links; CU and M registered on `coop` and on `main`.
- Action: `coop` governance submits a link for `main` with one approval fewer than the threshold.
- Expect: `E_GOVERNANCE`.
- Action: the same with the threshold met.
- Expect: `Accepted`; `hw links --domain coop` lists `main` as active with `inbound = Any`.
- Action: resubmit the accepted record byte for byte.
- Expect: `E_DUPLICATE`.
- Action: `coop` governance submits a link whose `peer_genesis` is `coop`'s own.
- Expect: `E_BAD_ARGS`.
- Action: with CU's `Iou { issuer: CU, owner: M, amount: 100 }` active on `coop`, M unassigns it toward `bank`.
- Expect: `E_UNKNOWN_DOMAIN`; the contract is still active on `coop`.
- Action: M unassigns it toward `main` while `main` holds no link for `coop`; M then presents the evidence to `main`.
- Expect: unassign `Accepted` on `coop`; assign `E_UNKNOWN_DOMAIN` on `main`. `main` governance links `coop`; the same assign is `Accepted`.

## S15: a contract moves from a tributary domain to the shared domain

- Setup: S13 for M and CU; `Iou { issuer: CU, owner: M, amount: 100 }` active on `coop`; CU and M registered on `main`.
- Action: `hw reassign` moves the contract from `coop` to `main`.
- Expect: unassign `Accepted` on `coop`; the contract is absent from `coop`'s contract store and present in its `outbound` map.
- Expect: assign `Accepted` on `main`; participants a, b and c report the same `state_digest` for `main`; the contract id is the one it had on `coop`.
- Expect: print the size in bytes of the canonical `Unassign` envelope, the evidence bundle and the `Assign` envelope.
- Expect: `hw evidence verify` accepts the unassign bundle given only `coop`'s ordering public key, with no network access.
- Action: M exercises `Transfer { new_owner: K }` on `main`.
- Expect: `Accepted`.

## S16: a reassignment cannot be forged, replayed or bent

- Setup: S15 up to the accepted unassign; the assign not yet sent.
- Action: M exercises `Transfer` on the contract on `coop`.
- Expect: `E_CONTRACT_NOT_ACTIVE`.
- Action: assign with the contract's `amount` changed to 1000.
- Expect: `E_BAD_EVIDENCE`.
- Action: assign with one byte of the attestation flipped; then with one node of the Merkle path flipped.
- Expect: both `E_BAD_EVIDENCE`.
- Action: assign carrying the evidence of an unassign that `coop` rejected.
- Expect: `E_BAD_EVIDENCE`.
- Action: assign carrying evidence attested by a freshly generated ordering key under `coop`'s domain id.
- Expect: `E_BAD_EVIDENCE`.
- Action: K, who is neither signatory nor observer, submits the genuine assign.
- Expect: `E_AUTHORIZATION`.
- Action: M submits the genuine assign.
- Expect: `Accepted`.
- Action: M submits it again.
- Expect: `E_REPLAY`; the contract appears once in `main`'s contract store.
- Action: on `coop`, CU (the issuer, who is neither the owner nor a reassigner) tries to unassign another `Iou` owned by M.
- Expect: `E_AUTHORIZATION`.
- Action: a member unassigns an open `Proposal`.
- Expect: `E_NOT_REASSIGNABLE`.
- Action: M unassigns an `Iou` whose issuer is not registered on `main`, and assigns it.
- Expect: assign `E_UNKNOWN_PARTY`; after the issuer's registration is relayed to `main`, the same assign is `Accepted`.

## S17: the participant finishes what it started

Compose only.

- Action: `hw reassign` with `HW_DEBUG_REASSIGN_PAUSE=1`, which stops participant a after the unassign is sequenced and before the assign is sent. Restart participant a.
- Expect: on restart the participant reads its reassignment journal and sends the assign; `Accepted` exactly once on `main`.
- Expect: the contract is active on `main` and on no other domain; print the journal entry's states in order.

## S18: a credit-union member settles with a bank customer

- Setup: `Iou { issuer: CU, owner: M, amount: 100 }` on `coop`; `Iou { issuer: BK, owner: K, amount: 100 }` on `bank`; CU, M, BK and K registered on `main`.
- Action: M tries to reassign directly from `coop` to `bank`.
- Expect: `E_UNKNOWN_DOMAIN`.
- Action: M reassigns to `main`; K reassigns to `main`.
- Expect: both `Accepted`.
- Action: one submission on `main`, authorized by M and K, creates `Swap { party_a: M, party_b: K, iou_a, iou_b, expires_at }`. K exercises `Settle`.
- Expect: create `Accepted`; `Settle` `Accepted`; on `main`, K owns an `Iou` issued by CU and M owns one issued by BK, each for 100; both original contracts are archived in the same transaction.
- Action: BK's registration is relayed to `coop`; M reassigns the BK-issued `Iou` from `main` to `coop`.
- Expect: `Accepted`; the contract is active on `coop`.
- Expect: summed over the three domains, active `Iou` amounts per issuer equal what they were at setup; print the table of active contracts per domain.
- Action: with a fresh pair of contracts, the `Swap` is created and one leg is transferred away before `Settle`.
- Expect: `Settle` `E_CHOICE_FAILED`; neither leg moved.

## S19: domains reach quantum day at different times

- Setup: M and CU hold `Chain` and `Static` lanes on `coop` and `main`; two `Iou` contracts owned by M on `coop`.
- Action: `main` governance schedules a quantum day; record time on `main` passes it. `coop` has none.
- Action: M unassigns the first contract on `coop` from a `Chain` lane and presents the assign on `main` from a `Static` lane.
- Expect: unassign `Accepted` on `coop`; assign `E_QUANTUM_DAY` on `main`; `hw reassignments --domain main` shows the reassignment as `Refused`.
- Action: M presents the same assign again.
- Expect: `E_REPLAY`.
- Action: M reclaims on `coop` with the evidence of the refusal.
- Expect: `Accepted`; `coop`'s `state_digest` equals its value before the unassign.
- Action: M presents the reclaim again; then presents as a reclaim the evidence of an assign that was rejected with `E_UNKNOWN_PARTY`.
- Expect: `E_CONTRACT_NOT_ACTIVE`; `E_BAD_EVIDENCE`.
- Action: M unassigns the same contract from a `Static` lane and assigns it.
- Expect: both `Accepted`.
- Action: M unassigns the second contract on `coop` from a `Static` lane and presents the assign on `main` from a `Chain` lane.
- Expect: unassign `Accepted`; assign `E_QUANTUM_DAY`, with `hw reassignments --domain main` showing `Refused`. M reclaims on `coop` with that evidence: `Accepted`, and the contract is active on `coop` only.
- Action: `hw governance quantum-day --domains coop,bank --effective <t>` proposes one time to both remaining domains; each domain's members approve.
- Expect: one accepted record per domain, each signed only by that domain's members; after `<t>` a classical submission is `E_QUANTUM_DAY` on all three domains.
- Expect: on each domain the `state_digest` immediately before and after its effective time is identical.

## S20: accumulating authorization, and a proposal that lapses

Single domain, on the 0.1 topology.

- Setup: the `Treasury` of S10: treasury party T, members A, B, C, threshold 2.
- Action: A proposes `IssueIou { owner: C, amount: 50 }` with a short expiry. B approves.
- Expect: after each step print the proposal's contract id and its `approvals`; the id changes at every step and each earlier id is archived.
- Expect: an evidence bundle for B's approval verifies offline.
- Action: record time passes `expires_at`. B exercises `Execute`.
- Expect: `E_CHOICE_FAILED`.
- Action: C exercises `Renew` with an `expires_at` that is not later than the record time; then with a later one.
- Expect: `E_CHOICE_FAILED`; `Accepted`, and the recreated proposal has empty `approvals`.
- Action: A exercises `Execute`.
- Expect: `E_CHOICE_FAILED`: the earlier approvals no longer count.
- Action: A approves, C approves, C executes.
- Expect: all `Accepted`; `Iou { issuer: T, owner: C, amount: 50 }` exists.
- Expect: every submission after the `Treasury` create carried exactly one authorization; T's lane `uses` is 1; print both.

## S21: a contract left in transit

- Setup: S15 up to the accepted unassign.
- Action: `main` governance unlinks `coop` (`active = false`). M presents the assign.
- Expect: `E_UNKNOWN_DOMAIN`; the contract is active on no domain; `hw reassignments --domain coop` shows it outbound.
- Action: M presents the rejected assign to `coop` as a reclaim.
- Expect: `E_BAD_EVIDENCE`.
- Action: `main` governance links `coop` again. M presents the assign.
- Expect: `Accepted`. The scenario's verdict line reads `PASS known limitation demonstrated: a contract waits in transit while its target refuses the link`.

## Algorithm scenarios (0.4)

S22 to S24 run on one domain with a version-2 genesis on the `cnsa` profile (PROTO §3): roots `ml-dsa-87`, `Chain` lanes `p384`, `Static` lanes `ml-dsa-87`, ordering and governance `ml-dsa-87`, sealing `p384+ml-kem-1024`. S25 and S26 name their own topology.

## S22: the first scenario again, on the larger set

- Setup: fresh `cnsa` domain.
- Action: A registers an `ml-dsa-87` root, creates one `p384` `Chain` lane, creates `Iou { issuer: A, owner: B, amount: 100 }`. Every submission is sealed.
- Expect: registration `Accepted`; delegation `Accepted`; create `Accepted`.
- Expect: the revealed key, signature and next commitment total 177 bytes (49 + 96 + 32); print that, the canonical authorization and the canonical envelope, each beside its S1 value.
- Expect: the batch attestation is 4,627 bytes and verifies under the genesis ordering key; print the delegation record's size.
- Expect: participants a, b and c report the same `state_digest`.
- Action: resubmit the create byte for byte; then a new command signed with the same key.
- Expect: both `E_COMMITMENT_MISMATCH`.
- Action: `hw evidence verify` on the create's bundle with only the ordering public key.
- Expect: it verifies; with one byte of the attestation flipped it does not.

## S23: a domain accepts only what its genesis names

- Setup: S22.
- Action: C registers an `slh-dsa-sha2-128s` root.
- Expect: `E_ALGORITHM`.
- Action: A submits a `p256` `Chain` delegation; then an `ml-dsa-44` `Static` delegation.
- Expect: both `E_ALGORITHM`.
- Action: a participant sends a version-1 sealed submission.
- Expect: the ordering service refuses it before ordering; no entry appears for it; print the refusal.
- Action: governance submits a quantum-day record with `affected = [p256]`.
- Expect: `E_BAD_ARGS`, since `p256` is not an algorithm this domain accepts.

## S24: quantum day on the larger set

- Setup: S22, with A and B also holding `ml-dsa-87` `Static` lanes.
- Action: governance schedules a quantum day with `affected = [p384]`; record time passes it.
- Expect: before the effective time a `p384` submission is `Accepted`; after it, `E_QUANTUM_DAY`; a new `p384` delegation is `E_QUANTUM_DAY`.
- Expect: `state_digest` immediately before and after the effective time is identical.
- Action: B exercises `Transfer` from an `ml-dsa-87` lane.
- Expect: `Accepted`; print the authorization's size beside the `p384` one.

## S25: sunsetting one curve and keeping another

- Setup: one domain with a version-2 genesis that accepts `Chain` lanes `p256` and `p384` and `Static` lanes `ml-dsa-44`, otherwise on the `default` profile. A holds a `p256` lane and a `p384` lane; B holds a `p256` lane.
- Action: governance schedules a record with `affected = [p256]`. Before its effective time, governance replaces it with a later time; then with an earlier one that still gives the minimum notice.
- Expect: all three `Accepted`; `hw status` shows one pending retirement for `p256` at the last time given, and none for `p384`.
- Action: record time passes the effective time. A submits on the `p256` lane, then on the `p384` lane. B submits a new `p256` delegation, then a new `p384` delegation.
- Expect: `E_QUANTUM_DAY`; `Accepted`; `E_QUANTUM_DAY`; `Accepted`.
- Expect: `state_digest` immediately before and after the effective time is identical; print that no contract changed.
- Action: governance submits another record with `affected = [p256]`.
- Expect: `E_DUPLICATE`.
- Action: governance schedules `affected = [p384]`; record time passes it.
- Expect: from then, every classical submission is `E_QUANTUM_DAY` and `hw status` reports the quantum day as effective.

## S26: a tributary on one profile, a confluence on another

Network topology of S13, with `main` on the `cnsa` profile and `coop` on a version-2 genesis that accepts roots `ml-dsa-87`, `Chain` lanes `p256` and `p384`, and `Static` lanes `ml-dsa-44` and `ml-dsa-87`. Links in both directions, `inbound = Any`.

- Setup: CU and M hold `ml-dsa-87` roots, registered on both domains. M holds a `p256` lane on `coop` and a `p384` lane on `main`. `Iou { issuer: CU, owner: M, amount: 100 }` is active on `coop`.
- Expect: M's `party_id` is the same on both domains.
- Action: `coop` governance links `main` with a `DomainLink2`; `main` governance links `coop` with a `DomainLink2`.
- Expect: both `Accepted`; each domain lists the other with its ordering algorithm.
- Action: M reassigns the contract from `coop` to `main`, unassigning on the `p256` lane and assigning on the `p384` lane.
- Expect: both `Accepted`; `main` verified an evidence bundle attested with `coop`'s ordering key; print both domains' ordering algorithms and the size of the `Assign` envelope.
- Action: a party with an `slh-dsa-sha2-128s` root, registered on a third, version-1 domain linked to `main`, has an `Iou` it owns reassigned toward `main`.
- Expect: unassign `Accepted` on the source; assign `E_UNKNOWN_PARTY` on `main`, and the owner's registration on `main` is `E_ALGORITHM`. The scenario's verdict line reads `PASS known limitation demonstrated: a root cannot follow its party to a domain that does not accept its algorithm`.

