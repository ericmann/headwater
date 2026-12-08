# Domains and links

This page covers what a domain is, how one domain records another as a peer, and what that record means. It explains `PROTO §14`: a network as a set of domains (`PROTO §14.1`), the link record and its rules (`PROTO §14.2`) and the trust a link carries (`PROTO §14.3`).

## Establishing a link

A **domain link** is recorded by one domain's governance about one **peer**. For two domains to move contracts both ways, each records the other.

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
