# Running the network

This page covers the network topology in compose: its domains, participants and links, the commands that move a contract and the files a participant keeps. It draws on `PROTO §14` to `PROTO §16` and adds no rule to them.

For a single domain, and for the configuration keys, routes and commands in full, see [running and operating](11-running-and-operating.md).

## The topology

`deploy/compose.network.yaml` runs three domains and three participants on one bridge network. A **tributary domain** belongs to one group; a **confluence** is one that several groups link to, and with its tributary domains it makes a **watershed** ([domains and links](17-domains-and-links.md)).

| Service | Role |
|---|---|
| `sequencer-coop` | The ordering service of the tributary domain `coop` |
| `sequencer-bank` | The ordering service of the tributary domain `bank` |
| `sequencer-main` | The ordering service of the confluence `main` |
| `participant-a` | Follows `coop` and `main`. In the network scenarios it serves parties CU and M |
| `participant-b` | Follows `bank` and `main`. It serves parties BK and K |
| `participant-c` | Follows `main` only |
| `demo` | A one-shot runner. It mounts every domain's governance keys, and runs only when asked |

Each sequencer gets its domain label from `HW_DOMAIN_LABEL` (`domain.label`), writes its genesis on first start and creates its own governance member keys in its own volume. The three domains have three ids, three sets of members and three record times. By default all three write a version-1 genesis, so they accept the same algorithms. Scenario S26 runs a network of mixed profiles (`22-profiles-and-algorithm-sunset.md`): `deploy/scenarios/S26.compose.yaml` puts `coop` on a version-2 genesis and `main` on the `cnsa` profile and leaves `bank` as it is. The scenario shows one party id on two domains (`S26-E1`), links in both directions with each peer's ordering algorithm (`S26-E2`), a contract moved from a `p256` lane to a `p384` lane (`S26-E3`) and a root that the confluence does not accept (`S26-E4`).

Links are not part of any genesis. A fresh network has none, and moves nothing until governance records them.

## Telling processes about domains

| Setting | Read by | Value |
|---|---|---|
| `participant.domains` (`HW_PARTICIPANT_DOMAINS`) | A participant | `label=url` pairs separated by commas, for example `coop=http://sequencer-coop:7000,main=http://sequencer-main:7000`. Empty means the one ordering service at `HW_SEQUENCER_URL`, named by its genesis label |
| `HW_NETWORK` | `hw link`, `hw governance quantum-day` | The same format, naming every sequencer the command may reach; `--network` overrides it |
| `HW_GOVERNANCE_DIR` | The same two commands | A directory holding one governance directory per domain label: the keys of domain `d` are under `<dir>/d/`; `--governance` overrides it |

A participant that follows several domains has to be told which one a request is about: every route that reads or changes one domain takes `?domain=<label or hex id>`, and `hw` takes `--domain`. Without it, such a route answers `400` with the labels. A participant that follows one domain needs neither.

## The participant's data directory

```text
<data>/keystore/                      root keys and lane seeds, shared by every domain
<data>/<domain id, hex>/batches.log   the batch log of one domain
<data>/reassign.journal               the reassignments this participant started
```

A participant keeps one keystore, so a party's root is held once however many domains it acts on, and one ledger state, batch log and lane set per domain.

A data directory written by 0.2 has `batches.log` at the top. A participant that follows a single domain and finds it there keeps using that layout; nothing is moved or migrated.

## Starting it by hand

The network image is the one `deploy/compose.yaml` builds.

```text
docker compose -f deploy/compose.yaml build
docker compose -f deploy/compose.network.yaml up -d --wait
docker compose -f deploy/compose.network.yaml port participant-a 7100
docker compose -f deploy/compose.network.yaml down -v
```

The third line prints the host port Docker chose for a participant, which is what the host's `hw` takes as `--participant`. Take the stack down with `down -v` when you are done, also after a failure.

## Linking the domains

`hw link` signs with a domain's governance keys, so it runs where they are: in the `demo` service, which has `HW_NETWORK` and all three governance directories. The links the scenarios use are four, two for each pair:

```text
docker compose -f deploy/compose.network.yaml run --rm demo hw link --domain coop --peer main
docker compose -f deploy/compose.network.yaml run --rm demo hw link --domain main --peer coop
docker compose -f deploy/compose.network.yaml run --rm demo hw link --domain bank --peer main
docker compose -f deploy/compose.network.yaml run --rm demo hw link --domain main --peer bank
```

Check what each domain records with `hw links --participant <url> --domain <d>`. There is no link between `coop` and `bank`.

## Commands for the network

| Command | What it does | Route |
|---|---|---|
| `hw domains` | Lists what a participant follows: label, domain id, height, state digest | `GET /v1/domains` |
| `hw links` | Lists the links a domain records | `GET /v1/links` |
| `hw party registration` | Writes a party's registration envelope to `--out` | `GET /v1/parties/{id}/registration` |
| `hw register` | Relays that file (`--relay`) to the domain named by `--domain` | `POST /v1/registrations` |
| `hw reassign` | Moves `--contract` from `--from` to `--to` as `--party`. Exits `0`, `3` or `1` ([reassignment](18-reassignment.md)) | `POST /v1/reassign` |
| `hw reassignments` | Lists a domain's `outbound` and `inbound`, and this participant's journal entries | `GET /v1/reassignments` |
| `hw reclaim` | Brings back the contract of a refused `--reassignment` | `POST /v1/reclaim` |
| `hw governance quantum-day` | Proposes one effective time to the domains of `--domains` ([across domains](19-quantum-day-across-domains.md)) | `POST /v1/submit` on each sequencer |

Moving a contract from `coop` to `main` for the first time takes, in order:

1. Link the two domains, both ways.
2. Register the parties of the contract on `main`: export each registration and relay it. Every signatory and observer must be registered on the target.
3. Give the party that will move it a lane on each domain (`hw lane create --domain`).
4. `hw reassign`.

## Settlement across two tributary domains

S18 is the case the topology exists for: M, a member on `coop`, and K, a customer on `bank`, each hold an `Iou` of 100 on their own domain and want to exchange them. The two domains share no link, so M cannot move a contract to `bank` (`E_UNKNOWN_DOMAIN`). Both move to `main` instead, and one transaction there exchanges them.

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

1. Setup: CU, M, BK and K are registered on their home domain and relayed to `main`, and each has lanes on both. CU issues to M on `coop`, BK issues to K on `bank`.
2. M and K each reassign their `Iou` to `main` (`S18-E2`).
3. One submission on `main`, authorized by both, creates `Swap { party_a: M, party_b: K, iou_a, iou_b, expires_at }`. A `Swap` has no `hw` subcommand: the two participants are used through `POST /v1/authorize` and `POST /v1/commands`.
4. K exercises `Settle`. Both legs are archived and recreated with the owners exchanged in that one transaction: K holds CU's `Iou` and M holds BK's (`S18-E3`, `C-48`). `Settle` requires record time before `expires_at`, `iou_a` to be an active `Iou` owned by `party_a` and `iou_b` one owned by `party_b`, else `E_CHOICE_FAILED`.
5. BK's registration is relayed to `coop`, and M moves the `Iou` BK issued from `main` home to `coop` (`S18-E4`).
6. Summed over the three domains, the active amounts per issuer are what they were at setup (`S18-E5`).

The scenario then repeats the swap with one leg transferred away before `Settle`, which fails and moves neither (`S18-E6`).

## Running the scenarios

```text
./scripts/demo.sh S18
./scripts/demo.sh S13 S14 S15 S16 S17 S18 S19 S21
./scripts/demo.sh all
cargo run -p hw-cli --bin hw -- demo S18 --in-process
```

`./scripts/demo.sh` builds the image, picks the topology each scenario needs (the third column of `hw demo --list`), starts a fresh environment for each, runs it, compares the normalised transcript with `docs/transcripts/<id>.txt` and takes the environment down. One topology is up at a time.

| Scenario | Shows | Topology |
|---|---|---|
| S13 | One identity on several domains, lanes bound to one | network |
| S14 | Links are a governance decision | network |
| S15 | A contract moves from a tributary to the confluence | network |
| S16 | A reassignment cannot be forged, replayed or bent | network |
| S17 | The participant finishes a reassignment across a restart | network, compose only |
| S18 | The settlement above | network |
| S19 | Domains reach their quantum days at different times | network |
| S20 | [Accumulating authorization](20-accumulating-authorization.md) | single domain |
| S21 | A contract left in transit; the verdict records the limitation | network |
| S26 | A tributary on one profile, a confluence on another; the verdict records the limitation | network |

An in-process run builds the three domains inside one process and skips S17, which needs a process to kill, with a note.

## What the smoke and recovery scripts cover

`./scripts/smoke.sh` checks the single-domain stack first, then brings up the network and checks that `participant-a` follows `coop` and `main`, `participant-b` follows `bank` and `main`, and `participant-c` follows `main`. It records no link and moves nothing.

`./scripts/recovery.sh` ends with two cases on the network, each a move from `coop` to `main` that must finish with the assign accepted once and the contract active on `main` only:

- The participant stops after its unassign is sequenced and before the assign is sent (the switch of `deploy/scenarios/S17.env`), and the restart policy brings it back.
- The sequencer of `main` is down when the move is started: `hw reassign` exits `3`, and the move completes after the sequencer returns.
