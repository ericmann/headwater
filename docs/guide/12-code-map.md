# Code map

This page maps the repository to the protocol: each of the ten crates with what it is responsible for, its entry points and what it may import, the dependency graph of the crates, and a table that gives, for every numbered section of `docs/protocol.md` (`PROTO §1` to `PROTO §16`), the file and the function that implement it. It explains no protocol rule; the rules are in `docs/protocol.md`, and the pages of this guide say how to read them.

## Crates

The workspace is `crates/*`. Dependencies go one way: `hw-types` is imported by everything and imports no workspace crate, the cryptography crate and the contracts crate import only `hw-types`, the ledger imports those three, and the binaries import the ledger.

| Crate | Responsibility | Entry points | May import |
|---|---|---|---|
| `crates/hw-types/` | The vocabulary: identifiers, algorithm ids, domain-separation tags, the canonical encoding, every record, batch and genesis structure, the rejection codes and the configuration | `canon::Writer`, `canon::Reader`, `alg::AlgId`, `tags::ALL`, `reject::Reject`, `reject::Outcome`, `records::Envelope`, `batch::Batch`, `genesis::Genesis`, `config::Config` | no workspace crate |
| `crates/hw-crypto/` | The only crate that names a cryptographic library: hashing, the root, lane and seal schemes behind traits, the single-use key derivation | `hash::h`, `registry::root_scheme`, `registry::lane_scheme`, `registry::seal`, `lane_key::derive_lane_key`, `lane_key::commit`, `random` | `hw-types` |
| `crates/hw-contracts/` | The template trait, the registry and the authority-set interpreter, and the built-in templates `Iou`, `Treasury`, `Proposal` and `Swap` | `template::Template`, `template::Choice`, `registry::Registry`, `interpreter::interpret` | `hw-types` |
| `crates/hw-ledger/` | The pure ledger: state, every validity rule, batches, the Merkle tree, evidence and the client-side signing helpers. It reads no clock and no randomness | `apply::apply`, `batch::build_batch`, `batch::verify_and_replay`, `evidence::verify_evidence`, `digest::state_digest`, `build` | `hw-types`, `hw-crypto`, `hw-contracts` |
| `crates/hw-sequencer/` | The ordering service as a library and a binary: it queues envelopes, assigns record time, builds and attests batches, logs them and serves them over HTTP. It decides no validity | `core::Sequencer`, `boot::load_config`, `clock`, `log::BatchLog`, `http` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger` |
| `crates/hw-participant/` | The only process that holds root keys and lane seeds: it signs, submits, replays every batch and runs the holder rule. A library and a binary | `node::Participant`, `lanes`, `keystore::Keystore`, `link::SequencerLink`, `escrow::EscrowSink`, `api::router` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger`, `hw-sequencer` |
| `crates/hw-cli/` | The `hw` binary: operator commands, the multi-party and governance helpers, the scenarios of `docs/scenarios.md` and the tour | `commands`, `client::ParticipantApi`, `governance`, `multiparty`, `demo`, `tour` | all of the above and `hw-adversary` |
| `crates/hw-adversary/` | The simulated adversary: escrow reader, observation, forgeries, the forwarding tap and the front-run. It never names the participant crate or its keystore | `api::router`, `escrow::EscrowReader`, `forge`, `frontrun::front_run`, `tap::Tap` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger`, `hw-sequencer` |
| `crates/hw-bench/` | The benchmark binary: sizes, primitive timings, in-process and end-to-end throughput, the report and the threshold check | `sizes`, `primitives`, `inprocess`, `e2e`, `report`, `check` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger`, `hw-participant`, `hw-cli` |
| `crates/hw-sim/` | The deterministic simulation: a seeded workload, injected faults and invariant checks against an in-memory network | `runner::run`, `world::World`, `workload::Generator`, `faults`, `invariants`, `oracle` | `hw-types`, `hw-crypto`, `hw-contracts`, `hw-ledger`, `hw-sequencer`, `hw-participant` |

Rules about these boundaries are checked: `scripts/check-deps.sh` checks the direction and that no cryptographic crate is named outside `crates/hw-crypto/`, and a line-pattern constraint keeps clocks, randomness, hash collections and the file system out of `hw-types`, `hw-ledger` and `hw-contracts`. `hw_ledger::apply` is the only place a validity decision is made: the sequencer and the participant call it and re-implement no rule.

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

Section 13 has no code of its own. The test named in the last row checks that every limitation of `PROTO §13` is stated in the README.

## Other places worth knowing

- The scenarios are `crates/hw-cli/src/demo/` (one file per scenario), registered in `crates/hw-cli/src/demo/mod.rs`, with transcripts in `crates/hw-cli/src/demo/transcript.rs` and the golden ones under `docs/transcripts/`.
- The configuration, with every default, is `crates/hw-types/src/config.rs` and nowhere else. The names of the environment variables that the CLI reads are in `crates/hw-cli/src/envnames.rs`.
- Tests are in the `tests/` directory of each crate. A test for a numbered rule is named after it: `rule_6_1_05_…`, `rule_4_2_…`, `rule_4_3_…`, `rule_9_…`.
- The guide's own checks are `crates/hw-cli/tests/guide.rs`.
