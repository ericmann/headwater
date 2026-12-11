# Domains and links

This page covers what a domain is, how one domain records another as a peer, and what that record means. It explains `PROTO §14`: a network as a set of domains (`PROTO §14.1`), the link record and its rules (`PROTO §14.2`) and the trust a link carries (`PROTO §14.3`).

## What a domain is

A **domain** is one genesis (`PROTO §12`), one ordering service and one record time. Its id is `H("hw/domain/v1", canonical Genesis)`, or `H("hw/domain/v2", canonical Genesis2)` for a version-2 genesis, which also lists the algorithms the domain accepts (`22-profiles-and-algorithm-sunset.md`). Everything in `PROTO §4` to `PROTO §12` is per domain: party registrations, delegations, lane state, contracts, batches and the quantum day. No rule compares a record time of one domain with a record time of another (`PROTO §7`).

Nothing in the protocol ranks domains. Two names describe who operates and joins one, and neither changes any rule:

| Kind | Meaning |
|---|---|
| **tributary domain** | A domain operated by one group for its own members, such as a cooperative or a bank group |
| **confluence** | A domain that several groups link to so that their members can transact with each other |

A confluence together with its tributary domains is a **watershed** (`PROTO §14.1`). Earlier releases of this guide called a confluence a shared domain.

A federated ledger, in this guide, is a set of independently governed domains that synchronize only through the links their operators choose. It is not federated Byzantine agreement: each domain has its own single ordering operator (`PROTO §13`), and no vote is taken across domains.

The compose network of `deploy/compose.network.yaml` has three domains. The arrows below are the links the network scenarios set up before they start (S14 sets up its own). Each arrow points from the domain that records the link to the peer it records.

```mermaid
flowchart LR
  subgraph coop["coop: tributary domain"]
    sc["Sequencer coop"]
  end
  subgraph main["main: confluence"]
    sm["Sequencer main"]
  end
  subgraph bank["bank: tributary domain"]
    sb["Sequencer bank"]
  end
  pa["Participant a"] --- sc
  pa --- sm
  pb["Participant b"] --- sb
  pb --- sm
  pc["Participant c"] --- sm
  sc -->|"links"| sm
  sm -->|"links"| sc
  sb -->|"links"| sm
  sm -->|"links"| sb
```

`coop` and `bank` hold no link for each other, so they exchange nothing directly (`PROTO §14.2`). A contract gets from one to the other by way of `main`, in two moves.

## One identity, separate lanes

A party is its root key, so `party_id` is the same on every domain. A `PartyRegistration` names no domain, and the same envelope registers the party anywhere. Any participant may relay it: `hw party registration` writes the envelope a participant holds to a file (`GET /v1/parties/{id}/registration`) and `hw register --relay <file>` submits it to the selected domain (`POST /v1/registrations`).

A `Delegation` names one domain in its `domain` field, which the root signature covers. A party therefore holds separate lanes on each domain it acts on. A delegation or a submission signed for one domain and sent to another is rejected with `E_WRONG_DOMAIN`, and a key revealed on one domain opens no commitment on another. S13 shows all of this (`C-40`, `C-41`).

## The link record

A **domain link** is a record that one domain's governance orders on its own domain, about one **peer**. It is an envelope like any other, `DomainLink`, and takes effect at its record time.

```text
DomainLink {
  domain:        [32]
  peer_genesis:  Genesis
  inbound:       enum { Any, PqOnly }
  active:        bool
  nonce:         [16]
  approvals:     list<{ member: u32, sig: bytes }>
}
peer_id = H("hw/domain/v1", canonical peer_genesis)
```

| Field | Meaning |
|---|---|
| `domain` | The domain that records the link, and the only one on which the record is accepted |
| `peer_genesis` | The peer's genesis record, in full. The peer's id is computed from it and its ordering public key is read from it |
| `inbound` | The **inbound policy**: `Any` (variant 0) or `PqOnly` (variant 1). `PqOnly` makes the assign step 6 of `PROTO §15.2` apply to this peer whether or not a quantum day is effective here |
| `active` | `true` to link the peer, `false` to unlink it |
| `nonce` | 16 bytes that distinguish this record from earlier ones for the same peer |
| `approvals` | One entry per governance member: the member's index in this domain's genesis and its signature under the domain's governance algorithm |

### A version-2 peer

A peer with a version-2 genesis is recorded with a `DomainLink2`: the same record with `peer_genesis` a `Genesis2` and `peer_id = H("hw/domain/v2", canonical peer_genesis)` (`PROTO §14.2`). It is a separate envelope, so a `DomainLink` written by an earlier release keeps its bytes. Either kind of domain may link either kind of peer (`v1_domain_links_a_v2_peer_and_v2_links_a_v1_peer`). The peer's ordering algorithm is taken from its genesis at link time (`ml-dsa-65` for a `DomainLink`), and its evidence is verified under that algorithm (`assign_verifies_evidence_attested_with_ml_dsa_87`). The tests are in `crates/hw-ledger/tests/links_v2.rs`.

### What an approval signs

```text
H("hw/domain-link/v1", domain || peer_id || u8(inbound) || u8(active) || nonce)
```

Each approval is a separate signature over that hash, with `H` and the encoding of `PROTO §1` and `PROTO §2`. The signature covers `peer_id` and not the genesis bytes themselves; because `peer_id` is the hash of `peer_genesis`, changing any field of the genesis changes what must be signed. An approval cannot be moved to another domain, another peer, another policy, from linking to unlinking, or to another nonce.

With the threshold of approvals the envelope is 15758 bytes (`C-58`).

## The five acceptance conditions

The ledger checks these in the order shown (`PROTO §14.2`). A record that fails one is rejected with that condition's code and changes nothing; a record that fails two gets the code of the earlier one. The tests are in `crates/hw-ledger/tests/links.rs`, and the same five conditions of a `DomainLink2` in `crates/hw-ledger/tests/links_v2.rs`.

| Condition | Otherwise | Test |
|---|---|---|
| 1. `domain` is this domain | `E_WRONG_DOMAIN` | `link_rule_1_wrong_domain` |
| 2. `peer_id` differs from this domain's id | `E_BAD_ARGS` | `link_rule_2_peer_is_this_domain` |
| 3. `peer_genesis.ordering_alg` is an ordering attestation row; a `DomainLink` accepts only the `ml-dsa-65` row | `E_BAD_ARGS` | `link_rule_3_peer_ordering_alg_not_ml_dsa_65`, `link2_rule_3_peer_ordering_alg_not_an_ordering_row` |
| 4. At least `governance.threshold` distinct genesis members of this domain signed validly | `E_GOVERNANCE` | `link_rule_4_below_threshold` |
| 5. `nonce` has not been used by an accepted link record for the same peer | `E_DUPLICATE` | `link_rule_5_nonce_reused` |

For condition 4 the ledger uses the threshold that the domain's genesis records. A member who signs twice counts once (`one_member_signing_twice_counts_once`), and a signature that does not verify or an index outside the genesis list is not counted. The approvals are the authority: the ledger does not care who submits the envelope. S14 shows a record one approval short of the threshold rejected, the same with the threshold met accepted, and an accepted record rejected when resubmitted (`C-42`).

## Replacement and unlinking

A domain keeps one entry per peer: `map<peer_id, { ordering_pk, inbound, active }>`, and keeps the peer's ordering algorithm beside the key (`link_state_keeps_the_peer_ordering_alg`). It is not part of `state_digest` (`link_does_not_change_state_digest`).

- An accepted record replaces any earlier record for the same peer, including its inbound policy (`accepted_link_replaces_the_earlier_record_for_the_peer`).
- The nonces of every accepted record for a peer stay used, so an old record cannot be submitted again to restore an earlier state.
- A record with `active = false` unlinks the peer and keeps its ordering key on file (`unlink_keeps_the_ordering_key`).
- Linking again is one more record with `active = true` and a fresh nonce.

What each reassignment command asks of the link (`PROTO §15`):

| Command | Runs on | Needs |
|---|---|---|
| `Unassign` | The source | An active link for the target, else `E_UNKNOWN_DOMAIN` |
| `Assign` | The target | An active link for the source, else `E_UNKNOWN_DOMAIN` |
| `Reclaim` | The source | A link record for the target, active or not, else `E_UNKNOWN_DOMAIN` |

So a refused contract can still come home after the source has unlinked the target. An unlink on the target between the unassign and the assign leaves the contract in transit until the link returns (`PROTO §15.5`, S21).

## Links point one way

A link says that this domain accepts the peer's ordering attestations. It says nothing about what the peer accepts. A reassignment from a source S to a target T needs both directions: S holds an active link for T and T holds an active link for S. Two domains with no link between them exchange nothing directly.

## Establishing a link

For two domains to move contracts both ways, each records the other, each with its own governance members.

<!-- flow: link-establishment -->

```mermaid
sequenceDiagram
  participant O as Operator
  participant CG as Coop governance
  participant SC as Sequencer coop
  participant MG as Main governance
  participant SM as Sequencer main
  O->>SM: GET /v1/genesis
  SM-->>O: the genesis of main
  O->>CG: approve a link to main
  CG-->>O: signatures up to the threshold
  O->>SC: POST /v1/submit (DomainLink)
  Note over SC: E_GOVERNANCE below the threshold
  O->>SC: GET /v1/genesis
  SC-->>O: the genesis of coop
  O->>MG: approve a link to coop
  MG-->>O: signatures up to the threshold
  O->>SM: POST /v1/submit (DomainLink)
```

`hw link --domain <d> --peer <peer>` does one direction. The peer is a genesis file, a sequencer URL or a label of the network map. The command attaches the approvals of the recording domain's members (the first `governance.threshold` of them, or those named with `--sign`), submits the record and prints its outcome. `--inbound any` or `--inbound pq-only` sets the policy, which otherwise comes from `link.inbound`; `--unlink` records the link as not active. `hw links --domain <d>` lists what a domain records, which a participant serves as `GET /v1/links`.

## What a link means

Linking a peer is a decision by this domain's governance to accept, as fact, what the peer's ordering key attests (`PROTO §14.3`). A domain does not replay a peer's history. A peer whose ordering operator is dishonest can attest an unassignment that its own rules should have rejected, and the contract that arrives will be accepted here. A participant connected to both domains can detect this by replaying the peer; the protocol does not require it.

This is the trust a link carries, and it is a stated limitation of this profile (`PROTO §13`, `C-54`). There is also no rotation of a domain's ordering key (`C-56`).
