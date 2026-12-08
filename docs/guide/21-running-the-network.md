# Running the network

This page covers the network topology in compose: its domains, participants and links, the commands that move a contract and the files a participant keeps. It draws on `PROTO §14` to `PROTO §16` and adds no rule to them.

## Settlement across two tributary domains

A **tributary domain** belongs to one group; a **shared domain** is one that several groups link to. Parties on two tributary domains with no link between them settle on the shared one, as in S18.

<!-- flow: cross-domain-settlement -->

```mermaid
sequenceDiagram
  participant M as Party M
  participant K as Party K
  participant A as Participant a
  participant B as Participant b
  participant SC as Sequencer coop
  participant SB as Sequencer bank
  participant SM as Sequencer main
  M->>A: POST /v1/reassign (coop to main)
  A->>SC: POST /v1/submit (Unassign)
  A->>SM: POST /v1/submit (Assign)
  K->>B: POST /v1/reassign (bank to main)
  B->>SB: POST /v1/submit (Unassign)
  B->>SM: POST /v1/submit (Assign)
  K->>B: POST /v1/authorize (create Swap)
  B-->>M: the authorization of K
  M->>A: POST /v1/commands (create Swap with it)
  A->>SM: POST /v1/submit
  K->>B: POST /v1/commands (Settle)
  B->>SM: POST /v1/submit
  Note over SM: both legs change hands, or neither
```
