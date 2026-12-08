# White paper map

This page maps the planned white paper to the sources in this repository. The paper is titled "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed" (the title is fixed) and is not yet written; nothing here is taken from it, and this page does not depend on it. For each planned part it lists the guide pages, the `PROTO` sections, the scenarios and the claim ids of `docs/CLAIMS.md` that supply its material, and it ends with the open items that the paper must argue and the code cannot show. It is the only guide page that discusses the paper.

## The design in five sentences

Each party has a post-quantum root key that signs rarely. Transactions are signed with lanes of single-use elliptic-curve keys, each hidden behind a hash until it is spent. Every validity decision rests on record time attested by a post-quantum signature of the ordering service. A scheduled, governance-signed cutover changes no contract, because contracts name parties and never keys. Multi-party control lives in contracts and needs no threshold cryptography.

## Part 1: the design

Sources:

- Guide: `01-problem.md`, `02-actors.md`, `03-cryptography.md`, `04-identity-and-lanes.md`, `16-design-rationale.md`.
- Protocol: `PROTO §3`, `PROTO §4`.
- Scenarios: S1, S2.
- Claims: `C-01`, `C-02`, `C-03`, `C-04`, `C-05`.

## Part 2: the protocol, specified precisely enough to implement

Sources:

- Guide: `03-cryptography.md`, `04-identity-and-lanes.md`, `05-submissions.md`, `06-ordering-and-evidence.md`, `07-contracts.md`, `08-quantum-day.md`, `glossary.md`.
- Protocol: all of `docs/protocol.md`, which is the normative text; the paper would restate it and could not replace it. Sections `PROTO §2` (encoding), `PROTO §5` and `PROTO §6` (commands and validation), `PROTO §7` and `PROTO §8` (record time, batches, evidence), `PROTO §9` (quantum day), `PROTO §10` (contracts), `PROTO §11` (sealed submissions), `PROTO §12` (genesis).
- Scenarios: S3, S4, S6, S7, S9, S10.
- Claims: `C-06`, `C-08`, `C-09`.

## Part 3: a security argument

Sources:

- Guide: `02-actors.md` (the trust table), `09-adversary.md`, `16-design-rationale.md`, `10-limitations.md`.
- Protocol: `PROTO §6`, `PROTO §9`, `PROTO §11`, `PROTO §13`.
- Scenarios: S2, S5, S8, S11, S12.
- Claims: `C-07`, `C-10`, `C-11`, `C-12`, `C-38`.

The repository supplies the rules, the scenarios that show a rule reject what it should, and a simulated adversary that holds a spent key. The argument that these suffice is the paper's to make.

## Part 4: a prior-art comparison table

Sources:

- Guide: `15-prior-art.md`, which has the table and names the closest prior work for each element of the design.
- Claims: the claims ledger makes no novelty claim for the parts. What is claimed is the combination and the argument for why it holds together.

## Part 5: measurements

Sources:

- Guide: `01-problem.md`, `13-verification.md`, `11-running-and-operating.md`.
- Data: `docs/bench/RESULTS.md` (medians of three runs and the machine), `docs/bench/thresholds.toml` (exact sizes).
- Claims, sizes: `C-03`, `C-04`, `C-05`, `C-13`, `C-14`, `C-15`, and the ratios `C-16`, `C-17`, `C-18`.
- Claims, throughput: `C-19`, `C-20`.
- Claims, primitive timings: `C-21` to `C-32`.

All numbers come from one machine, one ordering node and reference implementations. The saving the design claims is bytes, not CPU time, and a throughput figure is not a production number.

## Part 6: a ranked table of what is still open

Sources:

- Guide: `10-limitations.md`, which has the ranking and what a production system would need.
- Protocol: `PROTO §13`.
- Scenarios: S12.
- Claims: `C-33`, `C-34`, `C-35`, `C-36`, `C-37`, `C-38`.

## Open items the paper must argue

Code cannot show these, and this repository does not claim them.

- The formal security argument: a proof of the construction as a whole against a stated adversary model (`C-37`).
- The design of a fault-tolerant ordering service, which would also remove the gap shown in S12 (`C-33`, `C-38`).
- Cross-domain reassignment of contracts (`C-36`).
- Root key rotation and recovery (`C-34`).
