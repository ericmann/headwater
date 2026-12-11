# Profiles and the algorithm sunset

This page covers what a domain accepts and how it stops accepting one classical algorithm without stopping the rest: the algorithm table and the named **profile** choices of `PROTO §3`, the retirement time and the **algorithm sunset** of `PROTO §9`, the genesis that fixes a domain's algorithms (`PROTO §12`), and what an algorithm set means across a link (`PROTO §14.2`, `PROTO §16`).

## What a domain accepts

A domain's genesis states which algorithms the domain accepts for each role. There are lists for the party root, the `Chain` lane and the `Static` lane, and one algorithm each for the ordering key, the governance keys and sealing. The sixteen rows and their identifiers are in `03-cryptography.md`.

A profile is a named choice of one row per role. It is configuration (`algs.profile`) and does not appear on the ledger: what a domain accepts is decided by its genesis and by its quantum-day records. A key set explicitly (`algs.root`, `algs.lane`, `algs.static_lane`, `algs.ordering`, `algs.governance`, `algs.seal`, `genesis.version`, `genesis.root_algs`, `genesis.chain_algs`, `genesis.static_algs`) wins over the profile.

| Profile | Root | Chain lane | Static lane | Ordering and governance | Sealing |
|---|---|---|---|---|---|
| `default` | `slh-dsa-sha2-128s` | `p256` | `ml-dsa-44` | `ml-dsa-65` | `x25519+ml-kem-768` |
| `cnsa` | `ml-dsa-87` | `p384` | `ml-dsa-87` | `ml-dsa-87` | `p384+ml-kem-1024` |

The `cnsa` profile follows the CNSA suites' signature and key-establishment choices. It does not change `H`, which stays SHA3-256 with 32-byte outputs under every profile (`PROTO §13`).

## The two genesis versions

A domain has one genesis, of one of two versions (`PROTO §12`). The code reads both through one view, `DomainParams` (`crates/hw-types/src/genesis.rs`): the ordering, governance and sealing algorithms and keys, the three accepted lists, the threshold and the creation time.

| | Version 1 | Version 2 |
|---|---|---|
| Record | `Genesis` | `Genesis2` |
| Domain id | `H("hw/domain/v1", canonical Genesis)` | `H("hw/domain/v2", canonical Genesis2)` |
| Roots accepted | `slh-dsa-sha2-128s`, `ml-dsa-65` | `root_algs`, not empty |
| `Chain` lanes accepted | `p256`, `ed25519` | `chain_algs`, may be empty |
| `Static` lanes accepted | `ml-dsa-44` | `static_algs`, not empty |
| Ordering and governance | `ml-dsa-65` | `ordering_alg`, `governance_alg` |
| Sealing | `x25519+ml-kem-768` | `seal_alg` |
| Route | `GET /v1/genesis` | `GET /v1/genesis2` |
| File name | `genesis.bin` | `genesis2.bin` |

The canonical bytes of a genesis do not carry its version, so a version-1 genesis keeps the bytes it always had. `GET /v1/genesis` answers `404` on a version-2 domain and `GET /v1/genesis2` answers `404` on a version-1 domain; a client asks `GET /v1/genesis2` first and falls back to `GET /v1/genesis`. The ordering service writes the file that matches its version and refuses a data directory that holds both. The three lists of a `Genesis2` are in ascending identifier order with no duplicate, and a list that is not never decodes.

A participant does not assume a domain's algorithms from its own configuration. It reads the genesis and signs, verifies and seals by that. Its `algs.*` keys only choose among what the domain accepts, and a choice the domain does not accept is sent as configured, so that the ledger answers it.

## `E_ALGORITHM`

A registration whose root algorithm, or a delegation whose lane algorithm, the domain does not accept is rejected with `E_ALGORITHM`, and the rejection changes no state (`PROTO §4.1`, `PROTO §4.2`). The code makes the check before it verifies any signature. The ordering of the checks, with the test that pins each:

| Record | `E_ALGORITHM` comes | Test |
|---|---|---|
| Registration | before `E_BAD_ROOT_SIGNATURE` | `d13_registration_algorithm_before_bad_root_signature` |
| Registration | before `E_DUPLICATE` | `d13_registration_algorithm_before_duplicate` |
| Delegation | after `E_UNKNOWN_PARTY` | `d13_delegation_unknown_party_before_algorithm` |
| Delegation | after `E_WRONG_DOMAIN` | `d13_delegation_wrong_domain_before_algorithm` |
| Delegation | before `E_BAD_ROOT_SIGNATURE` | `d13_delegation_algorithm_before_bad_root_signature` |

These tests are in `crates/hw-ledger/tests/algorithm.rs`. A registration label longer than 64 bytes is `E_MALFORMED` before any of this.

Sealed submissions have their own refusal. The ordering service accepts only the sealed form of its own genesis version, a `Sealed` on version 1 and a `Sealed2` naming the genesis `seal_alg` on version 2, and refuses the other before ordering with `E_ALGORITHM`. No entry is added to any batch.

## Retirement times

A domain keeps, for each classical algorithm it accepts, at most one **retirement time**. An algorithm is retired at record time `t` when its time is set and is not after `t`. An accepted quantum-day record sets the time of every algorithm it names, replacing a time that is still pending, so a date can move in either direction until it takes effect and is permanent after (`PROTO §9`).

On a version-2 genesis a record is accepted when its governance approvals meet the threshold (`E_GOVERNANCE`), `affected` is not empty, has no duplicate and names only classical algorithms the domain accepts (`E_BAD_ARGS`), the effective time gives the minimum notice (`E_GOVERNANCE`) and no named algorithm is already retired (`E_DUPLICATE`). A record is accepted or rejected whole.

A record that names some of the domain's classical algorithms and not others is an algorithm sunset: the named algorithms stop and the rest continue. The quantum day is effective when every classical algorithm the domain accepts is retired. A version-2 genesis with an empty `chain_algs` accepts no classical algorithm, so its quantum day is effective from genesis and every quantum-day record on it is `E_BAD_ARGS`.

A version-1 genesis accepts `p256` and `ed25519`. This build keeps its quantum-day checks as they were: a record on it names both, and one that names only one of them is `E_MALFORMED`. A sunset therefore needs a version-2 genesis.

From an algorithm's retirement, rule 11 of `PROTO §6.1` rejects every authorization on a lane of that algorithm, and `PROTO §4.2` rejects every new delegation of it, both with `E_QUANTUM_DAY`. A lane of an algorithm that is not retired is unaffected, and the contract store does not change.

`hw quantum-day schedule` and `hw governance quantum-day` name the algorithms with `--algs`; by default they name every classical algorithm the domain accepts.

<!-- flow: algorithm-sunset -->

```mermaid
sequenceDiagram
    participant G as Governance member
    participant O as Operator
    participant S as Sequencer
    participant A as Party A
    G->>O: approvals over affected = [p256] at time T
    O->>S: POST /v1/submit
    Note over S: sequenced, accepted, p256 pending at T, p384 untouched
    Note over S: record time passes T
    A->>S: POST /v1/submit (authorized on a p256 lane)
    Note over S: sequenced, rejected with E_QUANTUM_DAY
    A->>S: POST /v1/submit (authorized on a p384 lane)
    Note over S: sequenced, accepted
```

Scenario S25 is this diagram: `S25-E2` is the pair of submissions after the date, and `S25-E5` is the day becoming effective once the other algorithm is retired too.

## An assign after a sunset

`PROTO §6.1` exempts the authorizations of an `Assign` from rule 11, and `PROTO §15.2` step 6 names a `PqOnly` link and an effective quantum day. This build reads step 6 as also firing when any authorization of the `Assign` submission is on a lane whose algorithm is retired on the target at that record time. The target then records `Refused` and answers `E_QUANTUM_DAY`, and the owner reclaims the contract (`18-reassignment.md`). This is the build's reading, not a sentence of the protocol. An `Assign` on a lane of an algorithm that is still in service is accepted. The tests are `rule_15_2_06_assign_on_a_retired_lane_is_refused_and_reclaimable` and `rule_15_2_06_assign_on_the_surviving_lane_is_accepted`.

A sunset that leaves some classical algorithm in service is not a quantum day. A target that has retired `p256` and kept `p384` still accepts a contract that was unassigned under `p256` on a peer, unless the link is `PqOnly`: it does not look at which classical algorithm authorized the unassignment elsewhere (`PROTO §16`).

## Mixed-profile networks

Domains on different profiles link and reassign like any others. A link to a version-2 peer is a `DomainLink2`, which carries the peer's `Genesis2`; either kind of domain may link either kind of peer (`PROTO §14.2`). The link keeps the peer's ordering algorithm beside its ordering key, and the peer's evidence is verified under that algorithm.

A party registers on a domain only if that domain accepts its root algorithm, and `party_id` is the hash of the root key, so it cannot be carried to another algorithm (`PROTO §16`). A party that means to act on a `cnsa` domain needs an `ml-dsa-87` root from the start. A party with a root of another algorithm cannot register there, so a contract whose signatories or observers include it cannot be assigned there (`E_UNKNOWN_PARTY`). Scenario S26 shows this: `S26-E4` is the refused assign and the refused registration.

## The scenarios

- S22 runs the first scenario on a `cnsa` domain, with an `ml-dsa-87` root and a `p384` lane.
- S23 shows a `cnsa` domain refusing what its genesis does not name.
- S24 runs a quantum day on that domain, after which an `ml-dsa-87` `Static` lane carries on.
- S25 retires `p256` on a version-2 domain and keeps `p384` until a second record.
- S26 puts a tributary domain and a confluence on different profiles: a party has the same id on both (`S26-E1`), each links the other and lists its ordering algorithm (`S26-E2`), a contract moves from a `p256` lane to a `p384` lane (`S26-E3`), and a party whose root the confluence does not accept cannot follow its contract there (`S26-E4`).
