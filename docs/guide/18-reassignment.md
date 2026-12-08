# Reassignment

This page covers how a contract moves from one domain to another, how a move is refused and taken back, and what happens in between. It explains `PROTO §15`: the unassign on the source (`PROTO §15.1`), the assign on the target (`PROTO §15.2`), the reclaim (`PROTO §15.3`), why no contract is ever active twice (`PROTO §15.4`) and the time in transit (`PROTO §15.5`).

## A move

A **reassignment** is two transactions: an **unassign** on the source, then an **assign** on the target that carries the evidence bundle of the first.

<!-- flow: reassignment -->

```mermaid
sequenceDiagram
  participant O as Operator
  participant A as Participant a
  participant SC as Sequencer coop
  participant SM as Sequencer main
  O->>A: POST /v1/reassign
  A->>SC: POST /v1/submit (Unassign)
  A->>SC: GET /v1/batches
  SC-->>A: the batch holding the unassign
  Note over A: journals the evidence bundle
  A->>SM: POST /v1/submit (Assign with the evidence)
  A->>SM: GET /v1/batches
  SM-->>A: the batch holding the assign
  A-->>O: the journal entry
```

## A refusal and a reclaim

A target whose quantum day is effective refuses a classically authorized move and records the refusal. A **reclaim** on the source, carrying the evidence of that refusal, brings the contract back.

<!-- flow: reassignment-refused-reclaim -->

```mermaid
sequenceDiagram
  participant O as Operator
  participant A as Participant a
  participant SC as Sequencer coop
  participant SM as Sequencer main
  A->>SC: POST /v1/submit (Unassign on a Chain lane)
  SC-->>A: accepted
  A->>SM: POST /v1/submit (Assign with the evidence)
  SM-->>A: E_QUANTUM_DAY, recorded as Refused
  O->>A: POST /v1/reclaim
  A->>SC: POST /v1/submit (Reclaim with the refusal's evidence)
  SC-->>A: accepted, the contract is active on coop
```
