# Code map

This page maps the repository to the protocol: each of the ten crates with what it is responsible for, its entry points and what it may import, the dependency graph of the crates, and a table that gives, for every numbered section of `docs/protocol.md` (`PROTO §1` to `PROTO §16`), the file and the function that implement it. It explains no protocol rule; the rules are in `docs/protocol.md`, and the pages of this guide say how to read them.

## Crates

The workspace is `crates/*`. Dependencies go one way: `hw-types` is imported by everything and imports no workspace crate, the cryptography crate and the contracts crate import only `hw-types`, the ledger imports those three, and the binaries import the ledger.

| Crate | Responsibility | Entry points | May import |
|---|---|---|---|
| `crates/hw-types/` | The vocabulary: identifiers, algorithm ids, domain-separation tags, the canonical encoding, every record, batch and genesis structure (both genesis versions and the `DomainParams` view), the rows, roles and profiles of the algorithm table, the rejection codes and the configuration | `canon::Writer`, `canon::Reader`, `alg::AlgId`, `tags::ALL`, `reject::Reject`, `reject::Outcome`, `records::Envelope`, `batch::Batch`, `genesis::Genesis`, `genesis::Genesis2`, `genesis::DomainParams`, `alg::Profile`, `config::Config` | no workspace crate |
| `crates/hw-crypto/` | The only crate that names a cryptographic library: hashing, the root, lane and seal schemes behind traits, the single-use key derivation | `hash::h`, `registry::root_scheme`, `registry::lane_scheme`, `registry::seal`, `registry::seal2`, `registry::attestor`, `registry::verify_attestation`, `registry::governance_scheme`, `lane_key::derive_lane_key`, `lane_key::commit`, `random` | `hw-types` |
| `crates/hw-contracts/` | The template trait, the registry and the authority-set interpreter, and the built-in templates `Iou`, `Treasury`, `Proposal` and `Swap` | `template::Template`, `template::Choice`, `registry::Registry`, `interpreter::interpret` | `hw-types` |
| `crates/hw-ledger/` | The pure ledger: state, every validity rule, batches, the Merkle tree, evidence domain links, reassignment, and the client-side signing helpers. It reads no clock and no randomness | `apply::apply`, `batch::build_batch`, `batch::verify_and_replay`, `evidence::verify_evidence`, `digest::state_digest`, `links::apply_domain_link`, `reassign::interpret`, `build` | `hw-types`, `hw-crypto`, `hw-contracts` |
| `crates/hw-sequencer/` | The ordering service as a library and a binary: it queues envelopes, assigns record time, builds and attests batches, logs them and serves them over HTTP. It decides no validity | `core::Sequencer`, `boot::load_config`, `clock`, `log::BatchLog`, `http` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger` |
| `crates/hw-participant/` | The only process that holds root keys and lane seeds: it signs, submits, replays every batch and runs the holder rule, for each domain it follows, and it drives reassignments. A library and a binary | `node::Participant`, `domains::Domains`, `reassign` (with `reassign::journal`), `lanes`, `keystore::Keystore`, `link::SequencerLink`, `escrow::EscrowSink`, `api::router` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger`, `hw-sequencer` |
| `crates/hw-cli/` | The `hw` binary: operator commands, the multi-party and governance helpers, the scenarios of `docs/scenarios.md` and the tour | `commands`, `network`, `client::ParticipantApi`, `governance`, `multiparty`, `demo`, `tour` | all of the above and `hw-adversary` |
| `crates/hw-adversary/` | The simulated adversary: escrow reader, observation, forgeries, the forwarding tap and the front-run. It never names the participant crate or its keystore | `api::router`, `escrow::EscrowReader`, `forge`, `frontrun::front_run`, `tap::Tap` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger`, `hw-sequencer` |
| `crates/hw-bench/` | The benchmark binary: sizes, primitive timings, in-process and end-to-end throughput, reassignment sizes and round trips, domain scaling, accumulating-authorization rounds, the report and the threshold check | `sizes`, `primitives`, `inprocess`, `e2e`, `reassign_sizes`, `reassign`, `domain_scaling`, `accumulating`, `report`, `check` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger`, `hw-participant`, `hw-cli` |
| `crates/hw-sim/` | The deterministic simulation: a seeded workload, injected faults and invariant checks against an in-memory network of one or several domains | `runner::run`, `world::World`, `workload::Generator`, `faults`, `invariants`, `oracle` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger`, `hw-sequencer`, `hw-participant` |

Rules about these boundaries are checked: `scripts/check-deps.sh` checks the direction and that no cryptographic crate is named outside `crates/hw-crypto/`, and a line-pattern constraint keeps clocks, randomness, hash collections and the file system out of `hw-types`, `hw-ledger` and `hw-contracts`. `hw_ledger::apply` is the only place a validity decision is made: the sequencer and the participant call it and re-implement no rule.

The schemes added for 0.4 sit beside the earlier ones in `crates/hw-crypto/src/`: P-384 lanes in `ecdsa_p384.rs`, the version-2 sealing schemes in `seal2.rs`, and the larger ML-DSA parameter set in `mldsa.rs`. Which schemes a role may use is a question for `crates/hw-types/src/alg.rs`, and which of them a domain accepts is a question for `DomainParams`; the other crates ask those two and name no algorithm of their own.

## Dependency graph

```mermaid
flowchart BT
  types["hw-types"]
  crypto["hw-crypto"]
  contracts["hw-contracts"]
  ledger["hw-ledger"]
  seq["hw-sequencer"]
  part["hw-participant"]
  adv["hw-adversary"]
  cli["hw-cli"]
  bench["hw-bench"]
  sim["hw-sim"]
  crypto --> types
  contracts --> types
  ledger --> types
  ledger --> crypto
  ledger --> contracts
  seq --> ledger
  part --> ledger
  part --> seq
  adv --> ledger
  adv --> seq
  cli --> part
  cli --> seq
  cli --> adv
  bench --> part
  bench --> cli
  sim --> part
  sim --> seq
```

An arrow points at a crate that the one it leaves imports directly. Every crate also imports `hw-types`, which the graph leaves out below the ledger.

## Where each protocol section is implemented

Each row names the file and one function in it that carries the section. Several sections are spread over more than one function; the row names the one to start reading at.

For `PROTO §14` to `PROTO §16` the ledger side is two files: `crates/hw-ledger/src/links.rs` records peers, and `crates/hw-ledger/src/reassign.rs` runs the three reassignment commands and keeps `outbound` and `inbound`. Everything that moves a contract on a party's behalf is outside the ledger, in `crates/hw-participant/src/reassign/`, and decides nothing. Some rows name the function that makes a stated property true rather than one that implements a rule: the trust of `PROTO §14.3` is where a peer's attestation is taken as proof, and `PROTO §15.5` is where the participant picks up what was left in transit by its own restart.

| PROTO section | file | function |
|---|---|---|
| 1 Notation: the hash `H` and its domain tags | `crates/hw-crypto/src/hash.rs` | `h` |
| 2 Canonical encoding | `crates/hw-types/src/canon.rs` | `bytes` |
| 3 Algorithms | `crates/hw-crypto/src/registry.rs` | `root_scheme` |
| 4 Identity and delegations | `crates/hw-ledger/src/identity.rs` | `apply_delegation` |
| 4.1 Party registration | `crates/hw-ledger/src/identity.rs` | `apply_registration` |
| 4.2 Delegation | `crates/hw-ledger/src/identity.rs` | `apply_delegation` |
| 4.3 Revocation | `crates/hw-ledger/src/identity.rs` | `apply_revocation` |
| 4.4 Lane state | `crates/hw-ledger/src/submission.rs` | `apply_submission` |
| 4.5 Single-use keys | `crates/hw-crypto/src/lane_key.rs` | `derive_lane_key` |
| 5 Commands and submissions | `crates/hw-types/src/records.rs` | `signing_preimage` |
| 6 Validation | `crates/hw-ledger/src/apply.rs` | `apply` |
| 6.1 Submission rules, in order | `crates/hw-ledger/src/submission.rs` | `apply_submission` |
| 6.2 Pipelining and the holder rule | `crates/hw-participant/src/lanes.rs` | `reanchor` |
| 6.3 Rejection codes | `crates/hw-types/src/reject.rs` | `from_code` |
| 7 Record time | `crates/hw-sequencer/src/core.rs` | `tick` |
| 8 Batches, attestations and evidence | `crates/hw-ledger/src/batch.rs` | `build_batch` |
| 8 Replay and divergence | `crates/hw-ledger/src/batch.rs` | `verify_and_replay` |
| 8 Evidence bundles | `crates/hw-ledger/src/evidence.rs` | `verify_evidence` |
| 8 The Merkle tree | `crates/hw-ledger/src/merkle.rs` | `merkle_root` |
| 9 Quantum day | `crates/hw-ledger/src/quantum_day.rs` | `apply_quantum_day` |
| 10 Contracts and authorization | `crates/hw-contracts/src/interpreter.rs` | `interpret` |
| 10 The state digest | `crates/hw-ledger/src/digest.rs` | `state_digest` |
| 11 Sealed submissions | `crates/hw-crypto/src/hybrid_seal.rs` | `seal` |
| 12 Genesis | `crates/hw-ledger/src/hashes.rs` | `domain_id` |
| 12 Genesis, version 2: `DomainParams` | `crates/hw-types/src/genesis.rs` | `params` |
| 6.3 `E_ALGORITHM`: the algorithm checks | `crates/hw-ledger/src/identity.rs` | `delegation_alg_ok` |
| 9 Retirement of one algorithm | `crates/hw-ledger/src/quantum_day.rs` | `retired_at` |
| 9 The quantum day is effective | `crates/hw-ledger/src/quantum_day.rs` | `quantum_day_effective` |
| 14.2 `DomainLink2` | `crates/hw-ledger/src/links.rs` | `apply_domain_link2` |
| 13 What this profile leaves out | `crates/hw-cli/tests/readme.rs` | `readme_states_every_protocol_section_13_limitation` |
| 14 Domains and links | `crates/hw-ledger/src/links.rs` | `apply_domain_link` |
| 14.1 A network is a set of linked domains | `crates/hw-ledger/src/hashes.rs` | `domain_id` |
| 14.2 Domain links | `crates/hw-ledger/src/links.rs` | `check` |
| 14.3 What a link means | `crates/hw-ledger/src/reassign.rs` | `proven_unassign` |
| 15 Reassignment | `crates/hw-ledger/src/reassign.rs` | `interpret` |
| 15 The reassignment orchestrator | `crates/hw-participant/src/reassign/mod.rs` | `step_reassignments` |
| 15.1 Unassign, on the source | `crates/hw-ledger/src/reassign.rs` | `unassign` |
| 15.2 Assign, on the target | `crates/hw-ledger/src/reassign.rs` | `assign` |
| 15.3 Reclaim, on the source | `crates/hw-ledger/src/reassign.rs` | `reclaim` |
| 15.4 Why this is safe | `crates/hw-ledger/src/reassign.rs` | `proves_refusal` |
| 15.5 In transit | `crates/hw-participant/src/reassign/mod.rs` | `resume_reassignments` |
| 16 Quantum day across domains | `crates/hw-ledger/src/reassign.rs` | `post_quantum_here` |

The rows for `DomainParams`, `E_ALGORITHM`, retirement, the effective quantum day and `DomainLink2` are the 0.4 additions: each starts where a domain's algorithm set is read or enforced. Both genesis versions produce a `DomainParams`, and the ledger reads only that. `delegation_alg_ok` is the delegation check; the registration check is in `apply_registration`. `retired_at` is what rule 11, a new `Chain` delegation and step 6 of an assign ask, and `quantum_day_effective` is true once every accepted classical algorithm is retired. See `22-profiles-and-algorithm-sunset.md`.

Section 13 has no code of its own. The test named in the last row checks that every limitation of `PROTO §13` is stated in the README.

## Other places worth knowing

- A participant's view of several domains is `crates/hw-participant/src/domains.rs`: one node per domain over one shared keystore.
- Who may move a contract is `Template::reassigners` in `crates/hw-contracts/src/template.rs`; the `Swap` template is `crates/hw-contracts/src/swap.rs`.
- The network scenarios run against `NetEnv` (`crates/hw-cli/src/demo/net_env.rs`), in process (`net_inproc.rs`) or over `deploy/compose.network.yaml` (`net_http_env.rs`).
- The scenarios are `crates/hw-cli/src/demo/` (one file per scenario), registered in `crates/hw-cli/src/demo/mod.rs`, with transcripts in `crates/hw-cli/src/demo/transcript.rs` and the golden ones under `docs/transcripts/`.
- The configuration, with every default, is `crates/hw-types/src/config.rs` and nowhere else. The names of the environment variables that the CLI reads are in `crates/hw-cli/src/envnames.rs`.
- Tests are in the `tests/` directory of each crate. A test for a numbered rule is named after it: `rule_6_1_05_…`, `rule_4_2_…`, `rule_4_3_…`, `rule_9_…`, and for the network `link_rule_…`, `unassign_step_…`, `assign_step_…`, `reclaim_step_…`.
- The guide's own checks are `crates/hw-cli/tests/guide.rs`.
