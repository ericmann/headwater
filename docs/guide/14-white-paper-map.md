# White paper map

This page maps the planned white paper to the sources in this repository. The paper is titled "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed" (the title is fixed) and is not yet written; nothing here is taken from it, and this page does not depend on it. For each planned part it lists the guide pages, the `PROTO` sections, the scenarios and the claim ids of `docs/CLAIMS.md` that supply its material, and it ends with the open items that the paper must argue and the code cannot show. It is the only guide page that discusses the paper.

## The design in five sentences

Each party has a post-quantum root key that signs rarely. Transactions are signed with lanes of single-use elliptic-curve keys, each hidden behind a hash until it is spent. Every validity decision rests on record time attested by a post-quantum signature of the ordering service. A scheduled, governance-signed cutover changes no contract, because contracts name parties and never keys. Multi-party control lives in contracts and needs no threshold cryptography.

## Federated, in the title

"Federated" means independently governed domains that synchronize only through links their operators choose. It does not mean federated Byzantine agreement: no vote is taken across domains, and each domain has one ordering operator (`PROTO §13`). The protocol's own terms are domain and domain link, and they are used as `PROTO §14` has them. A contract moves between linked domains on the source's post-quantum attestation (`PROTO §15`).

## Part 1: the design

Sources:

- Guide: `01-problem.md`, `02-actors.md`, `03-cryptography.md`, `04-identity-and-lanes.md`, `16-design-rationale.md`, `17-domains-and-links.md`, `22-profiles-and-algorithm-sunset.md`.
- Protocol: `PROTO §3`, `PROTO §4`, `PROTO §14`.
- Scenarios: S1, S2, S13, S18.
- Claims: `C-01`, `C-02`, `C-03`, `C-04`, `C-05`, and for the network `C-39`, `C-40`, `C-48`.

The algorithms are a property of each domain. The two profiles of `PROTO §3`, which `22-profiles-and-algorithm-sunset.md` and `03-cryptography.md` table side by side, are the material for a comparison: `default`, and `cnsa`, which follows the CNSA suites' signature and key-establishment choices and leaves `H` at SHA3-256.

## Part 2: the protocol, specified precisely enough to implement

Sources:

- Guide: `03-cryptography.md`, `04-identity-and-lanes.md`, `05-submissions.md`, `06-ordering-and-evidence.md`, `07-contracts.md`, `08-quantum-day.md`, `17-domains-and-links.md`, `18-reassignment.md`, `19-quantum-day-across-domains.md`, `20-accumulating-authorization.md`, `22-profiles-and-algorithm-sunset.md`, `glossary.md`.
- Protocol: all of `docs/protocol.md`, which is the normative text; the paper would restate it and could not replace it. Sections `PROTO §2` (encoding), `PROTO §5` and `PROTO §6` (commands and validation), `PROTO §7` and `PROTO §8` (record time, batches, evidence), `PROTO §9` (quantum day), `PROTO §10` (contracts), `PROTO §11` (sealed submissions), `PROTO §12` (genesis), `PROTO §14` (domains and links), `PROTO §15` (reassignment), `PROTO §16` (quantum day across domains).
- Scenarios: S3, S4, S6, S7, S9, S10, S14, S15, S17, S19, S20, and for profiles S22, S23, S24, S25, S26.
- Claims: `C-06`, `C-08`, `C-09`, `C-42`, `C-43`, `C-47`, `C-50`, `C-51`, and for profiles `C-86` to `C-108` and `C-156`.

## Part 3: a security argument

Sources:

- Guide: `02-actors.md` (the trust table), `09-adversary.md`, `16-design-rationale.md`, `10-limitations.md`, `17-domains-and-links.md` (what a link means), `18-reassignment.md` (why no contract is active twice), `19-quantum-day-across-domains.md`.
- Protocol: `PROTO §6`, `PROTO §9`, `PROTO §11`, `PROTO §13`, `PROTO §14.3`, `PROTO §15.4`, `PROTO §16`.
- Scenarios: S2, S5, S8, S11, S12, S13, S16, S19, S21.
- Claims: `C-07`, `C-10`, `C-11`, `C-12`, `C-38`, `C-41`, `C-44`, `C-45`, `C-46`, `C-49`, `C-52`, `C-53`, `C-157`.

The repository supplies the rules, the scenarios that show a rule reject what it should, and a simulated adversary that holds a spent key. The argument that these suffice is the paper's to make.

## Part 4: a prior-art comparison table

Sources:

- Guide: `15-prior-art.md`, which has the table, names the closest prior work for each element of the design and says how the design differs from its two nearest relatives.
- Claims: the claims ledger makes no novelty claim for the parts. What is claimed is the combination and the argument for why it holds together.

## Part 5: measurements

Sources:

- Guide: `01-problem.md`, `13-verification.md`, `11-running-and-operating.md`, `20-accumulating-authorization.md`, `21-running-the-network.md`.
- Data: `docs/bench/RESULTS.md` (medians of three runs and the machine), `docs/bench/thresholds.toml` (exact sizes).
- Claims, sizes: `C-03`, `C-04`, `C-05`, `C-13`, `C-14`, `C-15`, and the ratios `C-16`, `C-17`, `C-18`.
- Claims, throughput: `C-19`, `C-20`.
- Claims, primitive timings: `C-21` to `C-32`.
- Claims, reassignment record sizes: `C-58` to `C-73`.
- Claims, accumulating authorization: `C-74` to `C-79`.
- Claims, reassignment latency and domain scaling: `C-80` to `C-85`.
- Claims, profile sizes: `C-113` to `C-139`.
- Claims, profile timings and rates: `C-140` to `C-155`.

The numbers are not all from one machine: the network measurements name theirs in their claim rows, and numbers from different machines are not compared. Each was taken on a single machine, with one ordering node per domain and reference implementations. The saving the design claims is bytes, not CPU time, and a throughput figure is not a production number.

## Part 6: a ranked table of what is still open

Sources:

- Guide: `10-limitations.md`, which has the ranking and what a production system would need.
- Protocol: `PROTO §13`.
- Scenarios: S12, S21.
- Claims: `C-33`, `C-34`, `C-35`, `C-37`, `C-38`, `C-54`, `C-55`, `C-56`, `C-57`, `C-109`, `C-110`, `C-111`, `C-112`. The row `C-36` is superseded by `C-39`.

## Open items the paper must argue

Code cannot show these, and this repository does not claim them.

- The formal security argument: a proof of the construction as a whole against a stated adversary model (`C-37`).
- The design of a fault-tolerant ordering service, which would also remove the gap shown in S12 (`C-33`, `C-38`).
- How a domain could check a peer's history instead of trusting its ordering key (`C-54`).
- Recovery of a contract left in transit without comparing two domains' clocks (`C-55`).
- Rotation of a domain's ordering key, and the pruning of reassignment bookkeeping (`C-56`, `C-57`).
- Root key rotation and recovery (`C-34`), and the migration of a party to another root algorithm (`C-109`).
- A hash wider than 256 bits for the profile that follows the CNSA suites' choices (`C-110`).
- What a target should know about the algorithms behind an unassignment on a peer after a sunset (`C-111`).
