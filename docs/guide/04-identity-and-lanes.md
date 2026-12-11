# Identity and lanes

This page covers how a party comes to exist on the ledger, how it authorizes a key to act for it, and how that authority is limited, replaced and withdrawn. It explains `PROTO §4.1` (party registration), `PROTO §4.2` (delegation), `PROTO §4.3` (revocation), `PROTO §4.4` (lane state) and `PROTO §4.5` (single-use keys, in outline; the byte-level treatment is in `03-cryptography.md`). Which algorithms a domain accepts is set by its genesis (`PROTO §12`). Submissions that use a lane are on `05-submissions.md`.

## Party registration

A party is its root key (`PROTO §4.1`). A **party registration** is the first record a party puts on the ledger:

| Field | Meaning |
|---|---|
| `root_alg` | The id of the root algorithm: 0 for `slh-dsa-sha2-128s`, 1 for `ml-dsa-65` or 9 for `ml-dsa-87` |
| `root_pk` | The root public key |
| `label` | A display string of at most 64 bytes; it is never used in a decision |
| `self_sig` | The root key's signature over `H("hw/party-reg/v1", root_alg || root_pk || label)` |

The party id is `H("hw/party-id/v1", u8(root_alg) || root_pk)`. It is derived, not chosen, so no two parties share an id and a party id cannot be claimed without the root key. The proof of concept does not rotate or recover a **root key**; losing it means losing the party.

The root algorithm is chosen for each party. A participant takes `algs.root` unless the request names another (`root_alg` on `POST /v1/parties`, `--root-alg` on `hw party create`). There is no migration from one root algorithm to another: the party id is the hash of the algorithm id and the root key, so a new algorithm is a new party. A domain accepts the roots its genesis lists: `slh-dsa-sha2-128s` and `ml-dsa-65` on a version-1 genesis, `root_algs` on a version-2 one (`22-profiles-and-algorithm-sunset.md`). A configured algorithm the domain does not accept is sent as configured, and the ledger answers `E_ALGORITHM`.

The ledger accepts a registration when the domain accepts the root algorithm, the label fits, the self-signature verifies under the key it carries, and no party with that id exists. The rejections are in the table of rules below.

<!-- flow: party-registration -->

```mermaid
sequenceDiagram
    participant O as Operator
    participant P as Participant a
    participant S as Sequencer
    O->>P: POST /v1/parties
    Note over P: generate the root key, sign the registration
    P->>S: POST /v1/submit
    Note over S: assign record time, apply the registration
    P->>S: GET /v1/batches
    S-->>P: the batch holding the registration
    Note over P: replay the batch, the party is registered
    P-->>O: party_id
```

## Delegation

A party does not sign business commands with its root key. It signs a **delegation**, which authorizes another key, or a sequence of keys, to act for it inside limits (`PROTO §4.2`). A delegation is also called a **lane**. The fields, in the order they are encoded:

| Field | Meaning |
|---|---|
| `party` | The party id of the delegating party |
| `domain` | The domain id from genesis. A delegation names its domain so a lane cannot be replayed on another ledger |
| `kind` | `Chain { alg, c1 }` (variant 0) or `Static { alg, pk }` (variant 1) |
| `scope` | The **scope**: a list of template names (empty means every template) and an optional upper bound `max_amount` on the `amount` argument of a command |
| `not_before` | First record time at which the lane is valid, inclusive |
| `not_after` | Last record time at which the lane is valid, inclusive |
| `max_uses` | The most links the lane may consume |
| `supersedes` | Optionally, the id of another delegation of the same party that this one revokes |
| `nonce` | 16 bytes that make two otherwise equal delegations distinct |
| `root_sig` | The root key's signature over the delegation id |

The delegation id is `H("hw/delegation/v1", all fields except root_sig)`, and `root_sig` is the signature over that id. The root signature is verified once, when the delegation is applied. After that the lane state is the cache and no later submission verifies a root signature.

### `Chain` and `Static` lanes

A **chain lane** (`Chain`) authorizes a sequence of single-use classical keys. The delegation carries `alg`, which is `p256`, `ed25519` or `p384` as far as the domain accepts it, and `c1`, the commitment to the first key. No public key appears in it. Each submission on the lane reveals one key and commits to the next (`03-cryptography.md`). A `p384` private key is derived from 48 bytes of hash output where a `p256` one is derived from 32. A chain lane is how a party signs before the quantum day, because the signatures are small and fast and each key is exposed only once it is used.

A **static lane** (`Static`) authorizes one post-quantum key, `pk`, for repeated use inside the window. The rows are `ml-dsa-44` (the default), `ml-dsa-65` and `ml-dsa-87`; a version-1 genesis accepts `ml-dsa-44` only, and the `cnsa` profile, which follows the CNSA suites' signature and key-establishment choices, uses `ml-dsa-87`. Replay protection comes from `submission_id` rather than from a commitment (`PROTO §6.1`, rule 3). A static lane is how a party signs after a quantum day is effective, because a classical authorization is rejected from then on (`08-quantum-day.md`). A domain can also retire one classical algorithm and keep another; only lanes and new delegations of the retired one stop (`22-profiles-and-algorithm-sunset.md`).

### Window and scope

The window is `not_before` to `not_after` in record time, both inclusive, together with `max_uses`. The scope limits which templates a command may name and how large its `amount` argument may be. These limits are enforced when a submission uses the lane (`PROTO §6.1`, rules 9, 10 and 12), not when the delegation is made; the delegation checks only that the window is well formed.

## Lane state

Each accepted delegation creates a lane state (`PROTO §4.4`): a status, the commitment the next reveal must match, and the number of uses. A new chain lane starts `Open` with `open_commit = c1` and `uses = 0`; a new static lane starts `Open` with no commitment to match. The **lane state** has three statuses:

- `Open`: the lane accepts a link.
- `Closed`: a key that matched the open commitment was revealed with a signature that did not verify. That key is now public, so the lane accepts nothing more (`E_LANE_CLOSED`).
- `Revoked`: the party withdrew the lane, by a revocation or by a superseding delegation (`E_REVOKED`).

```mermaid
stateDiagram-v2
    [*] --> Open : delegation accepted
    Open --> Open : link consumed
    Open --> Closed : matching key with a bad signature
    Open --> Revoked : revocation accepted
    Open --> Revoked : superseding delegation accepted
    Closed --> Revoked : revocation accepted
    Closed --> Revoked : superseding delegation accepted
```

`Revoked` is final, and `Closed` changes only to `Revoked`. A lane is never reopened; a party that needs a lane again delegates a new one.

## Revocation and supersession

A **revocation** (`PROTO §4.3`) carries `party`, `delegation_id` and `root_sig`, the root signature over `H("hw/revocation/v1", party || delegation_id)`. From the record time of an accepted revocation the lane is `Revoked`. A submission sequenced at a later record time that uses the lane is rejected with `E_REVOKED`; one sequenced earlier is judged by the lane as it was then. Record time decides, not the time the party signed.

The effect of **supersession** is carried by a new delegation instead. When a delegation's `supersedes` names a delegation of the same party, the old lane becomes `Revoked` at the record time of the superseding delegation, in the same step that creates the new lane. If `supersedes` names a delegation of another party, or one that does not exist, it has no effect on any lane and the delegation is still accepted. Supersession is what the holder rule uses to leave a lane whose key may have leaked (`PROTO §6.2`, scenario S7).

<!-- flow: chain-delegation -->

```mermaid
sequenceDiagram
    participant P as Participant a
    participant S as Sequencer
    Note over P: derive pk_1 from the lane seed, compute c_1
    Note over P: build the delegation with c_1, sign it with the root key
    P->>S: POST /v1/submit
    Note over S: check party, domain, shape and root signature
    Note over S: create the lane, status Open, open_commit c_1, uses 0
    P->>S: GET /v1/batches
    S-->>P: the batch holding the delegation
    Note over P: replay the batch, the lane is open
```

<!-- flow: revocation-supersession -->

```mermaid
sequenceDiagram
    participant O as Operator
    participant P as Participant a
    participant S as Sequencer
    O->>P: POST /v1/parties/{id}/revoke
    Note over P: sign the revocation with the root key
    P->>S: POST /v1/submit
    Note over S: record time t, the old lane becomes Revoked
    O->>P: POST /v1/parties/{id}/lanes
    Note over P: new delegation with supersedes set to the old id
    P->>S: POST /v1/submit
    Note over S: record time t2, the new lane is Open and the named old lane is Revoked
    P->>S: POST /v1/submit
    Note over S: a submission on a Revoked lane is rejected with E_REVOKED
```

## The acceptance rules

The rules below are those of `PROTO §4.1`, `PROTO §4.2` and `PROTO §4.3`, in the order the code checks them (`crates/hw-ledger/src/identity.rs`). A rejection leaves the state unchanged. Each rule names the test that fails if the rule is removed. The tests of registration are in `crates/hw-ledger/tests/registration.rs`, those of delegation and revocation in `crates/hw-ledger/tests/delegation.rs`, the quantum-day ones in `crates/hw-ledger/tests/quantum_day_rules.rs` and `crates/hw-ledger/tests/retirement.rs`, and those with `unlisted` in their names in `crates/hw-ledger/tests/algorithm.rs`.

### Registration

| Rule | Rejection | Test |
|---|---|---|
| The label is at most 64 bytes | `E_MALFORMED` | `rule_4_1_label_too_long_is_malformed` |
| The root algorithm is a root algorithm the domain accepts | `E_ALGORITHM` | `rule_4_1_non_root_algorithm_is_e_algorithm`, `rule_4_1_registration_with_an_unlisted_root_alg_is_e_algorithm` |
| The self-signature verifies under the carried key | `E_BAD_ROOT_SIGNATURE` | `rule_4_1_bad_self_signature` |
| No party with the same id exists | `E_DUPLICATE` | `rule_4_1_duplicate_party` |
| Both version-1 root algorithms are accepted when valid | none | `rule_4_1_accepts_valid_registration_for_both_root_algorithms` |
| A key of the wrong length is a value, never a panic | `E_BAD_ROOT_SIGNATURE` | `rule_4_1_wrong_length_public_key_does_not_panic` |

### Delegation

| Rule | Rejection | Test |
|---|---|---|
| The party is registered | `E_UNKNOWN_PARTY` | `rule_4_2_party_must_be_registered` |
| `domain` is this domain | `E_WRONG_DOMAIN` | `rule_4_2_domain_must_match` |
| The domain accepts a `Chain` lane's algorithm | `E_ALGORITHM` | `rule_4_2_chain_delegation_with_an_unlisted_alg_is_e_algorithm` |
| The domain accepts a `Static` lane's algorithm | `E_ALGORITHM` | `rule_4_2_static_delegation_with_an_unlisted_alg_is_e_algorithm`, `rule_4_2_static_requires_configured_algorithm` |
| A classical `Static` algorithm is accepted only when the ledger rules allow it | `E_ALGORITHM` | `rule_4_2_classical_static_needs_allow_flag` |
| `not_before <= not_after` | `E_MALFORMED` | `rule_4_2_not_before_after_order` |
| `max_uses >= 1` | `E_MALFORMED` | `rule_4_2_max_uses_at_least_one` |
| A `Static` public key has the length of its algorithm | `E_MALFORMED` | `rule_4_2_static_requires_configured_algorithm` |
| `root_sig` verifies under the party's root key | `E_BAD_ROOT_SIGNATURE` | `rule_4_2_root_signature_must_verify` |
| A `Chain` delegation whose algorithm is retired at its record time is refused | `E_QUANTUM_DAY` | `rule_4_2_chain_delegation_rejected_after_quantum_day`, `rule_4_2_retired_chain_alg_delegation_is_e_quantum_day` |
| A `Static` delegation is still accepted after a quantum day | none | `rule_4_2_static_delegation_accepted_after_quantum_day` |
| No delegation with the same id exists | `E_DUPLICATE` | `rule_4_2_duplicate_id_rejected` |
| A new `Chain` lane starts `Open` with `open_commit = c1` | none | `rule_4_2_chain_lane_starts_open_with_c1` |
| `supersedes` of the same party revokes that lane | none | `rule_4_2_supersedes_revokes_same_party_lane` |
| `supersedes` of another party's lane has no effect | none | `rule_4_2_supersedes_of_other_party_lane_has_no_effect` |

The protocol lists the shape conditions of a delegation (window order, `max_uses`) among its acceptance conditions without naming a code; the code returns `E_MALFORMED` for them and for a `Static` public key of the wrong length. A lane algorithm the domain does not accept is `E_ALGORITHM`.

### Revocation

| Rule | Rejection | Test |
|---|---|---|
| The party is registered | `E_UNKNOWN_PARTY` | `rule_4_3_unknown_delegation` |
| The delegation exists and belongs to that party | `E_UNKNOWN_DELEGATION` | `rule_4_3_unknown_delegation`, `rule_4_3_other_partys_lane` |
| `root_sig` verifies under the party's root key | `E_BAD_ROOT_SIGNATURE` | `rule_4_3_bad_root_signature` |
| An accepted revocation leaves the lane `Revoked` | none | `rule_4_3_revocation_revokes_lane` |
