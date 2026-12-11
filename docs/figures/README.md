# Figures

Standalone Mermaid sources, one diagram per file, each written to be read on a printed page without the text around it. The facts in them are those of `docs/protocol.md` and the guide under `docs/guide/`.

| Source | What it shows | Guide page |
|---|---|---|
| `network-topology.mmd` | Three domains, the participants that follow each and the links between them | `17-domains-and-links.md` |
| `algorithm-sunset.mmd` | One domain retiring `p256` while `p384` stays in service | `22-profiles-and-algorithm-sunset.md` |
| `identity-and-lanes.mmd` | One root key, a lane per domain and the hash-committed key chain of one of them | `04-identity-and-lanes.md` |
| `submission-lifecycle.mmd` | One submission from its signature through ordering and attestation to replay | `06-ordering-and-evidence.md` |
| `reassignment.mmd` | The unassign and assign of a contract, and the reclaim after a refusal | `18-reassignment.md` |
| `accumulating-authorization.mmd` | A 2-of-3 proposal collecting one approval per transaction, and renewal | `20-accumulating-authorization.md` |
| `quantum-day-staggered.mmd` | A move into a domain past its quantum day from one that has none, refused and then repeated on static lanes | `19-quantum-day-across-domains.md` |

Each source has at most twelve nodes or seven participants, labels of at most five words, and no styling, so no colour carries meaning and nothing depends on a dark background. `crates/hw-cli/tests/check_docs_script.rs` checks the size rules and `./scripts/check-docs.sh` parses every source.

## Rendering

`./scripts/figures.sh` renders every source to `out/figures/<name>.pdf` and `out/figures/<name>.png`, with the `mermaid-cli` image that `scripts/check-docs.sh` pins. The pinned image writes PDF itself, so no conversion step is needed: the PDF is vector, with the page fitted to the diagram. The PNG has a white background and is scaled up until it is at least 2000 pixels wide. `./scripts/evidence.sh` runs the script and copies the results to `out/evidence/figures/`.
