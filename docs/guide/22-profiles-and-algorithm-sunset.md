# Profiles and the algorithm sunset

This page covers what a domain accepts and how it stops accepting one classical algorithm without stopping the rest: the algorithm table and the named **profile** choices of `PROTO §3`, the retirement time and the **algorithm sunset** of `PROTO §9`, the genesis that fixes a domain's algorithms (`PROTO §12`), and what an algorithm set means across a link (`PROTO §16`).

## What a domain accepts

A domain's genesis states one set of algorithms for each role: the party root, the `Chain` lane, the `Static` lane, the ordering key, the governance keys and the sealing set. A version-1 genesis fixes the sets of the first three builds; a version-2 genesis lists them. A registration, a delegation or a sealed submission that uses an algorithm the genesis does not list is `E_ALGORITHM`, and the rejection changes no state. The check comes after the record decodes and after `E_WRONG_DOMAIN`, and before the signature check, so a rejected record never reaches its signature (`PROTO §6.3`).

A profile is a named choice of one row per role. It is a convenience of configuration (`algs.profile`) and does not appear on the ledger: what a domain accepts is its genesis and its quantum-day records.

| Profile | Root | Chain lane | Static lane | Ordering and governance | Sealing |
|---|---|---|---|---|---|
| `default` | `slh-dsa-sha2-128s` | `p256` | `ml-dsa-44` | `ml-dsa-65` | `x25519+ml-kem-768` |
| `cnsa` | `ml-dsa-87` | `p384` | `ml-dsa-87` | `ml-dsa-87` | `p384+ml-kem-1024` |

The `cnsa` profile follows the CNSA suites' signature and key-establishment choices. It does not change `H`, which stays SHA3-256 with 32-byte outputs under every profile (`PROTO §13`).

## Retirement times

A domain keeps, for each classical algorithm it accepts, at most one **retirement time**. An algorithm is retired at record time `t` when its time is set and is not after `t`. An accepted quantum-day record sets the time of every algorithm it names, replacing a time that is still pending, so a date can move in either direction until it takes effect and is permanent after (`PROTO §9`).

A record that names some of the domain's classical algorithms and not others is an algorithm sunset: the named algorithms stop and the rest continue. The quantum day is effective when every classical algorithm the domain accepts is retired. On a version-1 genesis those are `p256` and `ed25519`, so a record that names both means what it meant before profiles existed.

From an algorithm's retirement, rule 11 of `PROTO §6.1` rejects every authorization on a lane of that algorithm, and `PROTO §4.2` rejects every new delegation of it, both with `E_QUANTUM_DAY`. A lane of an algorithm that is not retired is unaffected.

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

## Across a link

A link records the algorithm its peer's ordering key attests with, so a domain verifies a peer's evidence under the peer's own algorithm (`PROTO §14.2`). The protocol's section 16 decides whether an assign is allowed after a quantum day by the lane algorithms of the records that authorized it; a target that has retired an algorithm does not look at which classical algorithm authorized an unassignment on the source, and the limitations page says so.
