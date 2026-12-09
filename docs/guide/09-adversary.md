# The adversary

This page covers the adversary model, the escrow that simulates it, each attack of scenario S11 with the rule that defeats it, the attacks that exist only between domains (S13 and S16), sealed submissions and what an observer sees with sealing on and off, and the gap that scenario S12 demonstrates: what it is, why this design does not close it, and what would. It explains `PROTO §11` (sealed submissions) and uses `PROTO §4.2`, `PROTO §6.1` and `PROTO §8` for the rules that defeat the attacks. The gap itself is stated in `PROTO §11` and `PROTO §13`.

## The model

The adversary of this design holds no key at the start. It watches public keys appear and, a fixed time **tau** after it first sees a classical public key, it holds the matching private key. The time is the configuration key `adversary.tau_ms` (default 200). This is what a quantum computer that recovers a private key from a public one would give an attacker, with the cost of the computation reduced to one number.

A classical lane key is single use, so the only way to see a key is for a participant to reveal it in a submission (`PROTO §4.5`). The adversary can see it in three places: in a published batch, in transit between a participant and the ordering service, and in the ordering service's queue before the submission is ordered. Which of these it can reach is what separates S11 from S12.

The adversary never has a root key. A root key is a post-quantum key (`PROTO §3`), and the model does not break it.

## The escrow

The **escrow** is how the simulation obtains a private key. When `adversary.escrow` is on (default off), a participant appends each classical private key it derives to a file, the escrow file, together with the public key. The adversary service reads that file and nothing else: it holds no key of its own, and it takes from the file only a key whose public half it has already observed, and only after `tau` has passed since it first observed it. The escrow exists only to simulate a quantum computer. Nothing in the ledger reads it.

The adversary is an HTTP service with the control API documented in `docs/api.md` (`GET /v1/observed`, `POST /v1/forge/reuse`, `POST /v1/forge/backdated`, `POST /v1/forge/delegation`, `POST /v1/forge/evidence`, `POST /v1/front-run`) and a forwarding **tap** that sits between a participant and the ordering service. `GET /v1/observed` counts what it has seen, and `keys_seen_early` counts keys seen on the tap or in the queue before any published batch held them.

## The attacks of S11

Each attack is made with a key the adversary has recovered. Each row names the rule that defeats it and the assertion that shows it in `docs/scenarios.md`.

| Attack | What it tries | Rejected by | Assertion |
|---|---|---|---|
| Reuse | After A's transfer is sequenced, sign a new transfer of A's other `Iou` with the key that transfer revealed | Rule 5 of `PROTO §6.1`: the key's commitment is not the lane's open commitment any more, `E_COMMITMENT_MISMATCH` | `S11-E1` |
| Backdate | Present the recovered key with an earlier `max_sequencing_time` and a claimed link index, hoping to be judged as of an earlier moment | The same rule 5, `E_COMMITMENT_MISMATCH`: record time decides, and nothing the submitter claims about time is consulted | `S11-E2` |
| Forge a delegation | Delegate on A's behalf with a classical key in place of A's root signature | `PROTO §4.2`: the root signature must verify, `E_BAD_ROOT_SIGNATURE` | `S11-E3` |
| Forge evidence | Present a transfer, validly signed with a recovered key, as a historical evidence bundle | `hw evidence verify`: the entry is not a member of the attested batch's entry root, because the ordering key signed no such batch (`PROTO §8`); the genuine bundle for the same lane index verifies | `S11-E4` |

Why the reuse fails: when the transfer was sequenced, rule 7 consumed the link and advanced the lane to the next commitment. The key that was revealed hashes to the old commitment. The lane's open commitment is the new one, so a signature by the recovered key never even reaches the signature check, and the lane state does not change. The tests are `rule_6_1_05_commitment_mismatch_leaves_lane_unchanged` and `rule_6_1_07_link_consumed_and_commitment_advances`. The delegation attack is `rule_4_2_root_signature_must_verify`. The evidence tamperings have their own tests (claim C-07) and the claim for reuse is C-12.

<!-- flow: adversary-attacks -->

```mermaid
sequenceDiagram
    participant PA as Participant a
    participant S as Sequencer
    participant X as Adversary
    participant V as Evidence verifier
    PA->>S: POST /v1/submit
    S-->>PA: the transfer is sequenced and the key is public in the batch
    X->>S: GET /v1/batches
    Note over X: first sight of the public key, wait tau, read the escrow of Participant a
    X->>S: POST /v1/forge/reuse
    Note over S: rule 5, rejected with E_COMMITMENT_MISMATCH
    X->>S: POST /v1/forge/backdated
    Note over S: rule 5, rejected with E_COMMITMENT_MISMATCH
    X->>S: POST /v1/forge/delegation
    Note over S: rejected with E_BAD_ROOT_SIGNATURE
    X->>V: a forged evidence bundle from POST /v1/forge/evidence
    Note over V: fails, not a member of the attested entry root
```

The last two items of S11 concern the network, not the ledger rules.

## Between domains

A network adds two things to try: a key recovered on one domain used on another, and evidence that the source domain never attested (`PROTO §14`, `PROTO §15`).

### A key from another domain

In S13, with the escrow on, the adversary recovers the key M revealed on `coop` and signs a submission for M's lane on `main` with it. It is rejected with `E_COMMITMENT_MISMATCH` (`S13-E5`, claim C-41): a delegation is bound to one domain, so M's lane on `main` has its own seed and its own commitments, and the recovered key opens none of them. Sending something M did sign for `coop`, its delegation or a submission byte for byte, to `main` is `E_WRONG_DOMAIN` (`S13-E3`, `S13-E4`).

### Forged and altered evidence

An `Assign` moves a contract on the strength of an evidence bundle, so S16 attacks the bundle. The target verifies it inside the ledger, under the ordering key its link records for the source.

| Attempt | Outcome | Assertion |
|---|---|---|
| The genuine bundle with the contract's `amount` changed | `E_BAD_EVIDENCE`: the digest in the attested unassign no longer matches | `S16-E2` |
| One byte of the attestation flipped, or one node of the Merkle path | `E_BAD_EVIDENCE` | `S16-E3` |
| The bundle of an unassign the source rejected | `E_BAD_EVIDENCE`: the attested outcome is not `Accepted` | `S16-E4` |
| The genuine entry attested again with an ordering key the adversary generated, under the source's domain id | `E_BAD_EVIDENCE`: only the key on file counts (claim C-45) | `S16-E5` |
| The genuine assign, presented by a party that is neither signatory nor observer | `E_AUTHORIZATION` | `S16-E6` |
| The genuine assign after it was accepted | `E_REPLAY`: the contract appears once on the target (claim C-46) | `S16-E8` |

What none of these tries is the source's own ordering key. An attacker holding it, or a dishonest source operator, can attest an unassign its rules should have rejected, and the target will accept it. That is the trust a link carries (`PROTO §14.3`, `17-domains-and-links.md`), not something the target checks. The ordering key is `ml-dsa-65`, which this adversary model does not break.

## Sealed submissions

A participant MAY seal an envelope to the ordering service so that an observer on the network never sees a revealed key before it is ordered (`PROTO §11`). A **sealed submission** is a `Sealed` value, `{ x25519_ephemeral, mlkem_ct, nonce, ciphertext }`, whose ciphertext is ChaCha20-Poly1305 over the canonical envelope, under a key derived by `H` with the tag `hw/seal/v1` from an X25519 shared secret and an ML-KEM-768 shared secret together. Either alone is not enough to read it. The ordering service's two public keys are in the genesis record (`PROTO §12`). The default is `submit.sealed` on, and a sealed body is sent with the content type `application/x-hw-sealed` to `POST /v1/submit`.

What the tap sees, in S11:

| `submit.sealed` | The tap sees | Keys seen early | Assertion |
|---|---|---|---|
| on | An opaque sealed body | 0 | `S11-E5` |
| off | The canonical envelope, with the revealed key in it | At least one | `S11-E6` |

With sealing off the adversary sees a key before its batch is published. A forgery by that key still fails as long as the honest submission is sequenced first: in S11 the forgery is sent after the honest submission and is rejected with `E_COMMITMENT_MISMATCH`. Sealing therefore protects only against a party who can read the network. It protects nothing against the one that decrypts: the ordering service, which opens every sealed body before it orders it.

## The S12 gap

This build does not close one gap, and states it plainly. A dishonest ordering operator can read a submission before it orders it, wait `tau`, recover the single-use key from the key the submission reveals, and put its own submission, signed by that key, ahead of the honest one. Whichever is sequenced first consumes the link (rule 7). If the operator's is first, it is accepted and the honest submission fails with `E_COMMITMENT_MISMATCH`. The race is between `tau` and the time before the honest submission is ordered, which is bounded by the batch interval, `batch.interval_ms`.

S12 runs the race twice, with the sequencer started with `HW_DEBUG_QUEUE=1` so that the queue is readable (`GET /debug/queue`, `POST /debug/insert-front`), and the adversary front-runs through `POST /v1/front-run`:

- `adversary.tau_ms` below `batch.interval_ms`: the forged submission is `Accepted` and the honest one is `E_COMMITMENT_MISMATCH`. The verdict line reads `PASS known gap demonstrated: a dishonest ordering operator with a fast machine wins`. This is assertion `S12-E1`, and claim C-38 records it as a limitation.
- `adversary.tau_ms` above `batch.interval_ms`: the honest submission is `Accepted` and the forgery is `E_COMMITMENT_MISMATCH`. This is assertion `S12-E2`. Both intervals are printed.

The scenario passes by showing the attack succeed. The verdict is a statement that the limitation was measured, not that it is absent, and nothing in this build changes the scenario or the ordering model to make it go away.

<!-- flow: ordering-race-forgery-first -->

```mermaid
sequenceDiagram
    participant PA as Participant a
    participant S as Sequencer
    participant X as Adversary
    PA->>S: POST /v1/submit
    X->>S: GET /debug/queue
    Note over X: the revealed key is in the queue, wait tau, which is shorter than the batch interval
    X->>S: POST /debug/insert-front
    Note over S: the forged submission is ordered first and accepted, the link is consumed
    Note over S: the honest submission is ordered next and rejected with E_COMMITMENT_MISMATCH
    S-->>PA: the honest submission failed, so the holder rule re-anchors the lane
```

<!-- flow: ordering-race-honest-first -->

```mermaid
sequenceDiagram
    participant PA as Participant a
    participant S as Sequencer
    participant X as Adversary
    PA->>S: POST /v1/submit
    X->>S: GET /debug/queue
    Note over X: the revealed key is in the queue, wait tau, which is longer than the batch interval
    Note over S: the batch closes, the honest submission is ordered first and accepted, the link is consumed
    X->>S: POST /debug/insert-front
    Note over S: the forged submission is ordered next and rejected with E_COMMITMENT_MISMATCH
```

### Why this design does not close it

Validity is decided on record time, which the ordering service assigns (`PROTO §7`). That is the design's strength, and it is also the reason the operator's power cannot be removed from inside the ledger: whoever orders decides which of two submissions that use the same key comes first. The participants re-run the ledger over each batch and compare, so an operator cannot forge an outcome unseen, but the outcome of a race it decides is a valid outcome. A single-use key is safe against an adversary who sees it only after it is spent. It is not safe against one who sees it before it is ordered, and the ordering service sees every submission in the clear before it is ordered.

### What would close it

Two things together, both out of scope here. The ordering service would be a fault-tolerant group, so that no single operator decides an order. And the submissions would be encrypted before ordering and opened only after the order is fixed (encrypt-then-order), so that no member of the group reads a key before its position is final. Sealing to one service, as `PROTO §11` does, is the first half of this and not the second. The remaining open items of the design are listed in `10-limitations.md`.
