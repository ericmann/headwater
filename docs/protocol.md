# Headwater protocol (proof-of-concept profile)

Version: 0.1 Status: draft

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
| Chain lane | `p256` (default) | ECDSA P-256, SHA-256, low-S | 33 B compressed key, 64 B signature |
| Chain lane | `ed25519` | Ed25519 | 32 B key, 64 B signature |
| Static lane | `ml-dsa-44` | ML-DSA, FIPS 204 | 1,312 B public key, 2,420 B signature |
| Ordering attestation | `ml-dsa-65` | ML-DSA, FIPS 204 | One signature per batch |
| Governance | `ml-dsa-65` | ML-DSA, FIPS 204 | One signature per member |
| Sealed submission | `x25519+ml-kem-768` | Hybrid KEM, then ChaCha20-Poly1305 | Section 11 |
| Baseline only | `fn-dsa-512` | Falcon-512 | Benchmarks only, never on the ledger |

"Classical" below means `p256` and `ed25519`. "Post-quantum" means everything else in the table.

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

A party is its root key. The proof of concept does not rotate or recover a root (non-goal; see SPEC section 2).

### 4.2 Delegation

```text
Delegation {
  party:        [32]         // party_id
  domain:       [32]         // domain_id from genesis
  kind:         enum {
                  Chain  { alg: u8, c1: [32] }       // alg is p256 or ed25519
                  Static { alg: u8, pk: bytes }      // alg is ml-dsa-44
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

A delegation is accepted when its party is registered, `domain` is this domain, `root_sig` verifies, `not_before <= not_after`, `max_uses >= 1`, and no delegation with the same id exists. A `Chain` delegation whose record time is at or after an effective quantum day (section 9) is rejected with `E_QUANTUM_DAY`. If `supersedes` names a delegation of the same party, that lane becomes `Revoked` at this record's record time. The root signature is verified once, here; the lane state is the cache.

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

`counter` starts at 0 and increments until the output is a valid non-zero scalar for the curve. For `ed25519` the 32 bytes are the seed of the signing key and `counter` stays 0. The seed never leaves the participant's keystore.

## 5. Commands and submissions

```text
Command enum {
  Create   { template: string, args: bytes }
  Exercise { contract_id: [32], choice: string, args: bytes }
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
  PartyRegistration, Delegation, Revocation, Submission, QuantumDay
}
```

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
11. If the lane is classical and a quantum day is effective at `t` (section 9): `E_QUANTUM_DAY`.
12. The command's template is in `scope.templates` (or the list is empty), and its `amount` argument, if the template declares one, is at most `scope.max_amount`. Else `E_OUT_OF_SCOPE`.

Then **interpretation** (section 10) with the authorizing parties as the initial authority set. A failure rejects with `E_AUTHORIZATION`, `E_CONTRACT_NOT_ACTIVE`, `E_UNKNOWN_TEMPLATE`, `E_UNKNOWN_CHOICE`, `E_BAD_ARGS` or `E_CHOICE_FAILED`. Links stay consumed and the contract store is unchanged.

The rule behind steps 7 to 12: once a submission that reveals a matching key is sequenced, that key is public, so the link is spent whatever happens to the business transaction. This is "consume on sequencing".

### 6.2 What the validator cannot see: pipelining

A holder MAY keep up to `lane.pipeline_depth` submissions in flight on one lane. Submission `i+1` reveals `pk_{i+1}` before the validator has opened `c_{i+1}`.

If submission `i` is not sequenced and `i+1` is, `i+1` fails step 5 with `E_COMMITMENT_MISMATCH` and the lane state does not change. But `pk_{i+1}` is now in the log, and `c_{i+1}` would become the open commitment if `i` were sequenced later. The validator cannot detect this, because it has never seen `c_{i+1}`.

Holder rule: on any `E_COMMITMENT_MISMATCH` for its own lane, and on any submission not sequenced by its `max_sequencing_time`, the participant MUST stop using the lane and MUST issue a new delegation with `supersedes` set to the old one. The proof of concept implements the holder rule and measures how often it fires. The residual window (between the leak and the superseding delegation being sequenced) is a known limitation, stated in the README.

### 6.3 Rejection codes

`E_WRONG_DOMAIN`, `E_UNKNOWN_PARTY`, `E_UNKNOWN_DELEGATION`, `E_DUPLICATE_PARTY`, `E_REPLAY`, `E_LANE_CLOSED`, `E_REVOKED`, `E_COMMITMENT_MISMATCH`, `E_BAD_SIGNATURE`, `E_MAX_SEQUENCING_TIME`, `E_NOT_YET_VALID`, `E_EXPIRED`, `E_MAX_USES`, `E_QUANTUM_DAY`, `E_OUT_OF_SCOPE`, `E_AUTHORIZATION`, `E_CONTRACT_NOT_ACTIVE`, `E_UNKNOWN_TEMPLATE`, `E_UNKNOWN_CHOICE`, `E_BAD_ARGS`, `E_CHOICE_FAILED`, `E_BAD_ROOT_SIGNATURE`, `E_DUPLICATE`, `E_GOVERNANCE`, `E_MALFORMED`.

The set is closed. Each code has one stable string, printed exactly as written here.

## 7. Record time

- The ordering service assigns every envelope its own record time.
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
- `attestation` is the ordering key's ML-DSA-65 signature over `H("hw/batch/v1", canonical BatchHeader)`.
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
  affected:               list<u8>      // algorithm identifiers; the PoC accepts only [p256, ed25519]
  nonce:                  [16]
  approvals:              list<{ member: u32, sig: bytes }>   // separate ML-DSA-65 signatures
}
```

Each approval signs `H("hw/quantum-day/v1", domain || u64(effective_record_time) || affected || nonce)`.

A quantum-day record is accepted at record time `t` when:

- at least `governance.threshold` distinct genesis members signed validly (`E_GOVERNANCE` otherwise);
- `effective_record_time >= t + quantum_day.min_notice_ms * 1000` (`E_GOVERNANCE`);
- no earlier quantum day is already effective at `t` (`E_DUPLICATE`).

An accepted record replaces a pending one, so the date can move in either direction until it takes effect. After that it is permanent.

A quantum day is **effective at `t`** when an accepted record has `effective_record_time <= t`. From then on rule 11 rejects every classical authorization and section 4.2 rejects every new `Chain` delegation.

There is no grace policy. Under record-time semantics a submission sequenced before the effective time is accepted and one sequenced after it is rejected; the notice period is the only drain.

After quantum day a party authorizes with `Static` lanes. Contracts are untouched: the contract-store digest immediately before and after the effective time is identical when no command lands in between.

## 10. Contracts and authorization

The contract model follows the signatory/controller/observer structure familiar from Daml. Templates are native Rust, registered at build time. There is no contract language and no VM.

```text
Contract { id: [32], template: string, args: bytes, signatories: set<party>, observers: set<party>, created_at: u64 }
contract_id = H("hw/contract-id/v1", submission_id || u32(create index within the transaction))
```

A template declares: its argument type; `signatories(args)`; `observers(args)`; an optional `amount(args)`; and a list of choices, each with `controllers(args, choice_args)`, a `consuming` flag, and a body.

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
| `Proposal { treasury, treasury_party, members, threshold, proposer, action, expires_at, approvals }` | treasury_party and all members | none | `Approve { member }`, controller that member, consuming: `member` MUST be in `members` and not in `approvals`; recreates the proposal with the member added. `Execute { member }`, controller that member, consuming: requires `len(approvals) >= threshold` and record time `< expires_at`; performs `action`. `Expire { member }`, controller that member, consuming: requires record time `>= expires_at`. |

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

## 13. What this profile leaves out

Stated so nobody reads the proof of concept as more than it is: a single ordering operator with no fault tolerance; no root rotation or recovery; no payload confidentiality (every participant sees every contract); no cross-domain reassignment; no formal security proof. Each is tracked as an open item in the white paper.
