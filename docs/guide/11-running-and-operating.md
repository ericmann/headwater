# Running and operating

This page is the reference for running the system: the compose topologies, every configuration key with its default and how an environment variable sets it, every HTTP route, every command of the `hw`, `hw-bench` and `hw-sim` binaries, the files each service writes, and every script under `scripts/`. It explains no protocol rule. It covers the operating side of `PROTO §12` (genesis is made when the ordering service first starts) and `PROTO §9` (the governance keys that sign a quantum day), and points to `docs/api.md` for every request and response.

## Topology

`deploy/compose.yaml` starts one ordering service, three participants and, on request, the adversary and a one-shot demo, on one bridge network.

```mermaid
flowchart LR
  subgraph net["bridge network"]
    seq["sequencer :7000"]
    pa["participant-a :7100"]
    pb["participant-b :7100"]
    pc["participant-c :7100"]
    adv["adversary control :7200, tap :7001"]
    demo["demo, one-shot"]
  end
  pa -->|"POST /v1/submit"| seq
  pb -->|"POST /v1/submit"| seq
  pc -->|"POST /v1/submit"| seq
  seq -->|"GET /v1/batches"| pa
  seq -->|"GET /v1/batches"| pb
  seq -->|"GET /v1/batches"| pc
  adv -->|"follows batches"| seq
  demo -->|"hw commands"| pa
  demo -->|"hw commands"| pb
  demo -->|"hw commands"| pc
  demo -->|"hw quantum-day schedule"| seq
  vsd[("sequencer-data")] --- seq
  vgov[("governance")] --- seq
  vgov --- demo
  vda[("participant-a-data")] --- pa
  vdb[("participant-b-data")] --- pb
  vdc[("participant-c-data")] --- pc
  vesc[("escrow")] --- pa
  vesc --- pb
  vesc --- pc
  vesc -.->|"read only"| adv
  vesc -.->|"read only"| demo
  vtr[("transcripts")] --- demo
```

| Service | Listens | Published on the host | Volumes |
|---|---|---|---|
| `sequencer` | `0.0.0.0:7000` | `127.0.0.1:7000` (`HW_SEQ_PORT`) | `sequencer-data` at `/data`, `governance` at `/governance` |
| `participant-a` | `0.0.0.0:7100` | `127.0.0.1:7101` (`HW_PA_PORT`) | `participant-a-data` at `/data`, `escrow` at `/escrow` |
| `participant-b` | `0.0.0.0:7100` | `127.0.0.1:7102` (`HW_PB_PORT`) | `participant-b-data` at `/data`, `escrow` at `/escrow` |
| `participant-c` | `0.0.0.0:7100` | `127.0.0.1:7103` (`HW_PC_PORT`) | `participant-c-data` at `/data`, `escrow` at `/escrow` |
| `adversary` (profile `adversary`) | control `0.0.0.0:7200`, tap `0.0.0.0:7001` | none | `escrow` at `/escrow`, read only |
| `demo` (profile `demo`) | none | none | `governance`, `escrow` read only, `transcripts` at `/work/out` |

The sequencer first runs `hw governance init --if-missing --out /governance` to make the governance keys, then starts. Each participant waits for the sequencer's health check. The participant of party A hosts the treasury party T, so the demonstration has three participants and no fourth. A scenario that needs the adversary starts it with `COMPOSE_PROFILES=adversary` in its env file under `deploy/scenarios/`; `S11` routes the participants through the tap with `HW_PARTICIPANT_SEQUENCER_URL`, and `HW_B_SUBMIT_SEALED` turns sealing off for participant b alone.

That is the single-domain topology. `deploy/compose.network.yaml` is the other one: three ordering services (`coop`, `bank`, `main`), three participants that each follow some of them, and a demo runner holding every domain's governance keys. It is described, with the commands that use it, in `21-running-the-network.md`. `deploy/compose.cnsa.yaml` is the third: one ordering service whose genesis is version 2 under the `cnsa` profile (`HW_ALGS_PROFILE` defaults to `cnsa` there), three participants and the demo runner; `scripts/demo.sh` uses it for a scenario that `hw demo --list` marks `cnsa`, and adds `deploy/scenarios/<id>.compose.yaml` after the topology file when that file exists.

`deploy/compose.bench.yaml` adds the one-shot `bench` service and sets `HW_BENCH_ALLOW_CLASSICAL_STATIC` so that the baseline mode with a long-lived classical lane can exist. `deploy/Dockerfile` builds the one image all services share. `deploy/scenarios/` holds `default.env` and one env file per scenario that needs non-default settings (`S2.env`, `S7.env`, `S11.env`, `S12.env`, `S13.env`, `S17.env`, `S22.env`, `S25.env`). A value in the host environment overrides the env files.

## Configuration

Every tunable is a key of `hw_types::config::Config`, compiled in with its default. A key is set in a TOML file named by `HW_CONFIG`, and then overridden by an environment variable `HW_<KEY>`: the key upper-cased with dots as underscores (`batch.interval_ms` is `HW_BATCH_INTERVAL_MS`). An empty variable is ignored. A name that maps to no key is ignored, since `HW_CONFIG`, `HW_DATA_DIR`, `HW_DEBUG_QUEUE` and the service variables share the prefix; an unknown key in the TOML file is an error. The compose file forwards every key from the caller's environment and writes no value of its own. A boolean is `true`, `false`, `1` or `0`. `bench.lane_sweep` and `bench.domain_sweep` are comma-separated lists of integers.

| key | default | meaning |
|---|---|---|
| `algs.root` | `slh-dsa-sha2-128s` | The root key algorithm of a new party; the others are `ml-dsa-65` and `ml-dsa-87` |
| `algs.lane` | `p256` | The classical algorithm of a `Chain` lane; the others are `ed25519` and `p384` |
| `algs.static_lane` | `ml-dsa-44` | The algorithm of a `Static` lane: `ml-dsa-44`, `ml-dsa-65` or `ml-dsa-87` |
| `batch.interval_ms` | `50` | How often the ordering service closes a batch, in milliseconds |
| `batch.max_entries` | `2000` | The most entries in one batch |
| `lane.pipeline_depth` | `8` | How many submissions a participant keeps in flight on one lane |
| `lane.max_uses` | `10000` | `max_uses` of a new delegation |
| `lane.ttl_secs` | `3600` | `not_after - not_before` of a new delegation, in seconds |
| `lane.lanes_per_party` | `4` | How many lanes `hw lane create` makes when no count is given |
| `submit.max_sequencing_ms` | `2000` | The time a submission is given to be sequenced, in milliseconds: its `max_sequencing_time` is the send time plus this |
| `submit.sealed` | `true` | Whether a participant seals submissions to the ordering service (`PROTO §11`) |
| `governance.members` | `3` | The number of governance members `hw governance init` makes |
| `governance.threshold` | `2` | The number of distinct members a quantum-day record or a domain link needs |
| `quantum_day.min_notice_ms` | `1000` | The least gap between a quantum-day record's record time and its effective time, in milliseconds |
| `limits.max_record_bytes` | `65536` | The most bytes in one record |
| `limits.max_authorizations` | `8` | The most authorizations in one submission |
| `demo.max_scenario_secs` | `60` | The wall-time budget of one scenario, in seconds; also bounds the waits of the commands that poll |
| `adversary.tau_ms` | `200` | The delay before the adversary is handed a key, in milliseconds |
| `adversary.escrow` | `false` | Whether a participant writes its classical private keys to the escrow file |
| `bench.duration_secs` | `30` | The length of a measured benchmark run, in seconds |
| `bench.warmup_secs` | `5` | The warm-up before it, in seconds |
| `bench.parties` | `3` | The parties in an end-to-end benchmark |
| `bench.lane_sweep` | `1,2,4,8,16` | The lane counts of the lane sweep |
| `bench.target_tps` | `10000` | The rate used only for the storage arithmetic of the report |
| `bench.allow_classical_static` | `false` | Whether a `Static` delegation may name a classical algorithm; for the baseline benchmark mode only |
| `bench.floor_ratio_ppm` | `250000` | A throughput measurement passes at this fraction of its committed baseline, in parts per million |
| `sim.steps` | `2000` | Workload steps per simulation seed |
| `sim.parties` | `4` | Parties in the simulation |
| `sim.fault_rate_ppm` | `20000` | The chance per step of an injected fault, in parts per million |
| `sim.soak_seeds` | `10` | The seeds `scripts/soak.sh` runs when it is given no count |
| `domain.label` | `headwater` | The `domain_label` the ordering service writes into its genesis |
| `participant.domains` | `` | The domains a participant follows, as comma-separated `label=url` pairs; empty means the one ordering service at `HW_SEQUENCER_URL` |
| `link.inbound` | `any` | The inbound policy a domain link is written with when none is given: `any` or `pq-only` |
| `reassign.wait_ms` | `5000` | How long a participant waits for an unassign to appear in a batch before it reports the reassignment as pending, in milliseconds |
| `bench.domain_sweep` | `1,2,3` | The domain counts of the scaling measurement |
| `bench.reassign_count` | `400` | The round trips of one reassignment measurement |
| `sim.domains` | `3` | The domains of a simulated network |
| `algs.profile` | `default` | `default` or `cnsa`: the profile whose PROTO section 3 row is the default of every `algs.*` key and of `genesis.version` and the three `genesis.*` lists. A key set explicitly wins over it. Read before every other key |
| `algs.ordering` | `ml-dsa-65` | The ordering service's attestation algorithm: `ml-dsa-65` or `ml-dsa-87` |
| `algs.governance` | `ml-dsa-65` | The algorithm of the governance keys: `ml-dsa-65` or `ml-dsa-87` (which needs a version-2 genesis) |
| `algs.seal` | `x25519+ml-kem-768` | The sealing algorithm: `x25519+ml-kem-768` or `p384+ml-kem-1024` (which needs a version-2 genesis) |
| `genesis.version` | `1` | The genesis version an ordering service writes: `1` or `2` |
| `genesis.root_algs` | `slh-dsa-sha2-128s,ml-dsa-65` | The party-root algorithms a version-2 genesis accepts, as comma-separated names; never empty |
| `genesis.chain_algs` | `p256,ed25519` | The `Chain` lane algorithms a version-2 genesis accepts; may be empty |
| `genesis.static_algs` | `ml-dsa-44` | The `Static` lane algorithms a version-2 genesis accepts; never empty |

## Profiles

`algs.profile` is `default` or `cnsa`. The profile is read first and supplies the default of every `algs.*` key and, for `cnsa`, of `genesis.version` and the three `genesis.*` lists; the TOML file and then the `HW_*` variables are applied over it, so a key set explicitly wins. `cnsa` follows the CNSA suites' signature and key-establishment choices; `H` stays SHA3-256 under both profiles (`22-profiles-and-algorithm-sunset.md`). What a running domain accepts is decided by its genesis, which is written once, and not by the configuration of a participant: a participant reads the genesis and signs and seals by it.

The ordering service refuses to start, naming the key, when the configuration cannot make a genesis: for example when `genesis.version` is `1` and an algorithm that needs version 2 is asked for, or when `genesis.root_algs` is empty. It also refuses a data directory that holds both `genesis.bin` and `genesis2.bin`, or whose key files do not match its genesis. The tests are in `crates/hw-sequencer/tests/start_refusal.rs` and `boot.rs`.

`hw status --participant <url>` prints the height and state digest, then `genesis_version`, `root_algs`, `chain_algs`, `static_algs`, `ordering_alg`, `governance_alg` and `seal_alg`, one `retirement=<alg> at=<time> retired=<bool>` line for each algorithm with a retirement time, and `quantum_day_effective`.

An override for one scenario is a compose file `deploy/scenarios/<id>.compose.yaml`, which `scripts/demo.sh` adds after the topology file when it exists: `deploy/scenarios/S26.compose.yaml` gives each ordering service of the network its own algorithms. S22 and S25 set their keys in `deploy/scenarios/S22.env` and `S25.env`, S25 on the `default` profile with `HW_GENESIS_VERSION=2` and `HW_GENESIS_CHAIN_ALGS=p256,p384`. `scripts/smoke.sh` also brings up `deploy/compose.cnsa.yaml` and checks that each participant reports version 2 and the `cnsa` algorithms, and `scripts/recovery.sh` restarts a participant on it and compares the state digests.

Three debug switches share the `HW_` prefix and are not keys: `HW_DEBUG_QUEUE` makes the sequencer's pre-ordering queue readable and writable (`1` in `deploy/scenarios/S12.env` and nowhere else), `HW_DEBUG_DROP` makes a participant drop a submission it signed, which scenario S7 uses, and `HW_DEBUG_REASSIGN_PAUSE` makes a participant exit with status 75 after an unassign it started (`1` in `deploy/scenarios/S17.env` and nowhere else).

The keys of the network are used as follows. `domain.label` is read by an ordering service when it writes its genesis. `participant.domains` is what makes a participant follow more than one domain. `link.inbound` is only the default of `hw link`; the policy that applies is the one in the link record. `reassign.wait_ms` bounds how long a reassignment is watched before it is reported as pending, and never abandons one. `bench.domain_sweep`, `bench.reassign_count` and `sim.domains` shape measurements and the simulation.

Other variables the services read: `HW_CONFIG` (the TOML file), `HW_DATA_DIR` (where a service keeps its files), `HW_LISTEN` (its listen address), `HW_SEQUENCER_URL` (where a participant, the adversary or the CLI finds the ordering service), `HW_ESCROW_PATH`, `HW_GOVERNANCE_DIR`, `HW_NETWORK` (the `label=url` map `hw link` and `hw governance quantum-day` use), `HW_PARTICIPANT_A_URL`, `HW_PARTICIPANT_B_URL`, `HW_PARTICIPANT_C_URL`, `HW_ADVERSARY_URL` and `HW_ADVERSARY_TAP_LISTEN`.

## HTTP routes

The three services and the tap, each linked to its entry in `docs/api.md`, which has the request and response of every route. A participant that follows several domains needs `?domain=<label or hex id>` on every route that reads or changes one domain, and answers `400` with the labels without it. `GET /v1/domains`, `GET /v1/links` and `GET /v1/reassignments` report what is followed, linked and moved; `POST /v1/reassign` and `POST /v1/reclaim` move a contract and bring a refused one back; the two registration routes carry a party to another domain.

The ordering service:

- [`GET /v1/genesis`](../api.md#get-v1genesis) serves a version-1 genesis and answers `404` on a version-2 domain
- [`GET /v1/genesis2`](../api.md#get-v1genesis2) serves a version-2 genesis and answers `404` on a version-1 domain
- [`POST /v1/submit`](../api.md#post-v1submit) takes a plain envelope, a `Sealed` with content type `application/x-hw-sealed` on a version-1 domain, or a `Sealed2` with `application/x-hw-sealed2` on a version-2 domain; the content type is matched exactly and the other form is refused with `E_ALGORITHM`
- [`GET /v1/batches`](../api.md#get-v1batches)
- [`GET /v1/health`](../api.md#get-v1health)
- [`GET /debug/queue`](../api.md#get-debugqueue), only with `HW_DEBUG_QUEUE`
- [`POST /debug/insert-front`](../api.md#post-debuginsert-front), only with `HW_DEBUG_QUEUE`

A participant:

- [`POST /v1/parties`](../api.md#post-v1parties) takes the optional `root_alg`; `hw party create --root-alg <name>` sends it
- [`POST /v1/parties/{id}/lanes`](../api.md#post-v1partiesidlanes)
- [`GET /v1/parties/{id}/lanes`](../api.md#get-v1partiesidlanes)
- [`POST /v1/parties/{id}/revoke`](../api.md#post-v1partiesidrevoke)
- [`POST /v1/commands`](../api.md#post-v1commands)
- [`POST /v1/authorize`](../api.md#post-v1authorize)
- [`GET /v1/submissions/{id}`](../api.md#get-v1submissionsid)
- [`GET /v1/contracts`](../api.md#get-v1contracts)
- [`GET /v1/evidence/{id}`](../api.md#get-v1evidenceid)
- [`GET /v1/domains`](../api.md#get-v1domains)
- [`GET /v1/links`](../api.md#get-v1links)
- [`GET /v1/parties/{id}/registration`](../api.md#get-v1partiesidregistration)
- [`POST /v1/registrations`](../api.md#post-v1registrations)
- [`POST /v1/reassign`](../api.md#post-v1reassign)
- [`POST /v1/reclaim`](../api.md#post-v1reclaim)
- [`GET /v1/reassignments`](../api.md#get-v1reassignments)
- [`GET /v1/health`](../api.md#get-v1health-1)
- [`GET /debug/held`](../api.md#get-debugheld)

The adversary's control API:

- [`GET /v1/health`](../api.md#get-v1health-2)
- [`GET /v1/observed`](../api.md#get-v1observed)
- [`POST /v1/forge/reuse`](../api.md#post-v1forgereuse)
- [`POST /v1/forge/backdated`](../api.md#post-v1forgebackdated)
- [`POST /v1/forge/delegation`](../api.md#post-v1forgedelegation)
- [`POST /v1/forge/evidence`](../api.md#post-v1forgeevidence)
- [`POST /v1/front-run`](../api.md#post-v1front-run)

The adversary's forwarding tap, which declares no routes of its own:

- [`GET /{path}`](../api.md#get-path)
- [`POST /{path}`](../api.md#post-path)

## Commands

### `hw`

The `hw` binary is the operator's command line. A command that talks to a participant takes `--participant <url>`, and one that talks to the ordering service takes `--sequencer <url>` or reads `HW_SEQUENCER_URL`. A participant may follow several domains; a command that reads or changes one domain then takes `--domain <label or hex id>`.

| Command | What it does |
|---|---|
| `hw party create` | Registers a party with a label on a participant |
| `hw lane create` | Creates lanes for a party: `--kind chain` (default) or `static`, `--count` defaulting to `lane.lanes_per_party` |
| `hw iou issue` | Issues an `Iou`; `--no-wait` prints `submission=<id>` and returns without waiting for the outcome |
| `hw iou transfer` | Transfers an `Iou` to a new owner |
| `hw iou redeem` | Redeems an `Iou` |
| `hw evidence fetch` | Writes the evidence bundle of a sequenced submission to a file |
| `hw evidence verify` | Verifies an evidence bundle offline against `--ordering-pk` and nothing else; the attestation algorithm is the ordering row whose public key has the length of that key, and `--ordering-alg <name>` overrides it (a key of no row's length is a usage error, exit 2) |
| `hw treasury create` | One submission authorized by the treasury party and every member creates a `Treasury` |
| `hw treasury propose` | A member proposes an action |
| `hw treasury approve` | A member approves a proposal |
| `hw treasury execute` | A member executes a proposal that has enough approvals |
| `hw treasury expire` | A member expires a proposal after its deadline |
| `hw governance init` | Writes the governance member key pairs and the threshold, into `--out` or `HW_GOVERNANCE_DIR`; `--if-missing` does nothing when they exist |
| `hw quantum-day schedule` | Signs a `QuantumDay` record with `--sign` member indexes, at `--at` (a record time in microseconds, or `+<ms>` from now), submits it and prints the outcome; `--algs <list>` names the classical algorithms to retire, as names or identifiers, and the default is every classical algorithm the domain accepts |
| `hw contracts` | Lists a participant's active contracts, one line each, filtered by `--template` or `--party` |
| `hw batches` | Lists the ordering service's batches from `--from`, one line each |
| `hw submission` | Prints what a participant knows about a submission id |
| `hw status` | Prints a participant's height and state digest, then the genesis version, the accepted algorithms, each retirement with whether it is in force, and whether a quantum day is effective; with `--sequencer` it prints the ordering service's height |
| `hw link` | Records a peer domain on `--domain`, approved by that domain's members: `--peer` is a genesis file, a sequencer URL or a label of `--network` (or `HW_NETWORK`); `--inbound` defaults to `link.inbound`; `--unlink` records the link as not active; a version-2 peer genesis (a file named `genesis2.bin`, or what a sequencer serves at `GET /v1/genesis2`) is recorded with a `DomainLink2` |
| `hw governance quantum-day` | Submits one `QuantumDay` per domain of `--domains`, all effective at `--effective`, naming `--algs` or by default every classical algorithm that domain accepts, each approved only by its domain's members, whose keys are under `<governance dir>/<label>/` |
| `hw reassign` | Moves `--contract` from `--from` to `--to` as `--party`, watching for at most `reassign.wait_ms`; exits 0 when the assign is accepted, 3 when the contract has left and not arrived (the reassignment id and the code, or `pending`, are printed), 1 otherwise |
| `hw reclaim` | Brings back the contract of a refused `--reassignment` to its source and prints the outcome |
| `hw domains` | Lists the domains a participant follows: label, domain id, height and state digest |
| `hw links` | Lists the links a domain records, each with the algorithm the peer's attestations are made under |
| `hw reassignments` | Lists what has left a domain, what it decided about what arrived, and the participant's reassignment journal |
| `hw party registration` | Writes a party's registration envelope to `--out` |
| `hw register` | Relays a registration envelope, `--relay <file>`, to a domain |
| `hw demo` | Runs scenarios by id or `all`, over HTTP or with `--in-process`; `--list` prints the registered ids; `--transcripts` names the output directory (default `out/transcripts`) |
| `hw tour build` | Resolves the storyboard against one run into `tour.json` |
| `hw tour check` | Checks the storyboard against the claims ledger and the protocol without a run |

`hw demo` writes `<id>.txt`, `<id>.json` and `<id>.norm.txt` for each scenario, and the verdict of a scenario is computed from its assertions and nothing else (`docs/scenarios.md`).

### `hw-bench`

`hw-bench static` (key and signature sizes, primitive timings), `hw-bench inprocess` (in-process throughput and the storage arithmetic), `hw-bench e2e` (end to end over the running compose topology), `hw-bench report` (renders `docs/bench/RESULTS.md` from one results file, or from several runs and their median), `hw-bench digest-sweep` (times `state_digest` against the number of active contracts), `hw-bench evidence` (resolves the evidence slots), `hw-bench check` (compares a results file with `docs/bench/thresholds.toml`), `hw-bench thresholds` (writes the sizes and baselines of a median file into a thresholds file) and `hw-bench median` (reduces several runs of one commit to `median.json`).

### `hw-sim`

`hw-sim run --seed <n>` runs one seed of the deterministic simulation and checks every invariant; `--steps`, `--parties`, `--fault-rate-ppm` and `--domains` override `sim.steps`, `sim.parties`, `sim.fault_rate_ppm` and `sim.domains`. `hw-sim soak` runs many seeds on a pool of threads, half of them on one domain and half on several. A failing run prints its seed and the command that replays it.

## Files on disk

| Service | Path under its data directory | Holds |
|---|---|---|
| Ordering service | `ordering.key` | The ordering attestation key |
| Ordering service | `seal.key` | The sealing secret keys |
| Ordering service | `genesis.bin` | The version-1 genesis record, written at first start; a version-2 genesis is written to `genesis2.bin` instead, and a directory holding both is refused |
| Ordering service | `batches.log` | Every batch it produced, in order; it replays from this on restart |
| Participant | `keystore/root-<party>.key` | A party's root key |
| Participant | `keystore/lane-<delegation>.key` | A lane's seed |
| Participant | `<domain id>/batches.log` | The batches of one domain it has replayed; it catches up from this on restart. A single-domain data directory from 0.2, with `batches.log` at the top, is used as it is |
| Participant | `reassign.journal` | The reassignments it started, appended and flushed before each submission that depends on it (`18-reassignment.md`) |
| Participant | `escrow/escrow.jsonl` | The classical private keys, only when `adversary.escrow` is on and `HW_ESCROW_PATH` does not name another file |
| Governance volume | `member-<i>.key`, `member-<i>.pub`, `threshold` | Each member's seed and public key, and the threshold as text; made by `hw governance init` |

The adversary writes no file. `hw demo` writes its transcripts under its `--transcripts` directory. Everything under `out/` is git-ignored: transcripts, benchmark output, logs, mutation results, evidence and the tour.

## Scripts

| Script | What it does | When to run it |
|---|---|---|
| `scripts/preflight.sh` | Runs every check in order, stops at the first failure and ends with `preflight: PASS` or `preflight: FAIL <step>`; `--quick`, `--full`, `--no-docker`, `--scenarios` and `--bench` select what runs | Before a release, and as the only step of the workflow |
| `scripts/demo.sh` | Runs scenarios over compose, one fresh environment each, on the topology each needs | To see a scenario run on the real topology |
| `scripts/smoke.sh` | Brings the stack up, issues and transfers an `Iou`, and checks that the three participants end on the same state digest; then checks which domains each participant of the network topology follows | After a change to a service or to `deploy/` |
| `scripts/recovery.sh` | Restarts participant b and then the ordering service in the middle of a workload and checks nothing was lost or doubled; then finishes a reassignment across a participant restart and across a stopped target sequencer | After a change to persistence or restart |
| `scripts/soak.sh` | Runs the simulation over many seeds in a release build | After a change to the ledger or to the simulation |
| `scripts/bench.sh` | Runs the benchmarks over compose and writes `out/bench/results.json` and `docs/bench/RESULTS.md`; `--quick` runs short ones into `out/bench/quick/` | To measure, never as a verify step |
| `scripts/evidence.sh` | Exports everything quoted elsewhere into `out/evidence/` from every scenario and three full benchmark runs | When the claims ledger is refreshed |
| `scripts/tour.sh` | Runs the tour's scenarios and a benchmark, then `hw tour build` | To produce `out/tour/tour.json` |
| `scripts/mutants.sh` | Mutation testing over the pure crates; `--list` counts, `--check` re-runs the recorded kills | After a change to the ledger's rules |
| `scripts/bless-transcripts.sh` | Regenerates the golden transcripts under `docs/transcripts/` and prints the diff; the only writer of that directory | Only when a transcript is meant to change |
| `scripts/check-vectors.sh` | Checks every committed test vector against the published one; `--offline` checks only the committed hashes | After a change to `crates/hw-crypto/tests/vectors/` |
| `scripts/check-docs.sh` | Parses every Mermaid block of the documentation | After editing a diagram |
| `scripts/check-headers.sh` | Fails if a `.rs` file lacks the SPDX line | Part of every verify |
| `scripts/check-deps.sh` | Checks the dependency direction and that no cryptographic crate is named outside `crates/hw-crypto/` | Part of every verify |

Every script fails when it finds nothing to check, and the ones that start compose take the stack down with `down -v` on the way out, whatever the exit status.
