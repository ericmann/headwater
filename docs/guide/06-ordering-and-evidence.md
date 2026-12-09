# Ordering and evidence

This page covers how the ordering service assigns record time and builds attested batches, how a participant verifies and replays them, how an evidence bundle proves one entry offline, what genesis fixes, and how the sequencer and a participant restart. It explains `PROTO §7` (record time), `PROTO §8` (batches, attestations and evidence) and `PROTO §12` (genesis). The ledger rules that decide each entry's outcome are on `05-submissions.md`; what the ordering service can and cannot do to a sealed submission is on `09-adversary.md`.

## Record time

**Record time** is a `u64` count of microseconds since the Unix epoch, assigned by the ordering service (`PROTO §7`). No other clock takes part in any validity decision. Three rules define it:

1. The ordering service assigns every envelope its own record time.
2. Record times are strictly increasing across the whole domain, including across batches.
3. `record_time = max(clock_now_micros, previous_record_time + 1)`. The clock is injected into the sequencer; nothing in the ledger crates reads one (`crates/hw-sequencer/src/clock.rs` is the only file that names a system clock).

A submitter's `max_sequencing_time` must be at most `submit.max_sequencing_ms` after the participant's own clock at signing time. The ledger does not enforce that upper bound, since it cannot know when a submission was signed; it enforces rule 8 of `PROTO §6.1` (`05-submissions.md`).

Each domain has its own ordering service and its own record time (`PROTO §7`, `PROTO §14.1`). The three rules hold within a domain, and no rule of the protocol compares a record time of one domain with a record time of another. A record time from a peer appears in one place, as bytes inside a `reassignment_id` (`18-reassignment.md`).

The window of every lane, the cutover of a quantum day and the expiry of a proposal are all compared with record time. That is why a replica that replays the same batches reaches the same outcomes without a clock of its own.

## What the ordering service decides

The **ordering service** decides the order of envelopes, the record time of each and where one batch ends and the next begins (`batch.interval_ms`, `batch.max_entries`). It runs the ledger over each envelope with `hw_ledger::apply` to find the outcome it writes into the entry, and it signs the header. It does not decide validity by any rule of its own: a participant re-runs `apply` on every entry and stops if it disagrees.

It does not decide who may sign; that is the lane state. It cannot forge an entry with a party's authority, because it has no party's keys. It can choose the order, delay an envelope, or read a sealed one before ordering it (`PROTO §11`; scenario S12).

A queued envelope is validated only enough to decode it. A body that does not decode, or a sealed body that does not open, is refused at `POST /v1/submit` with `E_MALFORMED` and never reaches a batch.

## Batches

A **batch** is a header, a list of entries and an attestation (`PROTO §8`). Rejected envelopes stay in the batch: their outcome is part of what the replicas agree on. An empty batch is never produced.

A domain link (`PROTO §14.2`) is an envelope like the others: it is ordered, appears in a batch with its outcome and takes effect at its record time. So a participant learns a domain's links by replaying its batches. The link state and the two reassignment maps are not part of `state_digest`; replicas agree on them because they follow from the log and decide outcomes the replicas compare.

### Batch header

The **batch header** is encoded in this order:

| Field | Type | Meaning |
|---|---|---|
| `domain` | 32 bytes | The domain id |
| `height` | `u64` | Starts at 1 |
| `prev_hash` | 32 bytes | `H("hw/batch/v1", previous header)`, or 32 zero bytes at height 1 |
| `first_time` | `u64` | Record time of the first entry |
| `last_time` | `u64` | Record time of the last entry |
| `entry_root` | 32 bytes | The Merkle root over the entries |
| `state_digest` | 32 bytes | `H("hw/state/v1", ...)` of the contract store after this batch (`PROTO §10`) |
| `count` | `u32` | The number of entries |

An **entry** is `{ record_time: u64, envelope, outcome: u8 }`. The outcome is 0 for `Accepted`, else the 1-based index of the rejection code in `PROTO §6.3`.

### The Merkle tree

The **entry root** is the root of a binary tree over the entries:

- `leaf_i = H("hw/leaf/v1", canonical Entry_i)`.
- `node = H("hw/node/v1", left || right)`.
- An odd node at any level is promoted unchanged to the next level. A promoted level contributes no element to an inclusion path.

The implementation is `crates/hw-ledger/src/merkle.rs`: `merkle_root`, `merkle_path` and `root_from_path`.

### Attestation

The **attestation** is the ordering key's ML-DSA-65 signature over `H("hw/batch/v1", canonical BatchHeader)`. It covers the header, and through `entry_root` every entry, and through `prev_hash` every earlier header. One signature per batch is the cost the design pays for ordering in post-quantum terms, shared by every entry in it (`03-cryptography.md`).

## What a participant verifies

A participant fetches batches with `GET /v1/batches` from the next height and, for each, verifies before it replays (`PROTO §8`; `crates/hw-ledger/src/batch.rs`, `verify_and_replay`). Each check that fails is a **divergence**, which stops the participant with a logged reason:

| Divergence | What failed |
|---|---|
| `BadAttestation` | The attestation does not verify under the ordering public key from genesis |
| `WrongDomain` | The header belongs to another domain |
| `BadLink` | The height is not the previous one plus one, or `prev_hash` is not the hash of the previous header |
| `BadCount` | `count` is zero or is not the number of entries |
| `BadEntryRoot` | The entry root does not match the entries |
| `BadRecordTime` | Record times are not strictly increasing, are not above the previous batch's `last_time`, or do not match `first_time` and `last_time` |
| `OutcomeMismatch` | Replaying an entry through `apply` gives a different outcome than the entry records; the index of the entry is reported |
| `StateDigestMismatch` | After replaying the batch the state digest differs from `state_digest` |

The first six checks run before any entry is applied, so a bad batch leaves the participant's state untouched; an outcome or digest mismatch happens during replay and the participant stops for good. A stopped participant refuses further work and answers `503` on its HTTP interface.

## Evidence

An **evidence bundle** proves, offline, that an envelope was ordered at a record time with a given outcome (`PROTO §8`):

| Field | Meaning |
|---|---|
| `entry` | The entry: record time, envelope and outcome |
| `index` | The entry's position in the batch |
| `path` | The sibling hashes from the leaf to the root, with none for a promoted level |
| `header` | The batch header |
| `attestation` | The ordering key's signature over the header |

An **evidence verifier** needs only the domain's ordering public key. It checks that the attestation verifies over the header, that `index` is below `count`, that the entry's record time lies between `first_time` and `last_time`, and that the leaf of the entry, climbed along `path` at `index`, gives `entry_root` (`crates/hw-ledger/src/evidence.rs`, `verify_evidence`). The four failures are `BadAttestation`, `IndexOutOfRange`, `RecordTimeOutsideBatch` and `EntryNotInBatch`.

Verification does not depend on any classical signature being unforgeable: the only signature involved is the ML-DSA-65 attestation, and the rest is hashing. A bundle for a submission is served at `GET /v1/evidence/{id}`. On the command line `hw evidence fetch` writes one to a file and `hw evidence verify` checks a file against an ordering public key file.

What a bundle shows is the outcome and record time the ordering service attested. It does not show the state after the entry, and it does not show that the ordering service ordered honestly; it shows what it signed.

### Evidence between domains

An evidence bundle is also the only proof one domain accepts about another. An `Assign` carries the bundle of the source's `Unassign`, and a `Reclaim` carries the bundle of the target's refusal. The ledger verifies each inside `apply`, with the same function `hw evidence verify` calls, under the ordering key recorded in its link for that peer (`17-domains-and-links.md`). A domain does not replay a peer's history, so what the peer's ordering key signed is accepted as fact (`PROTO §14.3`). `hw evidence verify <bundle> --ordering-pk <file>` checks the same bundle with nothing but the key (S15).

## Genesis and the domain

**Genesis** is the one record that creates a domain (`PROTO §12`):

| Field | Meaning |
|---|---|
| `domain_label` | A display string |
| `ordering_alg` | The algorithm id of the ordering key |
| `ordering_pk` | The ordering public key, the only key a verifier needs |
| `seal_x25519_pk` | The X25519 public key for sealed submissions |
| `seal_mlkem_pk` | The ML-KEM-768 public key for sealed submissions |
| `governance` | The ML-DSA-65 public keys of the governance members; the index is the member number |
| `threshold` | How many distinct members must approve a quantum day or a domain link |
| `created_at` | A `u64` timestamp |

The **domain** id is `H("hw/domain/v1", canonical Genesis)`. Every record that names a domain names this hash, so changing any genesis field, including the ordering key, creates a different domain. A participant fetches the genesis of each domain it follows at start, with `GET /v1/genesis`.

## The path of one submission

<!-- flow: submission-end-to-end -->

```mermaid
sequenceDiagram
    participant A as Party A
    participant Pa as Participant a
    participant S as Sequencer
    participant Pb as Participant b
    participant Pc as Participant c
    A->>Pa: POST /v1/commands
    Note over Pa: pick a lane, reveal pk_i, commit to c_next, sign
    Note over Pa: seal the envelope to the ordering service
    Pa->>S: POST /v1/submit (sealed)
    S-->>Pa: receipt counter
    Note over S: open the seal, queue the envelope
    Note over S: assign record time, apply, build the batch, attest
    Pa->>S: GET /v1/batches
    S-->>Pa: the batch
    Pb->>S: GET /v1/batches
    S-->>Pb: the batch
    Pc->>S: GET /v1/batches
    S-->>Pc: the batch
    Note over Pa,Pc: each verifies the attestation, the link and the root, replays every entry, compares outcomes and state digest
    A->>Pa: GET /v1/submissions/{id}
    Pa-->>A: outcome, record time and height
```

The receipt is a counter that says the envelope was queued; it is not an outcome. The outcome is known only when the batch holding the entry has been replayed.

<!-- flow: evidence-offline -->

```mermaid
sequenceDiagram
    participant V as Evidence verifier
    participant Pa as Participant a
    V->>Pa: GET /v1/evidence/{id}
    Pa-->>V: the evidence bundle
    Note over V: needs only the ordering public key
    Note over V: verify the attestation over the header
    Note over V: climb the path from the leaf, compare with the entry root
    Note over V: read record time and outcome from the entry
```

## Restart

The sequencer keeps `ordering.key`, `seal.key`, `genesis.bin` and `batches.log` in its data directory. `batches.log` is an append-only file of frames, each a `u32` length followed by one canonical batch, flushed to disk before the batch is served. On a restart the sequencer loads the keys and genesis and replays every logged batch through the same verification a participant uses; record time continues above the last logged `last_time`. A log that does not replay stops the start.

A participant keeps one keystore and, for each domain it follows, its own verified copy of the batches in a `batches.log` (the layout is in `21-running-the-network.md`). On a restart it does the following for each domain: it fetches genesis, replays its copy and then fetches what is missing. It rebuilds its lanes from the keystore and the replayed ledger state, with two rules:

- An open `Static` lane is usable as it is, because replay protection is the submission id.
- An open `Chain` lane comes back stopped. After a restart the participant cannot know that nothing it signed on the lane is still unsequenced, so the holder rule of `PROTO §6.2` requires it to stop using the lane and to supersede it. A lane the ledger no longer has open comes back stopped and already replaced.

Counters kept in memory, such as root-signature counts, start empty.

<!-- flow: participant-restart-catch-up -->

```mermaid
sequenceDiagram
    participant O as Operator
    participant Pa as Participant a
    participant S as Sequencer
    O->>Pa: restart
    Pa->>S: GET /v1/genesis
    S-->>Pa: genesis
    Note over Pa: replay its own batches.log, verifying every batch
    Note over Pa: restore lanes, open Chain lanes come back stopped
    Pa->>S: GET /v1/batches
    S-->>Pa: the batches it missed
    Note over Pa: verify and replay each one
    Pa->>S: POST /v1/submit (delegation superseding each open Chain lane)
    Note over S: the old lanes become Revoked, the new ones are Open
```
