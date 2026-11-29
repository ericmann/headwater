# Guide

This is the reference documentation for the ledger in this repository. It covers the whole design on one page, gives the order in which to read the other pages, and maps where each part lives in the repository. It summarizes `PROTO §1` to `PROTO §13`; `docs/protocol.md` stays the only normative text.

## Reading order

1. [The problem](01-problem.md): the threat and the design's answer.
2. [Actors and trust](02-actors.md): who holds, signs, sees and is trusted for what; the names every diagram uses.
3. [Cryptography](03-cryptography.md): the primitives, the canonical encoding, hash commitments and the single-use key chain.
4. [Identity and lanes](04-identity-and-lanes.md): registration, delegation, revocation and supersession.
5. [Submissions](05-submissions.md): the rules of `PROTO §6.1` in order, pipelining and every rejection code.
6. [Ordering and evidence](06-ordering-and-evidence.md): record time, batches, attestation and offline evidence.
7. [Contracts](07-contracts.md): templates, the authority-set interpreter and k-of-n control.
8. [The quantum day](08-quantum-day.md): the scheduled cutover to post-quantum lanes.
9. [The adversary](09-adversary.md): the simulated attacker and the ordering gap.
10. [Limitations](10-limitations.md): what is open, ranked.
11. [Running and operating](11-running-and-operating.md): compose, configuration, the CLI, files and scripts.
12. [Code map](12-code-map.md): crates and where each protocol section is implemented.
13. [Verification](13-verification.md): how the project knows it works.
14. [Paper map](14-white-paper-map.md): the outline of the planned paper that the repository supports.
15. [Prior art](15-prior-art.md): each element of the design against its closest prior work.
16. [Design rationale](16-design-rationale.md): the decisions a reader would otherwise question.
17. [Glossary](glossary.md): every term of art, one definition each.

Pages 2 to 9 are the specification in prose. Pages 10 to 13 are for operating and judging the code. Read the glossary whenever a term is unfamiliar.

## The design on one page

A recorded classical signature can be forged once a large quantum computer exists, and a post-quantum signature is much larger and slower than an elliptic-curve one, so signing every transaction with one is expensive (page 1). The design splits the job.

Each **party** has a post-quantum root key that signs rarely: its registration, its delegations and its revocations. A delegation opens a **lane**, and a lane of the `Chain` kind authorizes a sequence of single-use elliptic-curve keys, each hidden behind a hash commitment until the moment it is used. A submission reveals one key and the commitment to the next. Once the submission is sequenced the key is public and the link is spent, whatever happens to the business transaction (`PROTO §4.5`, `PROTO §6.1`). A stolen key is useless because it never signs a second time (pages 3 to 5).

Whether a submission is valid is decided by one function, `hw_ledger::apply`, against **record time**: the time the ordering service attests in a signed batch header, not a clock the submitter claims. The ordering service signs each batch with a post-quantum key, and every participant replays every batch and compares the state digest (page 6). An evidence bundle lets anyone check an outcome offline with the ordering public key alone.

Contracts name parties and never keys, so nothing in a contract changes when keys change (page 7). Multi-party control is a contract that counts k distinct individual authorizations; there is no threshold signature. The one scheduled event that changes how parties sign is the quantum day: governance members sign a record that fixes an effective time, after which classical submissions are rejected and parties authorize on `Static` lanes with a post-quantum key (page 8).

What the design does not give is listed plainly: one ordering operator with no fault tolerance, no root key rotation, no payload confidentiality, no cross-domain reassignment and no formal proof (page 10). The simulated adversary shows the gap that matters most: a dishonest ordering operator can still race an honest submission (page 9).

## Where things live

| Looking for | Go to |
|---|---|
| The normative protocol | `docs/protocol.md` |
| What was asked for and how it was built | `docs/SPEC.md`, `docs/PLAN.md` |
| The scenarios S1 to S12 and what each expects | `docs/scenarios.md`, `crates/hw-cli/src/demo/` |
| The HTTP APIs | `docs/api.md` |
| The claims ledger and the measurements behind it | `docs/CLAIMS.md`, `docs/bench/` |
| Types, the canonical encoding and every config key | `crates/hw-types/` |
| Every cryptographic primitive | `crates/hw-crypto/` |
| Contract templates | `crates/hw-contracts/` |
| The validity rules, `apply` | `crates/hw-ledger/` |
| The ordering service | `crates/hw-sequencer/` |
| The participant and its keystore | `crates/hw-participant/` |
| The `hw` command line and the demonstrations | `crates/hw-cli/` |
| The simulated adversary | `crates/hw-adversary/` |
| The benchmarks | `crates/hw-bench/` |
| Compose files and scenario settings | `deploy/` |
| Scripts, including `preflight.sh` | `scripts/` |

[The code map](12-code-map.md) gives the file and function for each protocol section.
