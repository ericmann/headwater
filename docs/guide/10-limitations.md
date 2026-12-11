# Limitations

This page lists what this proof of concept does not do, most serious first, and says for each what a production system would need. It expands `PROTO §13` (what the profile leaves out), the open consequences of `PROTO §11` (sealed submissions), `PROTO §9` (the quantum day), `PROTO §14.3` (what a link means), `PROTO §15.5` (in transit) and `PROTO §16` (what a sunset does across a link), and the non-goals of the first release. It states no rule. Where a limitation has a row in `docs/CLAIMS.md`, the row's id is given.

## Ranked limitations

| # | limitation | `PROTO §13` wording | claim | what a production system would need |
| --- | --- | --- | --- | --- |
| 1 | The ordering trust model | "a single ordering operator per domain with no fault tolerance" | `C-33`, `C-38` | An ordering service that several independent operators run with agreement among them, so that no one operator is trusted for liveness or sees a revealed key before it is ordered. |
| 2 | No formal proof | "no formal security proof" | `C-37` | A written security proof of the whole construction against a stated adversary model, reviewed independently. |
| 3 | A peer's history is not verified | "no way to verify a peer domain's history beyond its ordering attestation" | `C-54` | A way for a domain to check that what a peer attests followed from the peer's rules. |
| 4 | No payload confidentiality | "no payload confidentiality (every participant of a domain sees every contract on it)" | `C-35` | Encryption of contract state per recipient, with a key schedule and a plan for the larger ciphertexts it needs. |
| 5 | A contract can be stuck in transit | "no recovery for a contract left in transit by an unlinked or unavailable target" | `C-55` | A recovery rule that stays safe without comparing two domains' clocks. |
| 6 | No root key life cycle | "no root rotation or recovery" | `C-34` | Rotation, recovery and revocation of a root key, including what happens to its lanes and contracts. |
| 7 | No ordering key life cycle | "no rotation of a domain's ordering key" | `C-56` | Rotation of the ordering key, and a way for every peer's link to follow it. |
| 8 | The hash does not widen with the profile | "a hash `H` fixed at 256 bits whatever the profile, so identifiers and commitments do not reach the hash strength the CNSA suites name" | `C-110` | A wider hash, which changes every identifier, and a way to move an existing ledger to it. |
| 9 | A sunset does not reach a peer's unassignment | "an algorithm sunset on a target domain that does not look at which classical algorithm authorized an unassignment elsewhere" | `C-111` | A rule, and the evidence it needs, for a target to judge which algorithm authorized a move on the source. |
| 10 | A root cannot follow its party | none | `C-109` | A way to migrate a party from one root algorithm to another. |
| 11 | Single-use key derivation in hardware | none | none | Measurement of lane key derivation inside hardware security modules at volume. |
| 12 | Governance | none | none | A policy for who holds governance keys, who picks a quantum day and which peers are linked. |
| 13 | Reassignment bookkeeping grows | "no pruning of reassignment bookkeeping" | `C-57` | A rule for when an `inbound` or `outbound` entry can be dropped without allowing a replay. |
| 14 | A rejected assign is not sent again | none | `C-112` | A participant, or an operator tool, that resubmits an undecided move after the cause of a rejection is repaired. |
| 15 | Scale | none | none | A lane table and a state store sized for a large number of parties. |

### 1. The ordering trust model

There is one ordering service in each domain. It assigns record time, so it decides which of two competing submissions comes first, and it is trusted for liveness: if it stops, nothing is sequenced. Sealing a submission (`PROTO §11`) hides the revealed key from a network observer, but the ordering service decrypts before ordering, so it sees the key first. `PROTO §11` says this gap is deliberate and demonstrated by scenario S12.

In S12 a dishonest ordering operator with a fast machine wins the race against an honest submission when its key recovery time is below the batch interval (`C-38`). This build does not defend against that, and the scenario passes by showing the attack succeed. It is the documented limitation, not a defect. The configuration keys that govern the race are `adversary.tau_ms` and `batch.interval_ms`. A production system needs ordering that no single operator controls, or a scheme in which the operator cannot read a key before the order is fixed.

### 2. No formal security proof

The design has a security argument with stated assumptions, not a proof (`C-37`). The argument is in the protocol's own text and in the scenarios that exercise it. Tests check that each numbered rule rejects what it should; they are not a proof that the rules together are sufficient. A production system needs a proof of the construction as a whole, covering the lane commitments, the delegation, the record-time rule and the cutover, together with review of the implementation of every scheme.

### 3. A peer's history is not verified

A domain accepts, as fact, what a linked peer's ordering key attests (`PROTO §14.3`). It does not replay the peer's history. A peer whose ordering operator is dishonest can attest an unassignment that its own rules should have rejected, and the contract that arrives is accepted (`C-54`). A participant connected to both domains can detect this by replaying the peer; the protocol does not require it. The only control is the choice of which peers to link, and the guarantee that a contract is never active twice holds only while both ordering keys are honest (`PROTO §15.4`). A production system needs a way to audit a peer, or a proof the target can check that the peer applied its rules.

### 4. No payload confidentiality

Every participant of a domain receives every contract on it, and sealed submissions are the only encryption (`C-35`). What a network of domains adds is only that a participant receives the domains it follows and no others. A sealed submission as built carries one `x25519_ephemeral` of 32 bytes and one ML-KEM-768 ciphertext of 1088 bytes (`hw_types::genesis::V1_KEM_CT_LEN`, the length `hw_crypto` seals with), and it is addressed to the ordering service only. A `Sealed2` under the `cnsa` profile carries a 49-byte P-384 point and an ML-KEM-1024 ciphertext of 1568 bytes.

Confidentiality of contract state would need the same hybrid exchange once per recipient per view, so the bill is at least one 1088-byte ciphertext for each recipient of each view of each contract, on top of the payload. That cost grows with the number of parties and views, not with the number of transactions alone. The post-quantum half of the exchange is the more urgent half: a recorded ciphertext can be attacked later, so a confidentiality scheme that is only classical loses its secrecy retroactively, while a classical signature that was never reused loses nothing already spent. This is the same recorded-now, attacked-later threat as in `01-problem.md`, applied to secrecy rather than to authenticity.

### 5. A contract can be stuck in transit

Between an accepted unassign and its assign a contract is active nowhere. If the target has unlinked the source, or is unavailable, it stays that way until the link returns, and nothing brings it home: a reclaim needs proof that the target refused, and a target that does not answer refuses nothing (`PROTO §15.5`, `C-55`). There is no timeout, because a timeout would compare two domains' clocks. Scenario S21 shows the limitation and passes by showing the contract stuck; it is not a defect and nothing in this build removes it. A production system needs a recovery path that the two domains can agree on without a shared clock.

### 6. No root key life cycle

A lost or exposed root key has no remedy in this design as built (`C-34`). There is no rotation, no recovery and no guardian. Every lane delegation and every contract that names the party depends on the root key staying secret and available. A production system needs a way to replace a root key while keeping the party's contracts and lanes, and a recovery path that does not depend on the lost key.

### 7. No ordering key life cycle

A domain's ordering public key is in its genesis, and the domain's id is the hash of the genesis (`PROTO §12`), so there is no way to change the key and keep the domain (`C-56`). Every peer that linked it holds that key. A lost key stops the domain; an exposed one lets its holder attest unassignments that every peer accepts until that peer unlinks the domain. A production system needs a rotation that peers can verify.

### 8. The hash does not widen with the profile

`H` is SHA3-256 with 32-byte outputs under every profile (`PROTO §13`, `C-110`). The `cnsa` profile follows the CNSA suites' signature and key-establishment choices and nothing more, so identifiers and commitments do not reach the hash strength the CNSA suites name. A wider hash would change every identifier on the ledger. A production system that needs it has to choose it before it starts a domain.

### 9. A sunset does not reach a peer's unassignment

A target that has retired one classical algorithm and kept another still accepts a contract unassigned on a peer under the retired one, because a sunset that leaves a classical algorithm in service is not a quantum day (`PROTO §16`, `C-111`). The target does not look at which classical algorithm authorized the unassignment elsewhere. A link written with `inbound` as `PqOnly` refuses every classically authorized move from that peer, which is the only control a domain has here.

### 10. A root cannot follow its party

A party's id is the hash of its root key, so a party cannot change its root algorithm and stay the same party. A domain that does not accept the algorithm answers the party's registration with `E_ALGORITHM`, and a contract the party is on cannot be reassigned to that domain (`C-109`). Scenario S26 demonstrates it on a mixed-profile network: after a party has the same id on two domains (`S26-E1`), the domains have linked (`S26-E2`) and a contract has moved between them (`S26-E3`), a party whose root the confluence does not accept is answered `E_UNKNOWN_PARTY` on the assign and `E_ALGORITHM` on its registration (`S26-E4`, `C-156`). The ledger test `rule_4_1_registration_with_an_unlisted_root_alg_is_e_algorithm` shows the same refusal. A production system needs a root migration that keeps the party's identity.

### 11. Key derivation in hardware

A lane is a chain of single-use keys that the participant derives from a seed. This build derives them in software, with keys in files in the containers. Whether a hardware security module can derive and hold single-use keys at ledger volume has not been measured, and no claim here depends on it. A production system needs that measurement before it commits to the design.

### 12. Governance

The quantum day (`PROTO §9`) has a mechanism: governance members, listed in the genesis record, approve a date, and the ledger moves classical lanes to post-quantum ones at it. There is no policy. Nothing says who holds the member keys, how many must agree beyond the configured threshold, how a member is replaced, or who chooses the date and on what evidence. A production system needs that policy and a procedure for governance key custody. Domain links add a second decision to the same members: which peers to trust (`PROTO §14.3`). Nothing says how a peer is chosen, reviewed or dropped, and each domain decides its quantum day alone (`PROTO §16`).

### 13. Reassignment bookkeeping grows

Each domain keeps every contract it sent away and was not given back through a reclaim, in `outbound`, and every decision it made about what arrived, in `inbound` (`C-57`). Nothing prunes either, including after a move has completed. Both grow with the number of reassignments, not with the number of active contracts. A production system needs a pruning rule that cannot reopen a decided reassignment.

### 14. A rejected assign is not sent again

An assign rejected with a code other than `E_UNKNOWN_PARTY` or `E_QUANTUM_DAY` is not sent again by the participant, and asking for the same move again does not send it either, because the contract is no longer active on the source (`C-112`). The target has not decided, so an `Assign` built from the same evidence can still be submitted as an ordinary command (`18-reassignment.md`). A production system needs a participant that retries once the cause is repaired.

### 15. Scale

The demonstration has at most three domains and three participants. Nothing in it says how a lane table behaves for a million parties, how large the state grows, or how the ordering service's throughput holds up. The throughput figures in `C-19` and `C-20` come from one machine and one ordering node, and the figures for several domains (`C-83`, `C-84`, `C-85`) from domains that share one machine's cores; none is a production number. A production system needs measurements at its own scale.

## Non-goals of the first release

These are not covered by the ranking above.

| non-goal | what a production system would need |
| --- | --- |
| A contract language, interpreter or virtual machine. Templates are written in Rust. | A language or VM for contracts, with a review of how a template's choices are authorized. |
| Hardware security module integration. Keys live in files inside the containers. | Keys held in hardware and a signing interface that never exposes them (see item 11). |
| A web interface. The command line and the transcripts are the interface. | A user interface and the authentication that goes with it. |
| Production hardening: authentication on the HTTP interfaces, rate limiting, a review of dependencies for constant-time behaviour, and storage beyond an append-only batch log. | Authenticated and rate-limited interfaces, a dependency review, and durable replicated storage. |
| A Merkle-tree variant of delegation. It is measured only as arithmetic in the benchmark report and is not built. | A built and measured variant, if its saving over one signed delegation per lane is wanted. |
