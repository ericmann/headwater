# Headwater protocol (proof-of-concept profile)

Version: 0.4 Status: draft

This is the normative description of what the proof of concept implements. `docs/SPEC.md` says how to build and verify it; this file says what the protocol does. Where the two disagree, SPEC.md wins and the disagreement is a spec issue to report.

The key words MUST, MUST NOT, SHOULD and MAY are used as in RFC 2119.

"Headwater" is a working name.

## 1. Notation

- `||` is byte concatenation.
- `u8`, `u32`, `u64` are unsigned integers, big-endian when encoded.
- `H(tag, data)` is `SHA3-256( u32(len(tag)) || tag || data )`, where `tag` is an ASCII domain-separation string. Its output is 32 bytes.
- Record time is a `u64` count of microseconds since the Unix epoch, assigned by the ordering service. No other clock takes part in any validity decision.

Domain-separation tags, all of them:

| Tag | Used for |
|---|---|
| `hw/domain/v1` | Domain identifier |
| `hw/party-id/v1` | Party identifier |
| `hw/commit/v1` | Commitment to a single-use public key |
| `hw/lane-key/v1` | Deriving single-use private keys from a lane seed |
| `hw/party-reg/v1` | Party registration signing input |
| `hw/delegation/v1` | Delegation signing input and delegation id |
| `hw/revocation/v1` | Revocation signing input |
| `hw/command/v1` | Command hash |
| `hw/tx/v1` | Authorization signing input |
| `hw/contract-id/v1` | Contract identifier |
| `hw/leaf/v1`, `hw/node/v1` | Batch Merkle tree |
| `hw/batch/v1` | Batch attestation signing input |
| `hw/quantum-day/v1` | Quantum-day signing input |
| `hw/seal/v1` | Sealed-submission key derivation |
| `hw/state/v1` | Contract-store digest |
| `hw/domain-link/v1` | Domain-link signing input (section 14) |
| `hw/contract/v1` | Contract digest carried by a reassignment (section 15) |
| `hw/reassign-id/v1` | Reassignment identifier (section 15) |
| `hw/domain/v2` | Domain identifier of a version-2 genesis (section 12) |
| `hw/seal/v2` | Sealed-submission key derivation, version 2 (section 11) |

## 2. Canonical encoding

Everything that is hashed or signed is encoded by `hw_types::canon`, and by nothing else.

- A struct is its fields in the order this document lists them, with no field names.
- Integers are fixed-width big-endian.
- A byte string or UTF-8 string is `u32(len) || bytes`.
- A list is `u32(count) || items`.
- An enum is `u8(variant index) || fields`. Variant indexes are the order listed here, starting at 0.
- An optional value is `u8(0)` or `u8(1) || value`.
- Decoding MUST reject trailing bytes, an unknown variant index, a length that runs past the input, and any length above `limits.max_record_bytes`.

JSON appears only at the HTTP and CLI boundary, for humans. A JSON rendering is never hashed or signed.

## 3. Algorithms

| Role | Identifier | Scheme | Notes |
|---|---|---|---|
| Party root | `slh-dsa-sha2-128s` (default) | SLH-DSA, FIPS 205 | 32 B public key, 7,856 B signature |
| Party root | `ml-dsa-65` | ML-DSA, FIPS 204 | 1,952 B public key, 3,309 B signature |
| Party root | `ml-dsa-87` | ML-DSA, FIPS 204 | 2,592 B public key, 4,627 B signature |
| Chain lane | `p256` (default) | ECDSA P-256, SHA-256, low-S | 33 B compressed key, 64 B signature |
| Chain lane | `ed25519` | Ed25519 | 32 B key, 64 B signature |
| Chain lane | `p384` | ECDSA P-384, SHA-384, low-S | 49 B compressed key, 96 B signature |
| Static lane | `ml-dsa-44` | ML-DSA, FIPS 204 | 1,312 B public key, 2,420 B signature |
| Static lane | `ml-dsa-65` | ML-DSA, FIPS 204 | 1,952 B public key, 3,309 B signature |
| Static lane | `ml-dsa-87` | ML-DSA, FIPS 204 | 2,592 B public key, 4,627 B signature |
| Ordering attestation | `ml-dsa-65` (default), `ml-dsa-87` | ML-DSA, FIPS 204 | One signature per batch |
| Governance | `ml-dsa-65` (default), `ml-dsa-87` | ML-DSA, FIPS 204 | One signature per member. `ml-dsa-87` needs a version-2 genesis |
| Sealed submission | `x25519+ml-kem-768` | Hybrid KEM, then ChaCha20-Poly1305 | Section 11 |
| Sealed submission | `p384+ml-kem-1024` | Hybrid KEM, then AES-256-GCM | Section 11; needs a version-2 genesis |
| Baseline only | `fn-dsa-512` | Falcon-512 | Benchmarks only, never on the ledger |

"Classical" below means `p256`, `ed25519` and `p384`. "Post-quantum" means everything else in the table. Identifiers are indexes into this table; a new row takes the next unused index for its role, and no existing index changes.

A **profile** is a named choice of one row per role. It is a convenience of configuration (SPEC section 5) and does not appear on the ledger: what a domain accepts is decided by its genesis and by the records of section 9.

| Profile | Root | Chain lane | Static lane | Ordering and governance | Sealing |
|---|---|---|---|---|---|
| `default` | `slh-dsa-sha2-128s` | `p256` | `ml-dsa-44` | `ml-dsa-65` | `x25519+ml-kem-768` |
| `cnsa` | `ml-dsa-87` | `p384` | `ml-dsa-87` | `ml-dsa-87` | `p384+ml-kem-1024` |

The `cnsa` profile follows the signature and key-establishment choices of the CNSA suites. It does not change `H`, which stays SHA3-256 with 32-byte outputs everywhere (section 13).

## 4. Identity and delegations

### 4.1 Party registration

```text
PartyRegistration {
  root_alg:  u8           // index into the party-root rows of section 3
  root_pk:   bytes
  label:     string       // display only, at most 64 bytes
  self_sig:  bytes        // root signature over H("hw/party-reg/v1", root_alg || root_pk || label)
}
party_id = H("hw/party-id/v1", u8(root_alg) || root_pk)
```

A registration whose `root_alg` the domain does not accept (section 12) is rejected with `E_ALGORITHM`.

A party is its root key. The proof of concept does not rotate or recover a root (non-goal; see SPEC section 2).

### 4.2 Delegation

```text
Delegation {
  party:        [32]         // party_id
  domain:       [32]         // domain_id from genesis
  kind:         enum {
                  Chain  { alg: u8, c1: [32] }       // alg is a Chain lane row of section 3
                  Static { alg: u8, pk: bytes }      // alg is a Static lane row of section 3
                }
  scope:        Scope
  not_before:   u64          // record time, inclusive
  not_after:    u64          // record time, inclusive
  max_uses:     u64
  supersedes:   optional [32]   // a delegation of the same party that this one revokes
  nonce:        [16]
  root_sig:     bytes        // root signature over H("hw/delegation/v1", all fields above)
}
delegation_id = H("hw/delegation/v1", all fields except root_sig)

Scope {
  templates:   list<string>   // empty list means every template
  max_amount:  optional u64   // upper bound on the `amount` argument of any command, where one exists
}
```

A delegation is called a **lane**. A `Chain` lane authorizes a sequence of single-use classical keys, none of which appears in the delegation. A `Static` lane authorizes one post-quantum key for repeated use inside the window.

A delegation is accepted when its party is registered, `domain` is this domain, `root_sig` verifies, `not_before <= not_after`, `max_uses >= 1`, and no delegation with the same id exists. A delegation whose `alg` the domain does not accept (section 12) is rejected with `E_ALGORITHM`. A `Chain` delegation whose `alg` is retired at its record time (section 9) is rejected with `E_QUANTUM_DAY`. If `supersedes` names a delegation of the same party, that lane becomes `Revoked` at this record's record time. The root signature is verified once, here; the lane state is the cache.

### 4.3 Revocation

```text
Revocation {
  party:          [32]
  delegation_id:  [32]
  root_sig:       bytes     // over H("hw/revocation/v1", party || delegation_id)
}
```

From the record time of an accepted revocation, the lane is `Revoked`.

### 4.4 Lane state

```text
LaneState {
  status:      enum { Open, Closed, Revoked }
  open_commit: [32]     // Chain lanes only: the commitment the next reveal must match
  uses:        u64
}
```

A new `Chain` lane starts `Open` with `open_commit = c1` and `uses = 0`.

### 4.5 Single-use keys

For a `Chain` lane, the holder keeps a 32-byte lane seed and derives every key from it:

```text
sk_i = to_scalar( H("hw/lane-key/v1", seed || u64(i) || u32(counter)) )   // i starts at 1
pk_i = public key of sk_i, compressed
c_i  = H("hw/commit/v1", u8(alg) || pk_i)
```

`counter` starts at 0 and increments until the output is a valid non-zero scalar for the curve. For `p384` the hash is expanded to 48 bytes as `H(tag, seed || u64(i) || u32(counter) || u8(0)) || first 16 bytes of H(tag, seed || u64(i) || u32(counter) || u8(1))` before `to_scalar`. For `ed25519` the 32 bytes are the seed of the signing key and `counter` stays 0. The seed never leaves the participant's keystore.

## 5. Commands and submissions

```text
Command enum {
  Create   { template: string, args: bytes }
  Exercise { contract_id: [32], choice: string, args: bytes }
  Unassign { contract_id: [32], target: [32], contract_digest: [32] }   // section 15
  Assign   { contract: Contract, evidence: Evidence }                   // section 15
  Reclaim  { evidence: Evidence }                                       // section 15
}
command_hash = H("hw/command/v1", canonical Command)

Authorization {
  party:          [32]
  delegation_id:  [32]
  index:          u64           // i, informational; the commitment check is what binds
  pk:             bytes         // Chain lane: the revealed pk_i. Static lane: empty.
  c_next:         [32]          // Chain lane: c_{i+1}. Static lane: 32 zero bytes.
  sig:            bytes
}

Submission {
  domain:               [32]
  submission_id:        [16]      // random; replay protection for Static lanes
  max_sequencing_time:  u64
  command:              Command
  authorizations:       list<Authorization>   // 1 to limits.max_authorizations
}
```

Each authorization signs:

```text
H("hw/tx/v1", domain || submission_id || u64(max_sequencing_time) || command_hash
              || party || delegation_id || u64(index) || c_next)
```

The signature covers `c_next`, which binds the next link of the chain to this transaction.

`Envelope` is what the ordering service orders:

```text
Envelope enum {
  PartyRegistration, Delegation, Revocation, Submission, QuantumDay, DomainLink, DomainLink2
}
```

New variants of `Command` and `Envelope` take the next unused variant index. The encoding of every 0.1 variant is unchanged, byte for byte.

## 6. Validation

The ledger is a deterministic function `apply(state, record_time, envelope) -> (state', Outcome)`. `Outcome` is `Accepted` or `Rejected(code)`. A rejected envelope stays in the batch; its outcome is part of what replicas agree on.

### 6.1 Submission rules, in order

Structural checks first. Any failure rejects with no state change.

1. `domain` is this domain, else `E_WRONG_DOMAIN`.
2. Every authorization names a registered party (`E_UNKNOWN_PARTY`) and a delegation of that party (`E_UNKNOWN_DELEGATION`). No party appears twice (`E_DUPLICATE_PARTY`).
3. For a `Static` lane: `submission_id` has not been seen for that lane inside its window, else `E_REPLAY`.

Then each authorization is processed in list order through the **link step**:

4. Lane status is `Open`, else `E_LANE_CLOSED` or `E_REVOKED`. No state change for this lane.
5. `Chain` lane: `H("hw/commit/v1", alg || pk)` equals `open_commit`, else `E_COMMITMENT_MISMATCH`. No state change for this lane.
6. The signature verifies under `pk` (`Chain`) or the delegated key (`Static`). If it does not: `E_BAD_SIGNATURE`, and for a `Chain` lane the status becomes `Closed`, because a key that matches the open commitment is now public.
7. The link is consumed: `uses += 1`, and for a `Chain` lane `open_commit = c_next`. This happens here and is never undone by anything below.

After every authorization has gone through the link step, if any of them failed, the submission is rejected with the first failure's code. Links consumed in step 7 stay consumed.

Then the **window checks**, for each authorization, with `t` the record time. A failure rejects the submission; links stay consumed.

8. `t <= max_sequencing_time`, else `E_MAX_SEQUENCING_TIME`.
9. `not_before <= t`, else `E_NOT_YET_VALID`. `t <= not_after`, else `E_EXPIRED`.
10. `uses <= max_uses` after the increment, else `E_MAX_USES`.
11. If the lane's algorithm is retired at `t` (section 9): `E_QUANTUM_DAY`.
12. The command's template is in `scope.templates` (or the list is empty), and its `amount` argument, if the template declares one, is at most `scope.max_amount`. Else `E_OUT_OF_SCOPE`.

For `Unassign`, `Assign` and `Reclaim`, the template and amount that rule 12 checks are those of the contract being moved.

Rule 11 does not apply to the authorizations of an `Assign` submission. The quantum-day gate for an `Assign` is section 15.2 step 6, which covers the source submission and the `Assign` submission alike. So an `Assign` is rejected with `E_QUANTUM_DAY` only by that step, and only together with a recorded refusal.

Then **interpretation** (section 10; section 15 for the three reassignment commands) with the authorizing parties as the initial authority set. A failure rejects with `E_AUTHORIZATION`, `E_CONTRACT_NOT_ACTIVE`, `E_UNKNOWN_TEMPLATE`, `E_UNKNOWN_CHOICE`, `E_BAD_ARGS` or `E_CHOICE_FAILED`. Links stay consumed and the contract store is unchanged.

The rule behind steps 7 to 12: once a submission that reveals a matching key is sequenced, that key is public, so the link is spent whatever happens to the business transaction. This is "consume on sequencing".

### 6.2 What the validator cannot see: pipelining

A holder MAY keep up to `lane.pipeline_depth` submissions in flight on one lane. Submission `i+1` reveals `pk_{i+1}` before the validator has opened `c_{i+1}`.

If submission `i` is not sequenced and `i+1` is, `i+1` fails step 5 with `E_COMMITMENT_MISMATCH` and the lane state does not change. But `pk_{i+1}` is now in the log, and `c_{i+1}` would become the open commitment if `i` were sequenced later. The validator cannot detect this, because it has never seen `c_{i+1}`.

Holder rule: on any `E_COMMITMENT_MISMATCH` for its own lane, and on any submission not sequenced by its `max_sequencing_time`, the participant MUST stop using the lane and MUST issue a new delegation with `supersedes` set to the old one. The proof of concept implements the holder rule and measures how often it fires. The residual window (between the leak and the superseding delegation being sequenced) is a known limitation, stated in the README.

### 6.3 Rejection codes

`E_WRONG_DOMAIN`, `E_UNKNOWN_PARTY`, `E_UNKNOWN_DELEGATION`, `E_DUPLICATE_PARTY`, `E_REPLAY`, `E_LANE_CLOSED`, `E_REVOKED`, `E_COMMITMENT_MISMATCH`, `E_BAD_SIGNATURE`, `E_MAX_SEQUENCING_TIME`, `E_NOT_YET_VALID`, `E_EXPIRED`, `E_MAX_USES`, `E_QUANTUM_DAY`, `E_OUT_OF_SCOPE`, `E_AUTHORIZATION`, `E_CONTRACT_NOT_ACTIVE`, `E_UNKNOWN_TEMPLATE`, `E_UNKNOWN_CHOICE`, `E_BAD_ARGS`, `E_CHOICE_FAILED`, `E_BAD_ROOT_SIGNATURE`, `E_DUPLICATE`, `E_GOVERNANCE`, `E_MALFORMED`, `E_UNKNOWN_DOMAIN`, `E_NOT_REASSIGNABLE`, `E_BAD_EVIDENCE`, `E_ALGORITHM`.

The set is closed. Each code has one stable string, printed exactly as written here.

## 7. Record time

- The ordering service assigns every envelope its own record time.
- Each domain has its own ordering service and its own record time. No rule in this document compares a record time of one domain with a record time of another.
- Record times are strictly increasing across the whole domain, including across batches.
- `record_time = max(clock_now_micros, previous_record_time + 1)`. The clock is injected; nothing in the ledger crates reads one.
- A `max_sequencing_time` chosen by a submitter MUST be at most `submit.max_sequencing_ms` after the participant's own clock at signing time. The validator does not enforce the upper bound (it cannot know signing time); it enforces rule 8.

## 8. Batches, attestations and evidence

```text
BatchHeader {
  domain:       [32]
  height:       u64            // starts at 1
  prev_hash:    [32]           // H("hw/batch/v1", previous header), or 32 zero bytes at height 1
  first_time:   u64            // record time of the first entry
  last_time:    u64
  entry_root:   [32]           // Merkle root over entries
  state_digest: [32]           // H("hw/state/v1", ...) of the contract store after this batch
  count:        u32
}
Entry { record_time: u64, envelope: Envelope, outcome: u8 code index (0 = Accepted) }
Batch { header: BatchHeader, entries: list<Entry>, attestation: bytes }
```

- `leaf_i = H("hw/leaf/v1", canonical Entry_i)`; `node = H("hw/node/v1", left || right)`; an odd node is promoted unchanged. An empty batch is never produced.
- `attestation` is the ordering key's signature, under the genesis `ordering_alg`, over `H("hw/batch/v1", canonical BatchHeader)`.
- A participant MUST verify the attestation, the `prev_hash` link and the entry root, then re-run `apply` on every entry and compare each outcome and the `state_digest`. Any mismatch stops the participant with a logged divergence.

An **evidence bundle** proves, offline, that an envelope was ordered at a record time with a given outcome:

```text
Evidence { entry: Entry, index: u32, path: list<[32]>, header: BatchHeader, attestation: bytes }
```

Verifying it needs only the domain's ordering public key. It does not depend on any classical signature being unforgeable.

## 9. Quantum day

```text
QuantumDay {
  domain:                 [32]
  effective_record_time:  u64
  affected:               list<u8>      // classical Chain lane identifiers, non-empty, no duplicates
  nonce:                  [16]
  approvals:              list<{ member: u32, sig: bytes }>   // separate signatures under the genesis governance algorithm
}
```

Each approval signs `H("hw/quantum-day/v1", domain || u64(effective_record_time) || affected || nonce)`.

The domain keeps, for each classical algorithm it accepts, at most one **retirement time**. An algorithm is **retired at `t`** when its retirement time is set and is `<= t`.

A quantum-day record is accepted at record time `t` when:

- at least `governance.threshold` distinct genesis members signed validly (`E_GOVERNANCE` otherwise);
- `affected` is non-empty, has no duplicate, and names only classical algorithms this domain accepts (`E_BAD_ARGS`);
- `effective_record_time >= t + quantum_day.min_notice_ms * 1000` (`E_GOVERNANCE`);
- no algorithm in `affected` is already retired at `t` (`E_DUPLICATE`).

An accepted record sets the retirement time of every algorithm in `affected` to its `effective_record_time`, replacing a time that is still pending. So a date can move in either direction until it takes effect, and after that it is permanent. A record that names some of the domain's classical algorithms and not others is an **algorithm sunset**: the named algorithms stop and the rest continue.

From an algorithm's retirement, rule 11 rejects every authorization on a lane of that algorithm and section 4.2 rejects every new delegation of it.

A **quantum day is effective at `t`** when every classical algorithm the domain accepts is retired at `t`. On a version-1 genesis that is `p256` and `ed25519`, so a record with `affected = [p256, ed25519]` means what it meant in 0.1.

There is no grace policy. Under record-time semantics a submission sequenced before the effective time is accepted and one sequenced after it is rejected; the notice period is the only drain.

After quantum day a party authorizes with `Static` lanes. Contracts are untouched: the contract-store digest immediately before and after the effective time is identical when no command lands in between.

## 10. Contracts and authorization

The contract model follows the signatory/controller/observer structure familiar from Daml. Templates are native Rust, registered at build time. There is no contract language and no VM.

```text
Contract { id: [32], template: string, args: bytes, signatories: set<party>, observers: set<party>, created_at: u64 }
contract_id = H("hw/contract-id/v1", submission_id || u32(create index within the transaction))
```

A template declares: its argument type; `signatories(args)`; `observers(args)`; an optional `amount(args)`; `reassigners(args)`, the parties who may move a contract to another domain (empty means the template is not reassignable); and a list of choices, each with `controllers(args, choice_args)`, a `consuming` flag, and a body.

Authorization rules:

- **Create.** Every signatory of the new contract MUST be in the current authority set, else `E_AUTHORIZATION`.
- **Exercise.** The contract MUST be active (`E_CONTRACT_NOT_ACTIVE`). The choice's controllers MUST be non-empty and all in the current authority set (`E_AUTHORIZATION`).
- **Authority inside a choice body.** The authority set becomes the contract's signatories plus the choice's controllers. Creates and nested exercises in the body are checked against that set.
- A consuming choice archives its contract before the body runs.
- A transaction is atomic: any failure discards every create and archive in it.

Built-in templates:

| Template | Signatories | Observers | Choices |
|---|---|---|---|
| `Iou { issuer, owner, amount }` | issuer | owner | `Transfer { new_owner }`, controller owner, consuming: creates `Iou { issuer, new_owner, amount }`. `Redeem {}`, controller owner, consuming. |
| `Treasury { treasury_party, members, threshold, label }` | treasury_party and all members | none | `Propose { action, expires_at }`, controller one member (the choice argument names which), non-consuming: creates a `Proposal`. |
| `Proposal { treasury, treasury_party, members, threshold, proposer, action, expires_at, approvals }` | treasury_party and all members | none | `Approve { member }`, controller that member, consuming: `member` MUST be in `members` and not in `approvals`; recreates the proposal with the member added. `Execute { member }`, controller that member, consuming: requires `len(approvals) >= threshold` and record time `< expires_at`; performs `action`. `Expire { member }`, controller that member, consuming: requires record time `>= expires_at`. `Renew { member, expires_at }`, controller that member, consuming: requires record time `>=` the current `expires_at` and the new `expires_at` later than the record time; recreates the proposal with `approvals` empty and the new expiry. |
| `Swap { party_a, party_b, iou_a, iou_b, expires_at }` | party_a and party_b | none | `Settle { by }`, controller `by`, which MUST be `party_a` or `party_b`, consuming: requires record time `< expires_at`; exercises `Transfer { new_owner: party_b }` on `iou_a` and `Transfer { new_owner: party_a }` on `iou_b`; fails with `E_CHOICE_FAILED` unless `iou_a` is an active `Iou` owned by `party_a` and `iou_b` one owned by `party_b`. `Cancel { by }`, same controller rule, consuming. |

`reassigners`: for `Iou`, the owner. `Treasury`, `Proposal` and `Swap` are not reassignable.

**Accumulating authorization** is the name for what `Proposal` does: k-of-n control built from ordinary single-party authorizations, with no threshold cryptography. Each approval is one member's own transaction that archives the proposal and recreates it with that member added, so the approvals accumulate in ledger state and every step is separately ordered, time-stamped and provable with an evidence bundle. `Execute` checks the count. `Renew` returns a lapsed proposal to the unsigned state. A `Swap` is created by a submission carrying both parties' authorizations and settles both legs in one atomic transaction.

`action` is an enum with one variant in the proof of concept: `IssueIou { owner, amount }`, which creates `Iou { issuer: treasury_party, owner, amount }`.

`treasury_party` is an ordinary registered party that stands for the treasury as an issuer. It signs exactly once, as one of the authorizations on the submission that creates the `Treasury`; that submission also carries an authorization from every member. After that the treasury party's keys are never needed again: it is a signatory of every `Proposal`, so the body of `Execute` carries its authority, and that authority is what allows the `Iou` to be created. No single member, and no holder of the treasury party's keys, can issue alone. A `Treasury` create whose `threshold` is outside `1..=len(members)`, or whose `members` list has a duplicate, is rejected with `E_BAD_ARGS`.

`state_digest` is `H("hw/state/v1", canonical list of active contracts ordered by id)`.

## 11. Sealed submissions

A participant MAY seal an envelope to the ordering service so that a network observer never sees a revealed key before it is ordered.

```text
Sealed { x25519_ephemeral: [32], mlkem_ct: [1088], nonce: [12], ciphertext: bytes }
key = H("hw/seal/v1", x25519_shared || mlkem_shared || x25519_ephemeral || mlkem_ct)
```

The ciphertext is ChaCha20-Poly1305 over the canonical envelope with empty associated data. The ordering service publishes both public keys in genesis.

Version 2, for a domain whose genesis names a `seal_alg`:

```text
Sealed2 { alg: u8, classical_ephemeral: bytes, kem_ct: bytes, nonce: [12], ciphertext: bytes }
key = H("hw/seal/v2", u8(alg) || classical_shared || kem_shared || classical_ephemeral || kem_ct)
```

For `p384+ml-kem-1024`, `classical_ephemeral` is a 49-byte compressed P-384 point, `classical_shared` is the 48-byte x-coordinate of the ECDH result, `kem_ct` is 1,568 bytes, and the ciphertext is AES-256-GCM over the canonical envelope with empty associated data. A `Sealed2` whose `alg` is not the genesis `seal_alg` is refused by the ordering service before ordering.

This protects against outside observers only. It does nothing against the ordering service itself, which decrypts before ordering. That gap is deliberate and demonstrated (SPEC scenario S12).

## 12. Genesis

```text
Genesis {
  domain_label:      string
  ordering_alg:      u8
  ordering_pk:       bytes
  seal_x25519_pk:    [32]
  seal_mlkem_pk:     bytes
  governance:        list<bytes>     // ML-DSA-65 public keys, index = member number
  threshold:         u32
  created_at:        u64
}
domain_id = H("hw/domain/v1", canonical Genesis)
```

A version-1 genesis accepts roots `slh-dsa-sha2-128s` and `ml-dsa-65`, `Chain` lanes `p256` and `ed25519`, and `Static` lanes `ml-dsa-44`; its governance keys are `ml-dsa-65` and its sealing is `x25519+ml-kem-768`. Nothing about it changes.

A version-2 genesis states its choices:

```text
Genesis2 {
  domain_label:       string
  ordering_alg:       u8
  ordering_pk:        bytes
  seal_alg:           u8
  seal_classical_pk:  bytes
  seal_kem_pk:        bytes
  governance_alg:     u8
  governance:         list<bytes>     // public keys under governance_alg, index = member number
  threshold:          u32
  root_algs:          list<u8>        // accepted party-root algorithms, non-empty
  chain_algs:         list<u8>        // accepted Chain lane algorithms, may be empty
  static_algs:        list<u8>        // accepted Static lane algorithms, non-empty
  created_at:         u64
}
domain_id = H("hw/domain/v2", canonical Genesis2)
```

"The algorithms a domain accepts" in sections 4 and 9 means these lists. Every list is in ascending identifier order with no duplicate.

## 13. What this profile leaves out

Stated so nobody reads the proof of concept as more than it is: a single ordering operator per domain with no fault tolerance; no root rotation or recovery; no payload confidentiality (every participant of a domain sees every contract on it); no way to verify a peer domain's history beyond its ordering attestation (section 14.3); no recovery for a contract left in transit by an unlinked or unavailable target (section 15.5); no rotation of a domain's ordering key; a hash `H` fixed at 256 bits whatever the profile, so identifiers and commitments do not reach the hash strength the CNSA suites name; an algorithm sunset on a target domain that does not look at which classical algorithm authorized an unassignment elsewhere (section 16); no pruning of reassignment bookkeeping; no formal security proof. Each is tracked as an open item in the white paper.

## 14. Domains and links

### 14.1 A network is a set of linked domains

A **domain** is one genesis (section 12), one ordering service and one record time. Everything in sections 4 to 12 is per domain: party registrations, delegations, lane state, contracts, batches, the quantum day. Nothing in the protocol ranks domains. A **tributary domain** is a domain operated by one group for its own members (a cooperative, a bank group); a **confluence** is a domain that several groups link to so that their members can transact with each other (0.3 called it a shared domain). A confluence together with the tributary domains linked to it is a **watershed**. The two differ in who operates and joins them, not in any rule.

A party is its root key, so `party_id` is the same on every domain. A `PartyRegistration` is not bound to a domain and the same envelope registers the party anywhere; any participant MAY relay it. A `Delegation` is bound to one domain by its `domain` field, so a party holds separate lanes on each domain it acts on, and a key revealed on one domain opens no commitment on another.

### 14.2 Domain links

```text
DomainLink {
  domain:        [32]          // this domain
  peer_genesis:  Genesis       // the peer's genesis, in full
  inbound:       enum { Any, PqOnly }
  active:        bool
  nonce:         [16]
  approvals:     list<{ member: u32, sig: bytes }>   // separate signatures under this domain's governance algorithm
}
peer_id = H("hw/domain/v1", canonical peer_genesis)
```

Each approval signs `H("hw/domain-link/v1", domain || peer_id || u8(inbound) || u8(active) || nonce)`.

A link record is accepted when `domain` is this domain (`E_WRONG_DOMAIN`); `peer_id` differs from this domain's id (`E_BAD_ARGS`); `peer_genesis.ordering_alg` is an ordering attestation row of section 3 (`E_BAD_ARGS`); at least `governance.threshold` distinct genesis members signed validly (`E_GOVERNANCE`); and `nonce` has not been used by an accepted link record for the same peer (`E_DUPLICATE`).

`DomainLink2` is the same record with `peer_genesis: Genesis2` and `peer_id = H("hw/domain/v2", canonical peer_genesis)`; it is a separate `Envelope` variant, appended, so that a `DomainLink` written by 0.3 keeps its bytes. Either kind of domain may link either kind of peer.

An accepted record replaces any earlier record for the same peer. The domain's link state is `map<peer_id, { ordering_pk, inbound, active }>`. A record with `active = false` unlinks the peer and keeps its ordering key on file.

A link is one-directional: it says this domain accepts the peer's ordering attestations. A reassignment from S to T needs S to hold an active link for T and T to hold an active link for S. Two domains with no link between them exchange nothing directly.

### 14.3 What a link means

Linking a peer is a decision by this domain's governance to accept, as fact, what the peer's ordering key attests. A domain does not replay a peer's history. A peer whose ordering operator is dishonest can attest an unassignment that its own rules should have rejected, and the contract that arrives will be accepted here. A participant connected to both domains can detect this by replaying the peer; the protocol does not require it. This is the trust a link carries and it is stated in section 13.

## 15. Reassignment

A contract is active on at most one domain. Moving it takes two transactions: `Unassign` on the source domain S, then `Assign` on the target domain T, which carries the evidence bundle (section 8) of the first. The contract keeps its `id`, `args`, parties and `created_at`.

```text
contract_digest  = H("hw/contract/v1", canonical Contract)
reassignment_id  = H("hw/reassign-id/v1", S || T || contract_id || u64(t_u))
```

where `t_u` is the record time S assigned to the accepted `Unassign`.

Each domain keeps two maps besides its contract store:

- `outbound: map<reassignment_id, Contract>`, contracts unassigned from here;
- `inbound: map<reassignment_id, enum { Assigned, Refused }>`, reassignments decided here.

Neither is part of `state_digest`, whose definition (section 10) does not change. Both are a deterministic function of the batch log, so replicas agree on them through the outcomes they decide.

### 15.1 Unassign, on the source

Interpreted at record time `t` with authority set `A`:

1. The contract is active, else `E_CONTRACT_NOT_ACTIVE`.
2. `target` differs from this domain, else `E_BAD_ARGS`. `contract_digest` equals the digest of the stored contract, else `E_BAD_ARGS`.
3. This domain holds an active link for `target`, else `E_UNKNOWN_DOMAIN`.
4. The template's `reassigners` is non-empty, else `E_NOT_REASSIGNABLE`, and every reassigner is in `A`, else `E_AUTHORIZATION`.

Effect: the contract leaves the contract store and `outbound[reassignment_id]` holds it.

### 15.2 Assign, on the target

Let `e = evidence.entry`. Interpreted at record time `t` with authority set `A`, in this order:

1. `evidence.header.domain` is a peer with an active link here, else `E_UNKNOWN_DOMAIN`.
2. The evidence verifies under that peer's ordering key (attestation, Merkle path, entry root); `e.outcome` is `Accepted`; `e.envelope` is a `Submission` whose command is `Unassign` with `target` equal to this domain, `contract_id` equal to `contract.id` and `contract_digest` equal to the digest of `contract`. Else `E_BAD_EVIDENCE`.
3. `reassignment_id`, computed from the evidence with `t_u = e.record_time`, is not in `inbound`, else `E_REPLAY`.
4. Every signatory and observer of the contract is registered on this domain, else `E_UNKNOWN_PARTY`.
5. `A` contains at least one signatory or observer of the contract, else `E_AUTHORIZATION`.
6. If the link's `inbound` is `PqOnly`, or a quantum day is effective here at `t` (section 16): every authorization of the source submission in `e`, and every authorization of this `Assign` submission, has an empty `pk`, which is to say it used a `Static` lane. Else `inbound[reassignment_id] = Refused` and the outcome is `E_QUANTUM_DAY`. This is the only rejection of an `Assign` that changes state.
7. No contract with this id is active here, else `E_DUPLICATE`.

Effect: the contract is active on this domain and `inbound[reassignment_id] = Assigned`.

A rejection at steps 1, 2, 4 or 5 decides nothing: the same reassignment can be presented again.

### 15.3 Reclaim, on the source

A refused reassignment returns home. Let `e = evidence.entry`. Interpreted with authority set `A`:

1. `evidence.header.domain` is a peer this domain holds a link record for, active or not, else `E_UNKNOWN_DOMAIN`.
2. The evidence verifies under that peer's ordering key; `e.envelope` is a `Submission` whose command is `Assign`; `e.outcome` is `E_QUANTUM_DAY`. Else `E_BAD_EVIDENCE`. Because an `Assign` is exempt from rule 11 (section 6.1), `E_QUANTUM_DAY` on an `Assign` is only ever the step 6 refusal, so this outcome proves the target recorded `Refused`.
3. The `reassignment_id` computed from the inner `Assign` is in `outbound`, else `E_CONTRACT_NOT_ACTIVE`.
4. `A` contains at least one signatory or observer of the contract, else `E_AUTHORIZATION`.

Effect: the contract is active on this domain again, unchanged, and the `outbound` entry is removed.

### 15.4 Why this is safe

For one `reassignment_id` the target decides exactly once, `Assigned` or `Refused`, and never changes its mind (step 3). The source reactivates the contract only on proof of `Refused`. So a contract is never active on two domains, given that both ordering keys are honest (section 14.3). The proof the target relies on is the source's ML-DSA-65 attestation over a batch header; it does not depend on any classical signature staying unforgeable, so a reassignment made before a quantum day stays provable after it.

### 15.5 In transit

Between an accepted `Unassign` and its `Assign` the contract is active nowhere. If the target has unlinked the source, or is unreachable, it stays that way until the link returns. There is no timeout, because a timeout would compare two domains' clocks (section 7). This is a stated limitation.

## 16. Quantum day across domains

Each domain decides its own quantum day by its own governance (section 9). There is no network-wide record. Coordination is operational: the same `effective_record_time` proposed to each domain and approved by each domain's members.

What the protocol guarantees when domains cut over at different times:

- On a domain whose quantum day is effective, no classical authorization is accepted (rule 11), including on `Assign`, where section 15.2 step 6 enforces it and records a refusal instead of leaving the reassignment undecided.
- Such a domain also refuses a contract whose `Unassign` was authorized classically on a peer (section 15.2 step 6), and the owner reclaims it (section 15.3) and moves it again from a `Static` lane.
- A domain MAY apply the same policy to one peer earlier, by linking it with `inbound = PqOnly`.
- An algorithm sunset (section 9) that leaves some classical algorithm in service is not a quantum day and does not trigger section 15.2 step 6. A domain that has retired `p256` and kept `p384` still accepts a contract unassigned under `p256` on a peer, unless the link is `PqOnly`.
- Domains on different profiles link and reassign like any others. A party registers on a domain only if that domain accepts its root algorithm, so a party that means to act on a `cnsa` domain needs an `ml-dsa-87` root from the start: `party_id` is the hash of the root key and cannot be carried to another algorithm.
