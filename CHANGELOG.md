# Changelog

## [0.2.0]

Breaking: no

- Hardening flight: every manual check of 0.1 replaced by an automated one; no protocol rule changed
- `scripts/preflight.sh`: the single verification entry point, with an exit contract tested against stub programs.
- The GitHub workflow is reduced to one `./scripts/preflight.sh` step and stays on-demand only.
- One HTTP timeout function (`hw_sequencer::boot::http_timeout`) replaces four copies of the formula; the adversary retry loop is pinned by a test.
- Three automated checks replace manual ones: spike versions against `Cargo.lock`, PROTO section 3 sizes against `hw-crypto`, PROTO section 13 limitations against the README.
- Vector provenance: every vector directory has a `SOURCE.toml` (upstream URL and SHA-256, ids, hash of the extract); `extract.py` regenerates the files and `scripts/check-vectors.sh` re-fetches and compares them (`preflight.sh` runs it, offline under `--quick`).
- Structured and normalised transcripts: each scenario writes `<id>.json` and `<id>.norm.txt` beside its text, with typed measured values; the normalised in-process and compose transcripts are compared with golden files under `docs/transcripts/`, written only by `scripts/bless-transcripts.sh`.
- Assertion ids and negative controls: every `Expect:` line of `docs/scenarios.md` (44) has an id `S<n>-E<k>` and a test that alters one value behind a `Tamper` environment and checks that exactly that assertion fails.
- Mutation pass: `scripts/mutants.sh` (cargo-mutants 27.1.0) and `docs/testing/mutants.md`; the survivors of the restricted pass are killed by new tests or classified, and `mutants.sh --check` runs under `preflight.sh --full`.

## [0.1.0]

Breaking: no

- Phase 0: Cargo workspace, canonical encoder, identifiers, records and `Config`; every signature scheme behind a trait in `hw-crypto` (ML-DSA, SLH-DSA, P-256, Ed25519, hybrid seal, Falcon for benchmarks).
- Phase 1: pure `hw-ledger` with state digest, record builders, registration, delegations, batch Merkle tree, evidence bundles and the submission pipeline; scenarios S1 to S5 as in-process tests.
- Phase 2: `hw-contracts` templates, `hw-sequencer` and `hw-participant` services, the `hw` CLI, demo framework with honest transcripts, scenarios S1 to S7, compose topology and `demo.sh`; lane count, lifetime and window tuned.
- Phase 3: quantum day records and rule 11, `Proposal` and `Treasury` templates, static lanes, governance and treasury CLI, scenarios S8 to S10.
- Phase 4: `hw-adversary`, scenarios S11 and S12, `hw-bench` with a committed full run, README and the pipelining spike.
