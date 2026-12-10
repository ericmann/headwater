# HTTP API

Every HTTP endpoint of the three services as built, with the fields each one reads and writes.
JSON exists only at this boundary: everything hashed or signed is canonical bytes, carried as
lowercase hex in JSON and as raw bytes in the octet-stream endpoints. Ids are lowercase hex: a
party, delegation, contract or domain id is 64 hex characters, a submission id 32. Times are
microseconds on the ordering service's record-time scale unless a name ends in `_ms`.

The default listen addresses are `0.0.0.0:7000` (sequencer), `0.0.0.0:7100` (participant),
`0.0.0.0:7200` (adversary control API) and `0.0.0.0:7001` (adversary tap); `HW_LISTEN` changes the
first three and `HW_ADVERSARY_TAP_LISTEN` the last. The services are written to be run on one
trusted network for a demonstration and have no authentication.

Errors from the participant and the adversary are JSON, `{"error": "<text>"}`, with the status
given under each route. The sequencer answers errors with a plain-text body.

## Sequencer

The ordering service. It decodes what it is given and queues it; validity is decided later, by
the ledger, when a batch is built, so a `202` means "queued", never "accepted".

### GET /v1/genesis

The domain's genesis record, which a participant fetches once at start-up.

| Part | Type | Meaning |
|---|---|---|
| response body | `application/octet-stream` | the canonical `Genesis` |

Status: `200` on a domain with a version-1 genesis, `404` on a domain with a version-2 genesis (fetch `GET /v1/genesis2`).

### GET /v1/genesis2

The domain's genesis record when it is a version-2 genesis (PROTO 12): the algorithms the domain accepts are named in it. A participant asks this route first and falls back to `GET /v1/genesis`.

| Part | Type | Meaning |
|---|---|---|
| response body | `application/octet-stream` | the canonical `Genesis2` |

Status: `200` on a domain with a version-2 genesis, `404` on a domain with a version-1 genesis.

### POST /v1/submit

Queue one envelope for ordering.

| Part | Type | Required | Meaning |
|---|---|---|---|
| request body | bytes | required | the canonical `Envelope`; or, for a sealed content type, a sealed box that the ordering service opens first |
| `Content-Type` header | text | optional | `application/x-hw-sealed` for a `Sealed` (the form of a version-1 genesis), `application/x-hw-sealed2` for a `Sealed2` (the form of a version-2 genesis); matched exactly, and anything else is read as a plain envelope |
| response body | `application/octet-stream` | | a 16-byte big-endian receipt counter |

A domain accepts only the sealed form of its own genesis version: a `Sealed` sent to a version-2
domain, a `Sealed2` sent to a version-1 domain, and a `Sealed2` whose algorithm is not the
domain's sealing row are refused before ordering with `E_ALGORITHM`, and no entry is made for them.

Status: `202` queued; `400` with the rejection code as the body (`E_ALGORITHM` for a sealed form
the domain does not take, `E_MALFORMED` when the bytes do not decode or do not open).

### GET /v1/batches

The batches with height at or above `from`, in order; optionally waiting for one.

| Part | Type | Required | Meaning |
|---|---|---|---|
| query `from` | integer | optional | first height wanted; default 1 |
| query `wait_ms` | integer | optional | when no batch is available, wait up to this many milliseconds for one; default 0 |
| response body | `application/octet-stream` | | each batch as `u32 length` then the canonical `Batch`; empty when there is none (after the wait) |

Status: `200`.

### GET /v1/health

The height of the last batch.

| Part | Type | Meaning |
|---|---|---|
| `height` | integer | the number of batches ordered |

Status: `200`, `application/json`.

### GET /debug/queue

The envelopes waiting to be ordered, oldest first. Served only when the sequencer was started with
`HW_DEBUG_QUEUE=1` (scenario S12 sets it, and no other does). Without it the route answers `404`
with an empty body, as if it did not exist.

| Part | Type | Meaning |
|---|---|---|
| response body | `application/octet-stream` | for each queued envelope, its canonical bytes with a length prefix |

Status: `200` with the switch, `404` without.

### POST /debug/insert-front

Put an envelope at the front of the queue, ahead of what is waiting. Served only with
`HW_DEBUG_QUEUE=1`; without it the route answers `404`. It is how scenario S12 plays a dishonest
ordering operator.

| Part | Type | Required | Meaning |
|---|---|---|---|
| request body | bytes | required | the canonical `Envelope` |

Status: `202` inserted; `400` with `E_MALFORMED` when the bytes do not decode; `404` without the
switch.

## Participant

The one process that holds root keys and lane seeds. It signs, submits, verifies every batch and
replays it.

A participant follows one or several domains. Every route below that reads or changes a
domain's state takes `?domain=<label or hex domain id>`. With one domain it may be left out.
With several, a request that names none, or one not followed, answers `400` with
`{"error": "<text>", "domains": ["<label>", …]}`.

### POST /v1/parties

Create a party: generate its root key, register it, and return its id.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `label` | string | required | a human label carried in the registration |
| `root_alg` | string | optional | the root algorithm by its name, resolved in the root role (`slh-dsa-sha2-128s`, `ml-dsa-65`, `ml-dsa-87`); default `algs.root`. An algorithm the domain does not accept is sent as given and the ledger answers `E_ALGORITHM` |
| response `party_id` | string | | the new party's id |

Status: `200`; `400` for a missing or malformed field; `502` when the sequencer cannot be reached;
`503` when the participant has stopped after a divergence; `500` on a local error.

### POST /v1/parties/{id}/lanes

Create lanes for a party: each is a delegation signed by the party's root key and submitted.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `kind` | string | optional | `chain` (default) or `static` |
| `count` | integer | optional | how many lanes; default 1 |
| `scope` | object | optional | what the lane may do: `templates` (list of template names, empty for any) and `max_amount` (integer, optional); default unrestricted |
| `alg` | string | optional | the lane algorithm by its name, resolved in the lane's role (`p256`, `ed25519`, `p384` for `chain`; `ml-dsa-44`, `ml-dsa-65`, `ml-dsa-87` for `static`); default from the configuration |
| `not_before` | integer | optional | first record time the lane is valid at; default now |
| `not_after` | integer | optional | last record time the lane is valid at; default now plus the lane lifetime |
| `supersedes` | string | optional | the id of a delegation this one replaces, which it revokes once ordered |
| response `lanes` | list of strings | | the new delegation ids |

Status: `200`; `400` for a malformed field or an unsupported combination; `404` for an unknown party;
`502`, `503` and `500` as for `POST /v1/parties`.

### GET /v1/parties/{id}/lanes

The party's lanes as the participant sees them.

| Part | Type | Meaning |
|---|---|---|
| `root_signatures` | integer | root signatures this participant has made for the party |
| `reanchors` | integer | lanes it has replaced by a superseding delegation |
| `lanes[].id` | string | the delegation id |
| `lanes[].kind` | string | `chain` or `static` |
| `lanes[].alg` | string | the lane algorithm |
| `lanes[].status` | string | `pending` until the ledger has accepted the delegation, then `open`, `closed` or `revoked` |
| `lanes[].uses` | integer | links the ledger has consumed |
| `lanes[].in_flight` | integer | commands sent and not yet sequenced |
| `lanes[].next_index` | integer | the index the next link will use |

Status: `200`; `400` for a malformed id.

### POST /v1/parties/{id}/revoke

Revoke one of the party's delegations with a root signature.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `delegation_id` | string | required | the delegation to revoke |
| response | object | | empty |

Status: `200`; `400`; `404` for an unknown party; `502`, `503`, `500` as above.

### POST /v1/commands

Sign a command on one of the party's lanes and submit it.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `party` | string | required | the submitting party's id |
| `command_hex` | string | required | the canonical `Command`, hex |
| `co_authorizations` | list of strings | optional | links other parties signed, each a canonical `Authorization` in hex, for a command that several parties authorize |
| `lane` | string | optional | the delegation id of the lane to use, instead of the participant's own choice |
| `submission_id` | string | optional | a submission id to use; must come with `max_sequencing_time` (this is how a multi-party command is signed over one submission) |
| `max_sequencing_time` | integer | optional | the time after which the ledger refuses the submission; must come with `submission_id` |
| response `submission_id` | string | | the id to ask `GET /v1/submissions/{id}` about |

Status: `200`; `400` for a malformed field; `404` for an unknown party or lane; `429` with
`{"error": "busy"}` when every lane is at its pipeline depth; `502`, `503`, `500` as above.

### POST /v1/authorize

Sign one link for a submission another process assembles and submits.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `party` | string | required | the party that signs |
| `signing_input` | object | required | what is signed |
| `signing_input.submission_id` | string | required | the submission's id |
| `signing_input.max_sequencing_time` | integer | required | the submission's time limit |
| `signing_input.command_hex` | string | required | the canonical `Command`, hex |
| response `authorization_hex` | string | | the canonical `Authorization`, hex |

Status: `200`; `400`; `404` for an unknown party; `429` when no lane has room; `502`, `503`, `500`.

### GET /v1/submissions/{id}

What the participant knows of one submission.

| Part | Type | Meaning |
|---|---|---|
| `status` | string | `pending` until the participant has replayed the batch that holds it, then `done` |
| `record_time` | integer | with `done`: the record time the ordering service gave it |
| `outcome` | string | with `done`: `Accepted` or a rejection code of PROTO section 6.3 |
| `height` | integer | with `done`: the batch height |
| `resubmitted_as` | string | present when the participant signed the command again on another lane after it failed on this one: the new submission's id |

Status: `200`; `400` for a malformed id.

### GET /v1/contracts

The active contracts the participant has replayed.

| Part | Type | Required | Meaning |
|---|---|---|---|
| query `template` | string | optional | only this template |
| query `party` | string | optional | only contracts this party is a signatory or observer of |
| response (a list) `id` | string | | the contract id |
| `template` | string | | the template name |
| `args_hex` | string | | the canonical arguments, hex |
| `signatories` | list of strings | | party ids |
| `observers` | list of strings | | party ids |
| `created_at` | integer | | the record time it was created at |

Status: `200`; `400` for a malformed party id.

### GET /v1/evidence/{id}

The evidence bundle for a sequenced submission: the entry, its Merkle path, the batch header and the
attestation, verifiable offline with only the ordering public key.

| Part | Type | Meaning |
|---|---|---|
| response body | `application/octet-stream` | the canonical `Evidence` |

Status: `200`; `404` with `{"error": "no evidence for that submission"}` when it is not sequenced
yet; `400` for a malformed id.

### GET /v1/health

The participant's height and the digest of its contract store.

| Part | Type | Meaning |
|---|---|---|
| `height` | integer | the last batch height it has replayed |
| `state_digest` | string | the contract-store digest after that batch, hex |
| `genesis_version` | integer | `1` or `2`: the version of the domain's genesis |
| `algorithms` | object | `root`, `chain` and `static`: the names of the accepted algorithms; `ordering`, `governance` and `seal`: the names the genesis fixes |
| `retirements` | array | one `{ "alg", "at", "retired" }` per algorithm with a retirement time; `retired` is true when `at` is not after the last record time this participant has applied |
| `quantum_day_effective` | boolean | whether every accepted classical algorithm is retired at that record time (true from genesis when the domain accepts none) |

Status: `200`.

### GET /v1/domains

One object per followed domain, in label order. Needs no `domain`.

| Field | Type | Meaning |
|---|---|---|
| `label` | string | the name `?domain=` accepts |
| `domain_id` | string | the domain id, which `?domain=` accepts too |
| `height` | integer | the last batch the participant has replayed |
| `state_digest` | string | the digest of that domain's contract store |

`200` with the array.

### GET /v1/links

The links the named domain records, one object per peer.

| Field | Type | Meaning |
|---|---|---|
| `peer_id` | string | the peer's domain id |
| `ordering_pk` | string | the ordering key the link records for the peer, hex |
| `inbound` | string | `any`, or `pq-only` when only post-quantum moves are accepted |
| `active` | boolean | whether the link is in force |
| `ordering_alg` | string | the name of the algorithm the peer's attestations are made under |

`200` with the array; `400` when the domain is not named and several are followed.

### GET /v1/parties/{id}/registration

The registration envelope of a party whose root key this participant holds, exactly as it was
first submitted. The keystore is shared by every domain, so it needs no `domain`.

| Field | Type | Meaning |
|---|---|---|
| `registration` | string | the canonical envelope, hex |

`200` with the field; `404` when no registration is held for the party; `400` on a bad id.

### POST /v1/registrations

Submit a registration envelope to the named domain, byte for byte. Anyone may relay a party's
registration: the root signature in it is what the ledger checks.

| Request field | Type | Required | Meaning |
|---|---|---|---|
| `registration` | string | yes | the envelope from `GET /v1/parties/{id}/registration`, hex |

| Field | Type | Meaning |
|---|---|---|
| `party_id` | string | the party the envelope registers |
| `submission_id` | string | the sequencer's receipt for it |

`200` with both; `400` when the bytes are not a registration; `502` when the sequencer cannot be
reached.

### POST /v1/reassign

Move a contract from one followed domain to another: the participant submits the `Unassign` on
the source, then the `Assign` on the target with the source's evidence. It needs no `domain`.

| Request field | Type | Required | Meaning |
|---|---|---|---|
| `contract_id` | string | yes | the contract, active on the source |
| `from` | string | yes | the source, by label or hex domain id |
| `to` | string | yes | the target |
| `party` | string | yes | the party that authorizes both submissions |

The answer is the journal entry, given once the unassign is in a batch or after
`reassign.wait_ms`. A reassignment still `Started` then is pending, and goes on. Asking again for
a move whose assign was rejected `E_UNKNOWN_PARTY` sends the assign again.

| Field | Type | Meaning |
|---|---|---|
| `local_id` | integer | the participant's number for the reassignment |
| `reassignment_id` | string or null | the id both ledgers know it by, once unassigned |
| `contract_id` | string | the contract |
| `from` | string | the source's label |
| `to` | string | the target's label |
| `party` | string | the party that started it |
| `state` | string | `Started`, `Unassigned`, `Assigned`, `Refused`, `Reclaimed` or `Failed` |
| `code` | string or null | the last rejection code, while the move is not complete |
| `states` | array | the states it has been through, in order |

`200` with the entry; `404` when the contract is not active on the source or the party is not
held here; `400` on a bad id, an unknown domain or a lane kind that cannot sign the command;
`500` when the journal cannot be written. A busy lane or an unreachable sequencer is not an
error here: the entry is journaled and its submission is sent later.

### POST /v1/reclaim

Reclaim, on its source, a reassignment the target refused. The participant never does this
unasked. It needs no `domain`.

| Request field | Type | Required | Meaning |
|---|---|---|---|
| `reassignment_id` | string | yes | from a journal entry in state `Refused` |
| `party` | string | yes | the party that authorizes the reclaim |

`200` with the journal entry, once the reclaim is in a batch or after `reassign.wait_ms`; `400`
on a bad id; `404` for a reassignment this participant did not start, or a party it does not
hold; `409` when it is not `Refused`; `500` when the journal cannot be written.

### GET /v1/reassignments

What the named domain's ledger holds about reassignments, and this participant's own journal
entries that leave it or arrive at it.

| Field | Type | Meaning |
|---|---|---|
| `outbound` | array | contracts that have left: `reassignment_id` and `contract_id` |
| `inbound` | array | what this domain decided: `reassignment_id` and `decision`, `Assigned` or `Refused` |
| `journal` | array | journal entries, as `POST /v1/reassign` answers them |

`200` with the object; `400` when the domain is not named and several are followed.

### GET /debug/held

The submissions the participant signed and was told not to send. Served only when the participant
was started with `HW_DEBUG_DROP=<lane id or *>:<index>` (scenario S7 sets it). Without it the route
answers `404` with an empty body.

| Part | Type | Meaning |
|---|---|---|
| response (a list) | list of strings | each held envelope's canonical bytes, hex |

Status: `200` with the switch, `404` without.

## Adversary control API

A simulated quantum adversary, for scenarios S11 and S12: it observes public keys, waits `tau`, reads
the escrow of single-use private keys, and then forges or front-runs. It holds no participant keys
and reads them only from the escrow file. All forging routes take a `tau_ms` that, when absent,
defaults to the configured `adversary.tau_ms`.

### GET /v1/health

| Part | Type | Meaning |
|---|---|---|
| `ok` | boolean | always true |
| `height` | integer | the height of the last batch the follower saw |

Status: `200`.

### GET /v1/observed

What the adversary has seen.

| Part | Type | Meaning |
|---|---|---|
| `total` | integer | observations in all |
| `batch` | integer | seen in published batches |
| `tap` | integer | seen passing through the forwarding tap |
| `queue` | integer | seen in the sequencer's debug queue |
| `keys_seen_early` | integer | keys seen on the tap or the queue before any batch published them |

Status: `200`.

### POST /v1/forge/reuse

Wait `tau`, read the private key for an observed public key, and submit a new command signed with it.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `pk_hex` | string | required | the observed public key, hex |
| `party` | string | required | the victim party's id |
| `command_hex` | string | required | the canonical `Command` to forge |
| `submission_id` | string | optional | default: random |
| `max_sequencing_time` | integer | optional | default: now plus `submit.max_sequencing_ms` |
| `tau_ms` | integer | optional | how long to wait before reading the escrow |
| response `envelope_hex` | string | | the forged envelope |
| response `submitted` | boolean | | true |

Status: `200`; `400` for a malformed field; `404` when the key was not observed or the escrow does
not hold it; `502` when the sequencer refused or could not be reached.

### POST /v1/forge/backdated

As `/v1/forge/reuse`, claiming a link index and a time limit of the caller's choosing.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `pk_hex`, `party`, `command_hex`, `submission_id`, `tau_ms` | | | as for `/v1/forge/reuse` |
| `claimed_index` | integer | required | the index to claim in the forged link |
| `max_sequencing_time` | integer | required | the time limit to claim |
| response | | | as for `/v1/forge/reuse` |

Status: as for `/v1/forge/reuse`.

### POST /v1/forge/delegation

Submit a delegation for the victim party signed only with the recovered classical key, not the root.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `pk_hex`, `party`, `tau_ms` | | | as for `/v1/forge/reuse` |
| response | | | `envelope_hex` and `submitted`, as for `/v1/forge/reuse` |

Status: as for `/v1/forge/reuse`.

### POST /v1/forge/evidence

Build a forged evidence bundle from a genuine one and a recovered key.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `pk_hex`, `party`, `command_hex`, `tau_ms` | | | as for `/v1/forge/reuse` |
| `evidence_hex` | string | required | a genuine canonical `Evidence`, hex |
| response `evidence_hex` | string | | the forged bundle, hex (nothing is submitted) |

Status: `200`; `400`; `404` as for `/v1/forge/reuse`.

### POST /v1/front-run

Watch the sequencer's debug queue for a transfer, wait `tau`, read the key, and insert a competing
transfer ahead of it. Needs the sequencer to run with `HW_DEBUG_QUEUE=1`.

| Part | Type | Required | Meaning |
|---|---|---|---|
| `contract_id` | string | required | the `Iou` to transfer |
| `new_owner` | string | required | the party to transfer it to |
| `submission_id` | string | optional | default: random |
| `tau_ms` | integer | optional | how long to wait before reading the escrow |
| response `envelope_hex` | string | | the inserted envelope |
| response `honest_submission_id` | string | | the id of the honest submission it jumped |
| response `observed_at` | integer | | when the honest submission was first seen |
| response `inserted_at` | integer | | when the forgery was inserted |

Status: `200`; `400`; `404` when the front-run could not be completed; `503` when the debug queue is
not available.

## Adversary forwarding tap

A forwarding proxy in front of the sequencer, on its own port. A scenario points a participant's
sequencer URL at it so that the adversary sees every submit body (sealed or plain) on its way. It
declares no routes of its own: every request is forwarded.

### GET /{path}

Forwarded to the same path and query on the sequencer; the sequencer's status, content type and
body come back unchanged. A transport failure is `502`.

### POST /{path}

Forwarded likewise, with the request body and `Content-Type`. When the path is `/v1/submit` the body
is recorded first (with whether it was sealed) and fed to the adversary's observations. Any other
method is answered `405`.
