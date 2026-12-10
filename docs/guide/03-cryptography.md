# Cryptography

This page covers every primitive the protocol uses, the hash function `H` and its twenty-one domain-separation tags, the canonical encoding, hash commitments and the single-use key chain, and the hybrid seal in both its versions. It explains `PROTO §1` (notation and tags), `PROTO §2` (canonical encoding), `PROTO §3` (algorithms and profiles), `PROTO §4.5` (single-use keys) and `PROTO §11` (sealed submissions). Cryptography is implemented in `crates/hw-crypto/` and nowhere else; every other crate reaches a scheme through its traits and registry.

## Primitives

The protocol names a role for each scheme. The identifier is the string the code prints (`AlgId::name`); the numeric id is the 0-based row of `PROTO §3` and is what appears in encoded records.

| Id | Identifier | Role | Scheme | Standard |
|---|---|---|---|---|
| 0 | `slh-dsa-sha2-128s` | Party root (default) | SLH-DSA with SHA-2, 128-bit security, small signatures | FIPS 205 |
| 1 | `ml-dsa-65` | Party root | ML-DSA, parameter set 65 | FIPS 204 |
| 2 | `p256` | Chain lane (default) | ECDSA over P-256 with SHA-256, deterministic nonce, low-S | RFC 6979 |
| 3 | `ed25519` | Chain lane | Ed25519 | RFC 8032 |
| 4 | `ml-dsa-44` | Static lane | ML-DSA, parameter set 44 | FIPS 204 |
| 5 | `ordering-ml-dsa-65` | Ordering attestation | ML-DSA, parameter set 65 | FIPS 204 |
| 6 | `governance-ml-dsa-65` | Governance | ML-DSA, parameter set 65 | FIPS 204 |
| 7 | `x25519+ml-kem-768` | Sealed submission | Hybrid KEM, then ChaCha20-Poly1305 | RFC 7748 for X25519, FIPS 203 for ML-KEM-768, RFC 8439 for ChaCha20-Poly1305 |
| 8 | `fn-dsa-512` | Baseline only | Falcon-512 | draft FN-DSA |
| 9 | `ml-dsa-87` | Party root | ML-DSA, parameter set 87 | FIPS 204 |
| 10 | `p384` | Chain lane | ECDSA over P-384 with SHA-384, deterministic nonce, low-S | RFC 6979 |
| 11 | `ml-dsa-65` | Static lane | ML-DSA, parameter set 65 | FIPS 204 |
| 12 | `ml-dsa-87` | Static lane | ML-DSA, parameter set 87 | FIPS 204 |
| 13 | `ordering-ml-dsa-87` | Ordering attestation | ML-DSA, parameter set 87 | FIPS 204 |
| 14 | `governance-ml-dsa-87` | Governance | ML-DSA, parameter set 87 | FIPS 204 |
| 15 | `p384+ml-kem-1024` | Sealed submission | Hybrid KEM, then AES-256-GCM | FIPS 186-5 and SP 800-56A for ECDH over P-384, FIPS 203 for ML-KEM-1024, SP 800-38D for AES-GCM |

The hash function is SHA3-256, defined by FIPS 202. "Classical" means `p256`, `ed25519` and `p384`; "post-quantum" means everything else in the table (`PROTO §3`). A new row takes the next unused index for its role and no existing index changes, so a name shared by several roles (`ml-dsa-65`, `ml-dsa-87`) is read in the role of the field that holds it.

Where each is used and why it has that role:

- `slh-dsa-sha2-128s` is the default party root. A root signs rarely (registration, delegation, revocation), so a large, slow signature costs little, and its security rests on the hash function alone. Its public key is 32 bytes, which keeps `party_id` and registrations small.
- `ml-dsa-65` as a party root is the faster alternative with a larger public key. As the ordering attestation key it signs one batch header per batch, so its cost is shared by every entry of the batch. As a governance key each member signs a quantum-day approval with its own key.
- `p256`, `ed25519` and `p384` sign on a chain lane. A signature is small and fast, and each key is used once and then replaced, so the long-term exposure of a classical key is one commitment interval. An ECDSA signature is deterministic (RFC 6979, with SHA-256 for `p256` and SHA-384 for `p384`) and is rejected unless it is in low-S form, so a signature has one valid encoding.
- `ml-dsa-44` signs on a static lane, which is what a party uses after the quantum day (`PROTO §9`). The key is delegated once and reused inside its window, so a post-quantum public key is paid for once per lane.
- `x25519+ml-kem-768` with ChaCha20-Poly1305 seals a submission to the ordering service. Combining two key exchanges means the seal holds if either one holds.
- `ml-dsa-87` is the party root, the `Static` lane, the ordering key and the governance key of the `cnsa` profile, and `ml-dsa-65` is also accepted as a `Static` lane where a genesis lists it.
- `p384+ml-kem-1024` with AES-256-GCM seals a submission on a domain whose genesis names it.
- `fn-dsa-512` appears only in benchmarks, as a size and speed baseline. It is never on the ledger.

Signatures sign the 32-byte output of `H`, never a raw message (`PROTO §1`).

### Profiles

A profile is a named choice of one row per role (`PROTO §3`). It is a convenience of configuration (`algs.profile`) and does not appear on the ledger: what a domain accepts is decided by its genesis and its quantum-day records (`22-profiles-and-algorithm-sunset.md`).

| Profile | Root | Chain lane | Static lane | Ordering and governance | Sealing |
|---|---|---|---|---|---|
| `default` | `slh-dsa-sha2-128s` | `p256` | `ml-dsa-44` | `ml-dsa-65` | `x25519+ml-kem-768` |
| `cnsa` | `ml-dsa-87` | `p384` | `ml-dsa-87` | `ml-dsa-87` | `p384+ml-kem-1024` |

The `cnsa` profile follows the CNSA suites' signature and key-establishment choices. `H` stays SHA3-256 with 32-byte outputs under every profile, so identifiers and commitments do not reach the hash strength the CNSA suites name (`PROTO §13`).

### Sizes

The sizes below are what `hw_crypto` reports: `crates/hw-crypto/tests/sizes.rs` generates a key pair and a signature with each scheme and asserts these numbers, and the guide test asserts that this table equals them. For the hybrid seal the last column is the ML-KEM ciphertext.

| identifier | public key bytes | signature bytes |
|---|---|---|
| `slh-dsa-sha2-128s` | 32 | 7856 |
| `ml-dsa-65` | 1952 | 3309 |
| `p256` | 33 | 64 |
| `ed25519` | 32 | 64 |
| `ml-dsa-44` | 1312 | 2420 |
| `x25519+ml-kem-768` | 1184 | 1088 |
| `fn-dsa-512` | 897 | 666 |

The `x25519+ml-kem-768` row gives the ML-KEM public key and the ML-KEM ciphertext, not a signature. The `p256` public key is the 33-byte compressed point.

### Sizes of the rows added for the `cnsa` profile

These are the sizes of `AlgId`, which the tests of `crates/hw-crypto/tests/` check against each scheme. A `p384` public key is the 49-byte compressed point.

| identifier | role | public key bytes | signature bytes |
|---|---|---|---|
| `ml-dsa-87` | Party root, `Static` lane, ordering, governance | 2592 | 4627 |
| `p384` | `Chain` lane | 49 | 96 |
| `ml-dsa-65` | `Static` lane | 1952 | 3309 |

For `p384+ml-kem-1024` the classical public key and the classical ephemeral value are 49 bytes each, the ML-KEM public key is 1568 bytes and the ML-KEM ciphertext is 1568 bytes.

## Constant-time behavior

What each implementation added for the `cnsa` profile says about timing, from the crate decision in `docs/spikes/P0-crypto-crates-0.4.md`:

| Implementation | What the crate says |
|---|---|
| `p384` 0.14.0 (ECDSA and ECDH over P-384) | README: "operations are performed in constant time (using the `subtle` crate and constant-time formulas). However, it has not been thoroughly assessed to ensure that generated assembly is constant time on common CPU architectures." The generic `ecdsa` 0.17.0 README adds: "It's possible timing variability can exist in concrete curve implementations", and "has never been independently audited for security". |
| `aes-gcm` 0.11.1 (AES-256-GCM) | README: "All implementations contained in the crate are designed to execute in constant time, either by relying on hardware intrinsics (i.e. AES-NI and CLMUL on x86/x86_64), or using a portable implementation which is only constant time on processors which implement constant-time multiplication." It cites one security audit by NCC Group with no significant findings (an audit of the crate at an earlier version; not repeated for 0.11.1). |
| `ml-dsa` 0.1.2 (ML-DSA-87) | The crate's README and `lib.rs` make no constant-time statement. Recorded as: no documented constant-time behavior. |
| `ml-kem` 0.3.4 (ML-KEM-1024) | The crate's README and `lib.rs` make no constant-time statement. Recorded as: no documented constant-time behavior. |

The `p256` implementation is generated from the same code as `p384` and its README carries the same sentence. This build adds no side-channel analysis of its own.

## The hash function and its tags

`H(tag, data)` is `SHA3-256( u32(len(tag)) || tag || data )`, where `tag` is an ASCII **domain-separation tag** (`PROTO §1`). The length prefix means no tag can be a prefix of another's input, and two uses of the hash with different tags can never produce the same preimage. The output is 32 bytes. These are all the tags:

| Tag | Used for |
|---|---|
| `hw/domain/v1` | The domain identifier: the hash of the canonical genesis (`PROTO §12`) |
| `hw/party-id/v1` | The party identifier: the hash of the root algorithm id and the root public key (`PROTO §4.1`) |
| `hw/commit/v1` | The commitment to a single-use public key (`PROTO §4.5`) |
| `hw/lane-key/v1` | Deriving single-use private keys from a lane seed (`PROTO §4.5`) |
| `hw/party-reg/v1` | The party registration signing input (`PROTO §4.1`) |
| `hw/delegation/v1` | The delegation signing input and the delegation id (`PROTO §4.2`) |
| `hw/revocation/v1` | The revocation signing input (`PROTO §4.3`) |
| `hw/command/v1` | The command hash (`PROTO §5`) |
| `hw/tx/v1` | The authorization signing input (`PROTO §5`) |
| `hw/contract-id/v1` | The contract identifier (`PROTO §10`) |
| `hw/leaf/v1` | A leaf of the batch Merkle tree (`PROTO §8`) |
| `hw/node/v1` | An inner node of the batch Merkle tree (`PROTO §8`) |
| `hw/batch/v1` | The batch attestation signing input and the previous-header link (`PROTO §8`) |
| `hw/quantum-day/v1` | The quantum-day approval signing input (`PROTO §9`) |
| `hw/seal/v1` | Deriving the key of a sealed submission (`PROTO §11`) |
| `hw/state/v1` | The contract-store digest (`PROTO §10`) |
| `hw/domain-link/v1` | The domain-link approval signing input (section 14 of the protocol) |
| `hw/contract/v1` | The contract digest a reassignment carries (section 15 of the protocol) |
| `hw/reassign-id/v1` | The reassignment identifier (section 15 of the protocol) |
| `hw/domain/v2` | The domain identifier of a version-2 genesis (`PROTO §12`) |
| `hw/seal/v2` | Deriving the key of a version-2 sealed submission (`PROTO §11`) |

The constants are in `crates/hw-types/src/tags.rs`; the hash is `hw_crypto::hash::h`.

## Canonical encoding

Everything that is hashed or signed is encoded by `hw_types::canon`, and by nothing else (`PROTO §2`). The **canonical encoding** is defined by these rules:

1. A struct is its fields in the order `docs/protocol.md` lists them, with no field names.
2. Integers are fixed-width and big-endian: a `u8` is one byte, a `u32` four, a `u64` eight.
3. A byte string or a UTF-8 string is `u32(len)` followed by the bytes.
4. A list is `u32(count)` followed by its items.
5. An enum is `u8(variant index)` followed by the fields of the variant. Variant indexes are the order listed in the protocol, starting at 0.
6. An optional value is `u8(0)` for none, or `u8(1)` followed by the value.
7. A fixed-size array is written raw, with no length.
8. Decoding rejects trailing bytes, an unknown variant index, a length that runs past the input, and any length above `limits.max_record_bytes`.

JSON appears only at the HTTP and CLI boundary, for humans. A JSON rendering is never hashed or signed.

### Worked example: a `Scope`

The `Scope` of `PROTO §4.2` has two fields: `templates`, a list of strings, and `max_amount`, an optional `u64`. This example gives its inputs and the bytes `hw_types::canon` produces.

```example canon
templates = Iou,Treasury
max_amount = 1000
canonical = 0000000200000003496f750000000854726561737572790100000000000003e8
```

Field by field:

- `00000002` is the list count, `u32(2)`, for `templates`.
- `00000003 496f75` is the first item: the length `u32(3)` and the bytes of `Iou`.
- `00000008 5472656173757279` is the second item: the length `u32(8)` and the bytes of `Treasury`.
- `01` is the optional tag for `max_amount`: present.
- `00000000000003e8` is the value, `u64(1000)`.

The total is 4 + 7 + 12 + 1 + 8 = 32 bytes. There are no field names and no separators; a reader that does not know the order of the fields cannot parse it, which is why the order in `docs/protocol.md` is normative.

## Hash commitments and the single-use key chain

A **commitment** to a public key is `c = H("hw/commit/v1", u8(alg) || pk)` (`PROTO §4.5`). It reveals nothing useful about `pk` to someone who cannot invert the hash, so a commitment can sit on the ledger for as long as it likes without exposing a key that a quantum computer could attack.

A `Chain` lane (`PROTO §4.2`) is built on that. The delegation carries only `c_1`, the commitment to the first key. The holder keeps a 32-byte **lane seed** and derives every **single-use key** from it:

```text
sk_i = to_scalar( H("hw/lane-key/v1", seed || u64(i) || u32(counter)) )   // i starts at 1
pk_i = public key of sk_i, compressed
c_i  = H("hw/commit/v1", u8(alg) || pk_i)
```

`counter` starts at 0 and increments until the output is a valid non-zero scalar for the curve. For `p384` the hash is expanded to 48 bytes, `H(tag, seed || u64(i) || u32(counter) || u8(0))` followed by the first 16 bytes of `H(tag, seed || u64(i) || u32(counter) || u8(1))`, before that test. For `ed25519` the 32 bytes are the seed of the signing key and `counter` stays 0. The seed never leaves the participant's keystore. The derivation is `hw_crypto::lane_key::derive_lane_key` and the commitment is `hw_crypto::lane_key::commit`.

Every submission on the lane reveals one public key and commits to the next (`PROTO §5`). The authorization carries `pk_i` and `c_next`, which is `c_{i+1}`, and its signature covers `c_next`, so the next link is bound to this transaction. The validator checks that the hash of the revealed key equals the lane's `open_commit`, verifies the signature, and then replaces `open_commit` with `c_next` (`PROTO §6.1`, rules 5 to 7). A key is therefore secret until the moment it is used and is useless to an attacker afterwards, because the lane no longer opens to its commitment.

### Worked example: three links

This example gives a lane seed and the first three keys and commitments for `p256`. The test recomputes every line from `alg` and `seed`. The seed is the 32 bytes `00` to `1f`.

```example key-chain
alg = p256
seed = 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f
pk_1 = 03fea397aa02f1f5b775d1f4fe4311bbaadeedfeeb2bebb1c320de78322a3e4772
c_1 = 46daf107a0fe223fb2e816348de3c03aa140bb87d0d8783e937bf6dfd8d5beea
pk_2 = 0376f38229639660cee5c42ab76a0aba18cc21be476d55d52466e1fba75e2380ad
c_2 = 6f5c9f5ef7c635e0d51af1fc6cb47654cee3578e7a213797e885042343fa2b85
pk_3 = 028004fbff49ded14cf248138359091d2d3f6bf0b762f4c3d17cdc351b3c23df36
c_3 = 286d9174d86e543f5e5bd96a715d071db82dccc43f6725010815482dbfd1fd53
```

The delegation carries `c_1`. The first submission reveals `pk_1` and commits to `c_2`; the second reveals `pk_2` and commits to `c_3`; the third reveals `pk_3` and commits to `c_4`, which is derived the same way and is not printed. The flow below shows which key is revealed and which commitment is opened and set each time.

<!-- flow: key-chain-three-submissions -->

```mermaid
sequenceDiagram
    participant P as Participant a
    participant S as Sequencer
    Note over S: lane Open, open_commit = c_1, uses = 0
    P->>S: POST /v1/submit (reveal pk_1, sign, c_next = c_2)
    Note over S: H(commit, alg, pk_1) = c_1 opens, signature verifies
    Note over S: open_commit = c_2, uses = 1
    P->>S: POST /v1/submit (reveal pk_2, sign, c_next = c_3)
    Note over S: H(commit, alg, pk_2) = c_2 opens, signature verifies
    Note over S: open_commit = c_3, uses = 2
    P->>S: POST /v1/submit (reveal pk_3, sign, c_next = c_4)
    Note over S: H(commit, alg, pk_3) = c_3 opens, signature verifies
    Note over S: open_commit = c_4, uses = 3
```

If a revealed key does not match `open_commit`, the submission is rejected with `E_COMMITMENT_MISMATCH` and the lane does not change. If it matches but the signature fails, the lane becomes `Closed` and the rejection is `E_BAD_SIGNATURE` (`PROTO §6.1`, rule 6).

## The hybrid seal

The seal has two versions. A domain with a version-1 genesis takes the first and a domain with a version-2 genesis takes the second.

### Version 1

A participant may seal an envelope to the ordering service so that a network observer never sees a revealed key before it is ordered (`PROTO §11`). A **sealed submission** is encoded as `Sealed`, in this order, by the canonical encoding:

| Field | Type | Bytes |
|---|---|---|
| `x25519_ephemeral` | fixed array | 32 |
| `mlkem_ct` | fixed array | 1088 |
| `nonce` | fixed array | 12 |
| `ciphertext` | byte string | 4 + the length of the ciphertext |

The first three fields are raw because they are fixed arrays; the ciphertext carries a `u32` length. The key is

```text
key = H("hw/seal/v1", x25519_shared || mlkem_shared || x25519_ephemeral || mlkem_ct)
```

where `x25519_shared` is the X25519 shared secret (RFC 7748) of the ephemeral key and the service's `seal_x25519_pk`, and `mlkem_shared` is the ML-KEM-768 shared secret (FIPS 203) encapsulated to `seal_mlkem_pk`. The ciphertext is ChaCha20-Poly1305 (RFC 8439) over the canonical envelope with empty associated data. Both public keys are published in genesis (`PROTO §12`). Hashing both shared secrets together with both public values means an attacker has to break both exchanges to learn the key.

### Version 2

A domain whose genesis names a `seal_alg` takes a `Sealed2` (`PROTO §11`):

| Field | Type | Bytes |
|---|---|---|
| `alg` | `u8` | 1, the row of the sealing set |
| `classical_ephemeral` | byte string | 4 + 49 for `p384+ml-kem-1024`, 4 + 32 for `x25519+ml-kem-768` |
| `kem_ct` | byte string | 4 + 1568 for `p384+ml-kem-1024`, 4 + 1088 for `x25519+ml-kem-768` |
| `nonce` | fixed array | 12 |
| `ciphertext` | byte string | 4 + the length of the ciphertext |

The key is

```text
key = H("hw/seal/v2", u8(alg) || classical_shared || kem_shared || classical_ephemeral || kem_ct)
```

For `p384+ml-kem-1024`, `classical_ephemeral` is a compressed P-384 point, `classical_shared` is the 48-byte x-coordinate of the ECDH result, and the ciphertext is AES-256-GCM over the canonical envelope with empty associated data. A `Sealed2` for `x25519+ml-kem-768` uses ChaCha20-Poly1305 with the version-2 key derivation. The nonce is random under a key that is fresh for each submission.

A `Sealed` is posted to `POST /v1/submit` with content type `application/x-hw-sealed`, a `Sealed2` with `application/x-hw-sealed2`. The ordering service accepts only the form of its own genesis version, and only a `Sealed2` whose `alg` is the genesis `seal_alg`; anything else is refused before ordering with `E_ALGORITHM`.

### What the seal does not do

The seal protects against outside observers only. The ordering service decrypts the envelope before it orders it, so it sees every revealed key first. That gap is deliberate and is shown by scenario S12.
