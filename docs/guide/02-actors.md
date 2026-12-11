# Actors and trust

This page lists every actor in the system, what each one holds, signs, sees and is trusted for, and what breaks when it is dishonest. It explains the roles behind `PROTO §3` (algorithms), `PROTO §4` (identity), `PROTO §8` (batches and evidence), `PROTO §9` (quantum day), `PROTO §10` (contracts) and `PROTO §11` (sealed submissions), and it fixes the names that every sequence diagram in this guide uses.

## The actors

A **party** is an identity: its root key. It is not a process. Everything a party signs is signed by software that holds its keys, which is a participant.

A **participant** is the process that holds the root keys and the lane seeds of the parties it serves, signs for them, submits to the ordering service and replays every batch. In the demonstration stack there are three, named `a`, `b` and `c`, one party each (Party A, Party B and Party C), and the treasury party T lives on participant a. Its HTTP interface is in `docs/api.md`.

The **ordering service**, also called the sequencer, is the one process that assigns record time. It orders the envelopes it receives, builds batches, runs the ledger over them to decide each outcome, signs each batch header with its ordering key (`ml-dsa-65`, or `ml-dsa-87` where a version-2 genesis names it) and serves the batches. There is exactly one in each domain.

A **governance member** holds one key under the domain's governance algorithm (`ml-dsa-65`, or `ml-dsa-87` where a version-2 genesis names it) whose public half is listed in the genesis record. It signs quantum-day approvals and domain-link approvals for its own domain, and nothing else. In the demonstration stack the member keys live in the volume of the demo service, not in any participant.

A **treasury member** is an ordinary party that a `Treasury` contract names as a member. It authorizes `Propose`, `Approve`, `Execute` and `Expire` choices with its own lanes. The treasury party is one more ordinary party that stands for the treasury as an issuer and signs once, when the treasury is created.

An **evidence verifier** is anyone who holds an evidence bundle and the ordering service's public key. It needs nothing else and trusts no classical signature.

The **simulated adversary** is the `hw-adversary` service. It watches public keys appear in batches, on a network tap or in the ordering queue, waits `adversary.tau_ms` and then reads the matching private key from an escrow file that the participant writes when `adversary.escrow` is on. It holds no key of its own for any party. It is how scenarios S11 and S12 stand in for an attacker with a quantum computer, and for a dishonest ordering operator.

The **operator** is the person who runs the stack and the `hw` command line. The operator has no special power over the ledger: the commands they run reach it through a participant like anyone else's.

| Actor | Holds | Signs | Sees | Is trusted for |
|---|---|---|---|---|
| Party | A root key (`slh-dsa-sha2-128s` by default, or `ml-dsa-65` or `ml-dsa-87`), which is its identity | Its registration, its delegations and its revocations, rarely | Every contract in the store: there is no payload confidentiality (`PROTO §13`) | Nothing beyond its own authority, which every contract states |
| Participant | The root keys and the lane seeds of its parties, in a keystore on its own disk; the ordering public key from genesis | Authorizations on single-use lane keys; root signatures when a lane is created or revoked | Every batch, replayed in full | Custody of its parties' keys, and replaying faithfully: a mismatch stops it with a logged divergence |
| Ordering service | The ordering attestation key (the domain's ordering algorithm) and the sealing secret keys | One attestation per batch header | Every submission, in the clear once opened, before it is ordered | Liveness, assigning record time honestly, and not reading submissions in order to jump ahead of them |
| Governance member | One key under the domain's governance algorithm, listed in genesis | A quantum-day approval | Quantum-day records on the ledger | Being one of at least `governance.threshold` distinct signers |
| Treasury member | An ordinary party and its lanes | The authorization of its own choices on a `Treasury` or `Proposal` | The treasury's contracts, like every participant | Being one of at least the treasury's threshold of distinct approvers |
| Evidence verifier | The ordering public key | Nothing | One evidence bundle | Having the right ordering public key |
| Simulated adversary | The escrow file's lines for keys it has already observed; nothing else | Forged submissions, delegations and evidence, with recovered classical keys only | Public batches, and whatever the tap or the debug queue shows it | Nothing: it is the model of the attacker |
| Operator | The commands and scripts | Nothing on the ledger | Whatever the participant's HTTP interface returns | Starting the right processes |

## The network

A network is a set of domains, each with its own ordering service, its own governance members and its own record time (`PROTO §14.1`). A party is the same on every domain; a participant follows the domains its parties act on and keeps one keystore for all of them. The compose network of `deploy/compose.network.yaml` has three:

| Domain | Ordering service | Governance | Followed by |
|---|---|---|---|
| `coop`, a **tributary domain** | Sequencer coop | Coop governance | participant a |
| `bank`, a **tributary domain** | Sequencer bank | Bank governance | participant b |
| `main`, a **confluence** | Sequencer main | Main governance | participants a, b and c |

In the network scenarios Party CU and Party M are served by participant a, and Party BK and Party K by participant b. Each domain's governance members also approve that domain's links, and no other domain's. Linking a peer is trusting its ordering service for the contracts it sends (`PROTO §14.3`).

## A network on mixed profiles

Each domain chooses its own algorithms in its genesis (`PROTO §12`), so the actors of one network may sign with different ones. A party has one root key and registers only on a domain that accepts that key's algorithm; a party that acts on a domain of the `cnsa` profile, which follows the CNSA suites' signature and key-establishment choices, needs an `ml-dsa-87` root from the start (`PROTO §16`). A participant keeps one keystore for all its domains and, on each, signs and seals by that domain's genesis, not by its own configuration. Each domain's ordering service attests with its own algorithm, and a peer verifies its evidence under that algorithm (`PROTO §14.2`). The compose network of the next section runs all three domains on the same sets, except under scenario S26, which gives `coop` and `main` their own: a party keeps one id across them (`S26-E1`), each link lists the peer's ordering algorithm (`S26-E2`), a contract moves between lanes of different curves (`S26-E3`), and a root the target does not accept cannot follow (`S26-E4`).

## Trust table

The last column names the scenario that shows the failure, or the scenario that shows why it is bounded. Scenario ids are those of `docs/scenarios.md`.

| Actor | What breaks if it is dishonest | Scenario |
|---|---|---|
| Party | It can sign anything its own contracts allow and nothing else: authority comes from the contract, so it cannot move another party's assets | S6 |
| Participant | It can sign anything for the parties whose keys it holds. It cannot make the ledger accept what the rules reject, and a participant that disagrees with a batch stops; a participant that drops a submission it signed strands its own lane, and the holder rule re-anchors it | S7 |
| Ordering service | It can refuse or delay envelopes. It can read a submission before ordering it, recover the single-use key from the revealed public key with a fast enough machine, and insert its own submission first: this is the known gap this build does not close. It cannot forge an outcome without every participant noticing, because each one re-runs the ledger and compares | S12, S5 |
| Governance member | One member alone cannot schedule a quantum day. A threshold of colluding members can schedule one at any date after the minimum notice and so force every party onto `Static` lanes; they cannot change any contract | S8, S9 |
| Treasury member | Fewer than the threshold of members cannot execute anything. A threshold of them can issue what the proposal says, and the contract states who they are | S10 |
| Evidence verifier | Given the wrong ordering key it accepts evidence the real service never signed. Given the right one, a flipped bit in the entry, in the attestation or in the header makes the bundle fail with a distinct error | S5 |
| Simulated adversary | Given a spent single-use key it cannot reuse it, backdate with it, forge a delegation with it or forge evidence with it; with sealed submissions it sees no key before the batch that holds it is published. Only the ordering position, which is not the adversary's, would let it win | S11 |

## Who talks to whom

```mermaid
flowchart LR
  op["Operator"]
  pa["Participant a"]
  pb["Participant b"]
  pc["Participant c"]
  seq["Sequencer"]
  adv["Adversary"]
  gov["Governance member"]
  ev["Evidence verifier"]
  op -->|"hw commands"| pa
  op -->|"hw commands"| pb
  op -->|"hw commands"| pc
  pa -->|"POST /v1/submit"| seq
  pb -->|"POST /v1/submit"| seq
  pc -->|"POST /v1/submit"| seq
  seq -->|"GET /v1/batches"| pa
  seq -->|"GET /v1/batches"| pb
  seq -->|"GET /v1/batches"| pc
  adv -.->|"observes batches and the tap"| seq
  adv -.->|"reads the escrow"| pa
  gov -->|"keys in the governance volume"| op
  op -->|"hw quantum-day schedule"| seq
  pa -->|"evidence bundle"| ev
```

Solid arrows are the protocol. The dotted arrows are the adversary's model of an attacker, not a part of the protocol: the escrow file stands in for a quantum computer that recovers a private key from a public one.

## Names used in diagrams

A sequence diagram in this guide uses these names, spelled exactly like this, and no others as lifelines.

| Name | Who it is |
|---|---|
| `Party A` | The party served by participant a |
| `Party B` | The party served by participant b |
| `Party C` | The party served by participant c |
| `Treasury party T` | The treasury party, served by participant a |
| `Participant a` | The participant of party A and of the treasury party |
| `Participant b` | The participant of party B |
| `Participant c` | The participant of party C |
| `Sequencer` | The ordering service |
| `Governance member` | One holder of a governance key |
| `Treasury member` | A member party of a treasury |
| `Evidence verifier` | Anyone checking an evidence bundle offline |
| `Adversary` | The simulated adversary |
| `Operator` | The person running the stack and the `hw` commands |
| `Party M` | A credit-union member, served by participant a |
| `Party CU` | The credit union, an issuer, served by participant a |
| `Party BK` | The bank, an issuer, served by participant b |
| `Party K` | A bank customer, served by participant b |
| `Sequencer coop` | The ordering service of the `coop` domain |
| `Sequencer bank` | The ordering service of the `bank` domain |
| `Sequencer main` | The ordering service of the `main` domain |
| `Coop governance` | The governance members of the `coop` domain |
| `Bank governance` | The governance members of the `bank` domain |
| `Main governance` | The governance members of the `main` domain |
