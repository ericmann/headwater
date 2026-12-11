# Guide

This is the reference documentation for the ledger in this repository. It covers the whole design on one page, gives the order in which to read the other pages, and maps where each part lives in the repository. It summarizes `PROTO §1` to `PROTO §16`; `docs/protocol.md` stays the only normative text.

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
17. [Domains and links](17-domains-and-links.md): what a domain is and how one accepts another.
18. [Reassignment](18-reassignment.md): moving a contract between domains, refusal and reclaim.
19. [The quantum day across domains](19-quantum-day-across-domains.md): domains that cut over at different times.
20. [Accumulating authorization](20-accumulating-authorization.md): many parties, one transaction each.
21. [Running the network](21-running-the-network.md): the three-domain stack and its commands.
22. [Profiles and the algorithm sunset](22-profiles-and-algorithm-sunset.md): what a domain accepts, retirement times and the sunset of one algorithm.
23. [Glossary](glossary.md): every term of art, one definition each.

Pages 2 to 9 are the specification of one domain in prose, pages 17 to 20 of the network, and page 22 of what a domain accepts. Pages 10 to 13 and 21 are for operating and judging the code. Read the glossary whenever a term is unfamiliar.

## The design on one page

A recorded classical signature can be forged once a large quantum computer exists, and a post-quantum signature is much larger and slower than an elliptic-curve one, so signing every transaction with one is expensive (page 1). The design splits the job.

Each **party** has a post-quantum root key that signs rarely: its registration, its delegations and its revocations. A delegation opens a **lane**, and a lane of the `Chain` kind authorizes a sequence of single-use elliptic-curve keys, each hidden behind a hash commitment until the moment it is used. A submission reveals one key and the commitment to the next. Once the submission is sequenced the key is public and the link is spent, whatever happens to the business transaction (`PROTO §4.5`, `PROTO §6.1`). A stolen key is useless because it never signs a second time (pages 3 to 5).

Whether a submission is valid is decided by one function, `hw_ledger::apply`, against **record time**: the time the ordering service attests in a signed batch header, not a clock the submitter claims. The ordering service signs each batch with a post-quantum key, and every participant replays every batch and compares the state digest (page 6). An evidence bundle lets anyone check an outcome offline with the ordering public key alone.

Contracts name parties and never keys, so nothing in a contract changes when keys change (page 7). Multi-party control is a contract that counts k distinct individual authorizations; there is no threshold signature. The one scheduled event that changes how parties sign is the quantum day: governance members sign a record that fixes an effective time, after which classical submissions are rejected and parties authorize on `Static` lanes with a post-quantum key (page 8).

Which algorithms these are is a property of the domain. Its genesis lists what it accepts for each role, a **profile** is only a named choice of them in configuration, and a domain can retire one classical algorithm while keeping another (page 22). The `cnsa` profile follows the CNSA suites' signature and key-establishment choices; the hash stays SHA3-256 under every profile.

All of the above is one **domain**: one genesis, one ordering service and one record time. Domains are federated: each is independently governed, and they synchronize only through the links their operators choose. A party keeps one root key, and so one identity, across all of them, with separate lanes on each. A **domain link** is one domain's governance accepting what a peer's ordering key attests; it points one way. A domain several groups link to is a **confluence**, and with the tributary domains linked to it a **watershed** (page 17).

A contract is active on at most one domain. It moves between two linked domains by **reassignment**: it is unassigned on the source and assigned on the target, on an evidence bundle that proves the first by the source's post-quantum attestation and by nothing classical. A target past its quantum day refuses a classically authorized move and records the refusal, and only then can the source take the contract back (pages 18 and 19).

What the design does not give is listed plainly: one ordering operator per domain with no fault tolerance, no root or ordering key rotation, no payload confidentiality inside a domain, no way to check a peer domain's history, no recovery for a contract left in transit, no pruning of reassignment bookkeeping and no formal proof (page 10). The simulated adversary shows the gap that matters most: a dishonest ordering operator can still race an honest submission (page 9).

## Where things live

| Looking for | Go to |
|---|---|
| The normative protocol | `docs/protocol.md` |
| What was asked for and how it was built | `docs/SPEC.md`, `docs/PLAN.md` |
| The scenarios of `docs/scenarios.md` (S1 to S26 are automated) | `docs/scenarios.md`, `crates/hw-cli/src/demo/` |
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
