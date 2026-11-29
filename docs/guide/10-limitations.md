# Limitations

This page lists what this proof of concept does not do, most serious first, and says for each what a production system would need. It expands `PROTO §13` (what the profile leaves out), the open consequences of `PROTO §11` (sealed submissions) and `PROTO §9` (the quantum day), and the non-goals of the first release. It states no rule. Where a limitation has a row in `docs/CLAIMS.md`, the row's id is given.

## Ranked limitations

| # | limitation | `PROTO §13` wording | claim | what a production system would need |
| --- | --- | --- | --- | --- |
| 1 | The ordering trust model | "a single ordering operator with no fault tolerance" | `C-33`, `C-38` | An ordering service that several independent operators run with agreement among them, so that no one operator is trusted for liveness or sees a revealed key before it is ordered. |
| 2 | No formal proof | "no formal security proof" | `C-37` | A written security proof of the whole construction against a stated adversary model, reviewed independently. |
| 3 | No payload confidentiality | "no payload confidentiality (every participant sees every contract)" | `C-35` | Encryption of contract state per recipient, with a key schedule and a plan for the larger ciphertexts it needs. |
| 4 | No cross-domain guarantees | "no cross-domain reassignment" | `C-36` | A protocol for moving a contract between ledger domains without a gap in authority. |
| 5 | No root key life cycle | "no root rotation or recovery" | `C-34` | Rotation, recovery and revocation of a root key, including what happens to its lanes and contracts. |
| 6 | Single-use key derivation in hardware | none | none | Measurement of lane key derivation inside hardware security modules at volume. |
| 7 | Governance | none | none | A policy for who holds governance keys and who picks the quantum day. |
| 8 | Scale | none | none | A lane table and a state store sized for a large number of parties. |

### 1. The ordering trust model

There is one ordering service. It assigns record time, so it decides which of two competing submissions comes first, and it is trusted for liveness: if it stops, nothing is sequenced. Sealing a submission (`PROTO §11`) hides the revealed key from a network observer, but the ordering service decrypts before ordering, so it sees the key first. `PROTO §11` says this gap is deliberate and demonstrated by scenario S12.

In S12 a dishonest ordering operator with a fast machine wins the race against an honest submission when its key recovery time is below the batch interval (`C-38`). This build does not defend against that, and the scenario passes by showing the attack succeed. It is the documented limitation, not a defect. The configuration keys that govern the race are `adversary.tau_ms` and `batch.interval_ms`. A production system needs ordering that no single operator controls, or a scheme in which the operator cannot read a key before the order is fixed.

### 2. No formal security proof

The design has a security argument with stated assumptions, not a proof (`C-37`). The argument is in the protocol's own text and in the scenarios that exercise it. Tests check that each numbered rule rejects what it should; they are not a proof that the rules together are sufficient. A production system needs a proof of the construction as a whole, covering the lane commitments, the delegation, the record-time rule and the cutover, together with review of the implementation of every scheme.

### 3. No payload confidentiality

Every participant receives every contract, and sealed submissions are the only encryption (`C-35`). A sealed submission as built carries one `x25519_ephemeral` of 32 bytes and one ML-KEM-768 ciphertext of 1088 bytes (`hw_types::genesis::MLKEM_CT_LEN`, the length `hw_crypto` seals with), and it is addressed to the ordering service only.

Confidentiality of contract state would need the same hybrid exchange once per recipient per view, so the bill is at least one 1088-byte ciphertext for each recipient of each view of each contract, on top of the payload. That cost grows with the number of parties and views, not with the number of transactions alone. The post-quantum half of the exchange is the more urgent half: a recorded ciphertext can be attacked later, so a confidentiality scheme that is only classical loses its secrecy retroactively, while a classical signature that was never reused loses nothing already spent. This is the same recorded-now, attacked-later threat as in `01-problem.md`, applied to secrecy rather than to authenticity.

### 4. No cross-domain guarantees

The ledger has one domain, identified by the genesis record (`PROTO §12`). There is no way to move a contract to another domain, and nothing relates two domains (`C-36`). A production system needs a protocol for reassignment that keeps authority continuous and says which domain's record time governs.

### 5. No root key life cycle

A lost or exposed root key has no remedy in this design as built (`C-34`). There is no rotation, no recovery and no guardian. Every lane delegation and every contract that names the party depends on the root key staying secret and available. A production system needs a way to replace a root key while keeping the party's contracts and lanes, and a recovery path that does not depend on the lost key.

### 6. Key derivation in hardware

A lane is a chain of single-use keys that the participant derives from a seed. This build derives them in software, with keys in files in the containers. Whether a hardware security module can derive and hold single-use keys at ledger volume has not been measured, and no claim here depends on it. A production system needs that measurement before it commits to the design.

### 7. Governance

The quantum day (`PROTO §9`) has a mechanism: governance members, listed in the genesis record, approve a date, and the ledger moves classical lanes to post-quantum ones at it. There is no policy. Nothing says who holds the member keys, how many must agree beyond the configured threshold, how a member is replaced, or who chooses the date and on what evidence. A production system needs that policy and a procedure for governance key custody.

### 8. Scale

The demonstration has three participants and one party each. Nothing in it says how a lane table behaves for a million parties, how large the state grows, or how the ordering service's throughput holds up. The throughput figures in `C-19` and `C-20` come from one machine and one ordering node and are not production numbers. A production system needs measurements at its own scale.

## Non-goals of the first release

These are not covered by the ranking above.

| non-goal | what a production system would need |
| --- | --- |
| A contract language, interpreter or virtual machine. Templates are written in Rust. | A language or VM for contracts, with a review of how a template's choices are authorized. |
| Hardware security module integration. Keys live in files inside the containers. | Keys held in hardware and a signing interface that never exposes them (see item 6). |
| A web interface. The command line and the transcripts are the interface. | A user interface and the authentication that goes with it. |
| Production hardening: authentication on the HTTP interfaces, rate limiting, a review of dependencies for constant-time behaviour, and storage beyond an append-only batch log. | Authenticated and rate-limited interfaces, a dependency review, and durable replicated storage. |
| A Merkle-tree variant of delegation. It is measured only as arithmetic in the benchmark report and is not built. | A built and measured variant, if its saving over one signed delegation per lane is wanted. |
