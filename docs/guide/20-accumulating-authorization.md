# Accumulating authorization

This page covers how several parties authorize one action over time, each in a transaction of their own, what a lapsed proposal can still do and what such a round costs. It explains the `Treasury` and `Proposal` templates of `PROTO §10`.

## A round

In **accumulating authorization** a contract collects one authorization per transaction until it has enough: no signature is combined and nobody has to be online with anybody else.

<!-- flow: accumulating-authorization-round -->

```mermaid
sequenceDiagram
  participant M as Treasury member
  participant A as Participant a
  participant B as Participant b
  participant S as Sequencer
  M->>A: POST /v1/commands (Propose)
  A->>S: POST /v1/submit
  M->>A: POST /v1/commands (Approve)
  A->>S: POST /v1/submit
  M->>B: POST /v1/commands (Approve)
  B->>S: POST /v1/submit
  M->>B: POST /v1/commands (Execute)
  B->>S: POST /v1/submit
  Note over S: the action runs on the last submission
```
