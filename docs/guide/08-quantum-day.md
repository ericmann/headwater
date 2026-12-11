# Quantum day

This page covers the scheduled cutover after which classical lanes stop being valid: who may schedule it, what the record contains and what each approval signs, the acceptance rules and their tests, retiring one classical algorithm at a time, moving a pending date, what changes at the effective time and what provably does not, and the switch to `Static` lanes. It explains `PROTO §9`, with `PROTO §6.1` rule 11 and `PROTO §4.2` where they apply the date, and it follows scenarios S8 and S9 of `docs/scenarios.md`. Everything here is about one domain; what happens when linked domains cut over at different times is on `19-quantum-day-across-domains.md`, and a domain's algorithm sets, profiles and the sunset flow are on `22-profiles-and-algorithm-sunset.md`.

## Who decides

A **governance member** holds one key under the domain's governance algorithm: `ml-dsa-65` on a version-1 genesis, and `ml-dsa-87` where a version-2 genesis names it, as the `cnsa` profile does. The public keys of all members are listed in the genesis record (`PROTO §12`), in order, and a member is named in a record by its index in that list. The genesis also fixes the threshold: at least `governance.threshold` distinct members must sign a record for it to count. The defaults are `governance.members` = 3 and `governance.threshold` = 2. Governance is k individual signatures, counted by the ledger; there is no threshold signature scheme (`PROTO §9`).

A quantum day belongs to one domain. Each domain has its own members and decides its own date; there is no network-wide record (`PROTO §16`). `hw governance quantum-day` proposes one date to several domains, as one record per domain.

The ledger accepts a **quantum day** record from anyone who can submit an envelope: the approvals are the authority, not the submitter. `hw quantum-day schedule` signs a record with the member keys in the governance volume and sends it to the ordering service with `POST /v1/submit`; it then reads the batch feed (`GET /v1/batches`) until the record's outcome appears and prints it.

## The record

```text
QuantumDay {
  domain:                 [32]
  effective_record_time:  u64
  affected:               list<u8>
  nonce:                  [16]
  approvals:              list<{ member: u32, sig: bytes }>
}
```

Each approval is a separate signature under the governance algorithm over `H("hw/quantum-day/v1", domain || u64(effective_record_time) || affected || nonce)`, where `H` and the encoding are those of `PROTO §1` and `PROTO §2`. So every approval commits to the domain (a record signed for another domain does not verify here), to the date, to the algorithms affected and to a nonce that makes two records distinct. A member signs the date, not a list of other members: the record needs no coordination beyond collecting signatures over the same four fields.

`affected` lists the identifiers of the classical algorithms to retire. A record for another domain is `E_WRONG_DOMAIN`. What the list may hold depends on the genesis version:

- On a version-1 genesis it names exactly `p256` (2) and `ed25519` (3), in either order and each once. Any other list is `E_MALFORMED`. This build keeps that check from the earlier releases.
- On a version-2 genesis it is not empty, has no duplicate and names only classical algorithms the domain accepts (`p256`, `ed25519`, `p384`). Any other list is `E_BAD_ARGS` (`rule_9_affected_naming_an_unaccepted_alg_is_e_bad_args`, `rule_9_affected_naming_a_non_classical_alg_is_e_bad_args`).

`hw quantum-day schedule` and `hw governance quantum-day` take `--algs`; without it they name every classical algorithm the domain accepts.

## Retiring one algorithm

The domain keeps one **retirement time** for each classical algorithm it accepts, and an algorithm is retired at record time `t` when its time is set and is not after `t` (`PROTO §9`). An accepted record sets the time of every algorithm it names. On a version-2 genesis, a record that names some of the accepted classical algorithms and not others is an **algorithm sunset**: the named ones stop and the rest continue (`rule_9_sunset_retires_only_the_named_alg`). The quantum day is effective when every classical algorithm the domain accepts is retired, whether one record or several got it there (`quantum_day_not_effective_while_a_classical_alg_is_in_service`, `quantum_day_effective_when_every_accepted_classical_alg_is_retired`). A version-2 genesis with no `Chain` algorithm has an effective quantum day from the start (`quantum_day_effective_from_genesis_with_empty_chain_algs`). Scenario S25 retires `p256`, keeps `p384`, then retires it too.

## The acceptance rules

A record is accepted at record time `t` when all three of these hold. The ledger checks them in this order, after the checks on the domain and on `affected` above.

| Rule | Condition | Otherwise | Test |
|---|---|---|---|
| Threshold | At least `governance.threshold` distinct genesis members signed validly | `E_GOVERNANCE` | `rule_9_threshold_of_distinct_valid_members`, `rule_9_one_member_alone_is_governance_failure` |
| Notice | `effective_record_time >= t + quantum_day.min_notice_ms * 1000` | `E_GOVERNANCE` | `rule_9_notice_period_enforced_inclusive` |
| Not already retired | On version 2, no algorithm in `affected` is already retired at `t`; on version 1, no quantum day is already effective at `t` | `E_DUPLICATE` | `rule_9_effective_day_is_permanent_duplicate`, `rule_9_already_retired_is_e_duplicate`, `rule_9_one_retired_alg_rejects_the_whole_record_and_changes_nothing` |

The rules in detail:

- **Distinct and valid.** Only a signature that verifies against the key at that index counts, and each member counts once. A member listed twice counts once, an invalid signature is not counted, and an index outside the genesis list is not counted and does not stop the ledger. These are `rule_9_same_member_twice_counts_once`, `rule_9_invalid_signature_is_not_counted` and `rule_9_unknown_member_index_is_not_counted_and_does_not_panic`. One member alone is below the default threshold of 2.
- **Notice.** `quantum_day.min_notice_ms` defaults to 1000 and is in milliseconds, while record time is in microseconds, hence the factor 1000. The comparison is inclusive: a date exactly at the minimum is accepted. This gap is the **notice period**. It is the only drain a cutover has (see "No grace policy" below).
- **Duplicate.** A record is refused once what it names is retired, whatever its date. A record that names one retired algorithm and one that is not is refused whole.

The domain and affected-list checks have their own tests, `rule_9_wrong_domain` and `rule_9_affected_must_be_the_two_classical_algorithms`.

Scenario S8 shows the first two: `S8-E1` is a single approval refused with `E_GOVERNANCE`, and `S8-E2` is two approvals, dated the notice period plus one second ahead, accepted.

## Moving a date

An accepted record replaces the pending time of each algorithm it names. A pending date can therefore move earlier or later, as many times as governance likes, as long as every new record passes the three rules at its own record time: it needs a threshold of fresh approvals and a date at least the notice period away from the moment it is sequenced. `rule_9_pending_day_can_move_earlier_and_later` records a date, moves it earlier, and moves it later; `rule_9_pending_time_moves_later` and `rule_9_pending_time_moves_earlier` do the same for one algorithm.

Once the date is reached the algorithm is retired, and a record that names it after that is `E_DUPLICATE`, so the date is permanent. There is no way to undo a cutover, because by then classical submissions have been rejected on the ledger and a record time already assigned cannot be revisited.

<!-- flow: moving-the-date -->

```mermaid
sequenceDiagram
    participant G as Governance member
    participant O as Operator
    participant S as Sequencer
    G->>O: approvals over the first date T
    O->>S: POST /v1/submit
    Note over S: sequenced, accepted, pending at T
    G->>O: approvals over an earlier date T'
    O->>S: POST /v1/submit
    Note over S: sequenced, accepted, the pending date is now T'
    Note over S: a classical submission sequenced before T' is accepted
    Note over S: a classical submission sequenced after T' is rejected with E_QUANTUM_DAY
    G->>O: approvals over a later date after T'
    O->>S: POST /v1/submit
    Note over S: sequenced, rejected with E_DUPLICATE
```

Scenario S9 is this diagram: `S9-E1` is the move to T' with classical submissions rejected from T' and not from T, and `S9-E2` is the later record after T', refused with `E_DUPLICATE`.

## What changes at the effective time

A quantum day is effective at `t` when every classical algorithm the domain accepts is retired at `t`. On a version-1 genesis one record does that. The **effective time** is judged on record time (`PROTO §7`), never on a clock the submitter claims. From the retirement of an algorithm these rules apply to it, on this domain:

1. Rule 11 of `PROTO §6.1` rejects every authorization made with a retired algorithm, with `E_QUANTUM_DAY` (an `Assign` is the exception, covered by item 3 below). Its tests are `rule_6_1_11_classical_lane_rejected_at_and_after_effective_time`, `rule_6_1_11_classical_lane_accepted_one_microsecond_before`, `rule_6_1_11_static_post_quantum_lane_unaffected`, `rule_6_1_11_keeps_link_consumed`, `rule_6_1_11_applies_to_ed25519_lanes` and `rule_6_1_11_retired_lane_is_e_quantum_day`. The boundary is exact: a classical submission one microsecond before is accepted and one at the effective time is not. The link of a rejected classical submission is still consumed (rule 7 ran first, and `PROTO §6.1` says a link is consumed on sequencing whatever the outcome).
2. `PROTO §4.2` rejects every new `Chain` delegation of a retired algorithm with `E_QUANTUM_DAY`, so a party cannot open a fresh lane on it. The tests are `rule_4_2_chain_delegation_rejected_after_quantum_day` and `rule_4_2_static_delegation_accepted_after_quantum_day`.
3. Step 6 of `PROTO §15.2` refuses an `Assign`, once the quantum day is effective, unless every authorization of the source's unassign and of the assign itself was on a `Static` lane, and records the refusal so the contract can be reclaimed (`19-quantum-day-across-domains.md`). This build also refuses an `Assign` authorized on a lane of an algorithm already retired on the target, which `22-profiles-and-algorithm-sunset.md` states as its reading of that step.

Scenario S8 shows both: `S8-E3` is a `Chain` submission and a new `Chain` delegation after the effective time, each rejected with `E_QUANTUM_DAY`.

Nothing else changes. The next section explains why that is a property and not an accident.

## What does not change: the contract store

A contract names parties, never keys, key hashes or delegation ids (`PROTO §10`). The authority of a party comes from which lane it signs with, and the lane is checked outside the contract. The quantum day only changes which lanes may sign. It touches no contract.

The ledger can show this by comparing the `state_digest` (`PROTO §10`: `H("hw/state/v1", canonical list of active contracts ordered by id)`) from the last batch before the effective time with the one in the batch that holds the first rejections after it. Accepting the record itself does not change the digest either (`accepted_record_leaves_state_digest_unchanged`). In S8 the two digests D1 and D2 are equal (`S8-E4`, claim C-11), and the `Iou` that B held before the cutover is still in the store under the same contract id (`S8-E5`). The digests are equal only when no command lands between the two readings: a command that does land changes the store as usual.

## Switching to `Static` lanes

After the effective time a party authorizes on a **static lane**: a delegation of kind `Static` that names one post-quantum public key (`ml-dsa-44` by default, `ml-dsa-65` or `ml-dsa-87` where the genesis lists it) and uses it for repeated transactions inside the window. Its signature is verified for every submission; there is no hash commitment to hide the key, since a post-quantum key does not need one. A `Static` delegation is accepted before the effective time as well as after it, which is why a party may open it ahead of the cutover. A classical algorithm in a `Static` lane is refused unless `bench.allow_classical_static` is on, and that key exists for benchmarks only (`PROTO §4.2`).

<!-- flow: quantum-day-cutover -->

```mermaid
sequenceDiagram
    participant G as Governance member
    participant O as Operator
    participant S as Sequencer
    participant PB as Participant b
    participant B as Party B
    participant PA as Participant a
    G->>O: two approvals over a date at least the notice period away
    O->>S: POST /v1/submit
    Note over S: accepted, the day is pending
    B->>PB: a transfer on a Chain lane
    PB->>S: POST /v1/submit
    Note over S: sequenced before the effective time, accepted
    B->>PB: a transfer on a Chain lane
    PB->>S: POST /v1/submit
    Note over S: sequenced after the effective time, rejected with E_QUANTUM_DAY
    PA->>S: POST /v1/submit
    Note over S: a new Chain delegation, rejected with E_QUANTUM_DAY
    B->>PB: POST /v1/parties/{id}/lanes
    PB->>S: POST /v1/submit
    Note over S: a Static delegation, accepted
    B->>PB: POST /v1/commands
    PB->>S: POST /v1/submit
    Note over S: the transfer of the earlier Iou on the Static lane, accepted
```

The transfer in the last step is on the contract that existed before the cutover, under the same id. It is `S8-E5`.

### What it costs

The classical lane is small because the key and the signature are small, and the post-quantum key that replaces them is not. The bytes are measured, and the numbers below are from the claims ledger, `docs/CLAIMS.md`:

- A whole authorization on a `p256` lane is 209 bytes (C-04), and the whole envelope of one transaction is 351 bytes (C-05).
- The same transaction signed with an `ml-dsa-44` key, as in the baseline mode, is 2674 bytes (C-13), which is 7.62 times the `p256` envelope (C-16).

An `ml-dsa-44` public key is 1312 bytes and its signature is 2420 bytes (`docs/bench/thresholds.toml`). S8 prints the two authorization sizes, before (`Chain`) and after (`Static`), as measured values, and asserts that the second is larger (`S8-E6`). The design pays small signatures for the years before the date, and returns the bytes on a date known in advance.

## No grace policy

There is no grace period, no soft failure and no list of exceptions. The reason is record time. A submission is valid or invalid by the record time the ordering service assigns it (`PROTO §7`): one sequenced before the effective time is accepted, and one sequenced after it is rejected. Submitters have no way to be late by their own clock, so there is nothing for a grace policy to forgive. A party that wants to drain its classical lanes does so during the notice period, which governance chose when it picked the date and which the ledger enforces to be at least `quantum_day.min_notice_ms`. A submission still in flight at the effective time may be sequenced after it and rejected. That is the rule, not a fault, and the party resubmits on a `Static` lane.
