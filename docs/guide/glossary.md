# Glossary

Every term of art that this guide or `docs/protocol.md` uses, one definition each, in alphabetical order. The definitions repeat nothing the protocol does not say; the section in brackets is where to read the rule.

### accumulating authorization

Authorization collected over several transactions, one party at a time, by a contract that counts them, until it has enough to act; no signature is combined (`PROTO §10`).

### algorithm sunset

A quantum-day record that names some of a domain's classical algorithms and not others: the named algorithms stop and the rest continue (`PROTO §9`).

### assign

The command that makes an unassigned contract active on the target domain, carrying the evidence bundle of the unassign (`PROTO §15.2`).

### attestation

The ordering key's signature over the hash of a batch header, under the domain's ordering algorithm (`PROTO §8`).

### authority set

The set of parties on whose behalf a command is being interpreted: the parties of the submission's authorizations at the start, then a contract's signatories plus a choice's controllers inside a choice body (`PROTO §10`).

### authorization

One party's signature on a submission, with the delegation it uses, the link index, the revealed public key and the next commitment (`PROTO §5`).

### batch

The unit the ordering service attests: a header, a list of entries and an attestation (`PROTO §8`).

### batch header

The domain, the height, the hash of the previous header, the first and last record time, the entry root, the state digest and the entry count (`PROTO §8`).

### canonical encoding

The one byte encoding of every structure that is hashed or signed: fields in order, big-endian fixed-width integers, length-prefixed byte strings, counted lists, indexed enums (`PROTO §2`). It is produced by `hw_types::canon` and nothing else.

### chain lane

A lane that authorizes a sequence of single-use classical keys, none of which appears in the delegation, only the first commitment (`PROTO §4.2`).

### choice

A named action of a template, with controllers, a consuming flag and a body (`PROTO §10`).

### classical

The algorithms `p256`, `ed25519` and `p384`: those a quantum computer is assumed to break (`PROTO §3`).

### command

What a submission asks the ledger to do: create a contract from a template, exercise a choice on a contract, or unassign, assign or reclaim a contract between domains (`PROTO §5`).

### commitment

`H("hw/commit/v1", u8(alg) || pk)`: the hash that hides a single-use public key until it is revealed (`PROTO §4.5`).

### confluence

A domain several groups link their own domains to. It differs from any other only in who operates and joins it (`PROTO §14.1`).

### consume on sequencing

The rule that a link is spent as soon as a submission that reveals a matching key is sequenced, whatever then happens to the business transaction, because the key is public from then on (`PROTO §6.1`).

### consuming choice

A choice that archives its contract before its body runs (`PROTO §10`).

### contract

An instance of a template with an id, arguments, signatories, observers and a creation time (`PROTO §10`).

### controller

A party that may exercise a choice. A choice's controllers must be non-empty and all in the authority set (`PROTO §10`).

### delegation

A record, signed by a party's root key, that authorizes a lane for a window of record time with a scope and a use limit (`PROTO §4.2`). Its id is a hash of all its fields but the signature.

### divergence

A mismatch between what a batch says and what a participant computes by replaying it: a bad attestation, a broken link to the previous header, a wrong entry root, a different outcome or a different state digest. The participant stops and logs it (`PROTO §8`).

### domain

One ledger instance. Its id is `H("hw/domain/v1", canonical Genesis)`, or `H("hw/domain/v2", canonical Genesis2)` for a version-2 genesis; every delegation and submission names it so that nothing signed for one domain is valid in another (`PROTO §12`).

### domain link

One domain's governance record about a peer: its genesis, whether the link is active and which moves are accepted from it. It is one-directional (`PROTO §14.2`).

### domain-separation tag

The ASCII string that starts every hash input, so that a hash computed for one purpose can never equal a hash computed for another. `H(tag, data)` is SHA3-256 of the length-prefixed tag followed by the data (`PROTO §1`).

### ECDSA

The elliptic-curve signature scheme used on curve P-256 for `p256` lanes and on curve P-384 for `p384` lanes. A quantum computer is assumed to break it, which is why a lane key is single-use (`PROTO §3`).

### Ed25519

The elliptic-curve signature scheme used for `ed25519` lanes. Classical, like ECDSA, and used in the same single-use way (`PROTO §3`).

### effective time

The record time a quantum-day record names, from which the algorithms it names are retired. A quantum day is effective at `t` when every classical algorithm the domain accepts is retired at `t` (`PROTO §9`).

### entry

One envelope of a batch with its record time and its outcome (`PROTO §8`).

### entry root

The Merkle root over the hashes of a batch's entries (`PROTO §8`).

### envelope

What the ordering service orders: a registration, a delegation, a revocation, a submission, a quantum day or a domain link (`PROTO §5`).

### escrow

The file in which a participant records its classical private keys for the adversary service to read, when `adversary.escrow` is on. It exists only to simulate a quantum computer.

### evidence bundle

An entry, its index and Merkle path, its batch header and the attestation, which proves offline that an envelope was ordered at a record time with an outcome (`PROTO §8`).

### evidence verifier

Anyone who checks an evidence bundle offline with only the ordering public key (`PROTO §8`).

### federated ledger

A set of independently governed domains that synchronize only through the links their operators choose. It is not federated Byzantine agreement: no vote is taken across domains (`PROTO §14`).

### genesis

The record that fixes a domain: its label, the ordering key and algorithm, the sealing public keys, the governance keys, the governance threshold and the creation time. A version-2 genesis also states the sealing and governance algorithms and the lists of accepted root and lane algorithms (`PROTO §12`).

### governance member

The holder of one of the keys listed in genesis, under the domain's governance algorithm. A quantum-day record or a domain link needs the signatures of at least `governance.threshold` distinct members of the domain it is ordered on (`PROTO §9`, `PROTO §14.2`).

### holder rule

The participant's obligation, on a commitment mismatch for its own lane or a submission not sequenced in time, to stop using the lane and issue a superseding delegation (`PROTO §6.2`).

### in transit

The state of a contract between an accepted unassign and its assign: active on no domain (`PROTO §15.5`).

### inbound policy

What a domain link accepts from its peer: `Any`, or `PqOnly`, under which a classically authorized move is refused (`PROTO §14.2`).

### journal

The participant's own record of the reassignments it started, written before each submission the next step depends on, so that a restart can finish them. It is not part of the protocol.

### lane

What a delegation creates: a way for a party to authorize submissions without using its root key. A lane is a chain lane or a static lane (`PROTO §4.2`).

### lane seed

The 32-byte secret from which a participant derives every single-use key of a chain lane. It never leaves the participant's keystore (`PROTO §4.5`).

### lane state

The status of a lane (`Open`, `Closed` or `Revoked`), the commitment the next reveal must match, and the number of uses (`PROTO §4.4`).

### link

One step of a lane: the authorization that reveals the key matching the open commitment and names the next one. Processing a link is steps 4 to 7 of the submission rules (`PROTO §6.1`).

### max_sequencing_time

The latest record time at which a submission may be sequenced, chosen by the submitter and enforced by rule 8 (`PROTO §6.1`, `PROTO §7`).

### ML-DSA

The lattice-based post-quantum signature scheme of FIPS 204. `ml-dsa-65` and `ml-dsa-87` sign attestations, governance approvals, roots and static lanes; `ml-dsa-44` signs static lanes (`PROTO §3`).

### notice period

The minimum gap, `quantum_day.min_notice_ms`, between the record time of a quantum-day record and its effective time (`PROTO §9`).

### observer

A party that can see a contract without being a signatory (`PROTO §10`). In this build every participant sees every contract regardless.

### operator

The person who runs the stack and the `hw` commands. The operator has no special power over the ledger.

### ordering service

The one process of a domain that assigns record time, orders envelopes, builds and attests batches and decides each outcome by running the ledger (`PROTO §7`, `PROTO §8`). The same process as the sequencer.

### outcome

The result of applying one envelope: `Accepted`, or `Rejected` with a rejection code. It is stored in the batch beside the envelope as a `u8`, 0 for accepted (`PROTO §6`).

### participant

The process that holds the root keys and the lane seeds of the parties it serves, signs for them, submits to the ordering service and replays every batch (`PROTO §8`). It follows one or more domains. The demonstration stacks run three, `a`, `b` and `c`.

### party

An identity, which is its root key. Its id is `H("hw/party-id/v1", u8(root_alg) || root_pk)` (`PROTO §4.1`). A party is not a process: a participant holds its keys.

### party registration

The record that creates a party: the root algorithm, the root public key, a label and the root's signature over them (`PROTO §4.1`).

### peer

The other domain a domain link names, identified by the hash of its genesis (`PROTO §14.2`).

### pipelining

Keeping several submissions in flight on one lane, up to `lane.pipeline_depth`. Submission `i+1` reveals its key before the ledger has opened its commitment (`PROTO §6.2`).

### post-quantum

Every algorithm of `PROTO §3` other than `p256`, `ed25519` and `p384`.

### profile

A named choice of one algorithm row per role; a convenience of configuration that does not appear on the ledger (`PROTO §3`).

### quantum day

The state of a domain in which every classical algorithm it accepts is retired, so that no classical lane is valid. It is reached by governance-signed records, whose dates can move while pending and are permanent once effective (`PROTO §9`).

### re-anchor

Issuing a new delegation that supersedes a lane, which is what the holder rule does. The new lane starts from a fresh commitment (`PROTO §6.2`).

### reassigners

The parties a template names whose authority is needed to unassign one of its contracts. A template with none cannot be moved (`PROTO §15.1`).

### reassignment

The movement of a contract from one domain to a linked one: an unassign on the source, then an assign on the target. The contract keeps its id (`PROTO §15`).

### reclaim

The command that makes a refused contract active on its source again, carrying the evidence of the target's refusal (`PROTO §15.3`).

### record time

The `u64` count of microseconds since the Unix epoch that the ordering service assigns to every envelope. Strictly increasing across the domain, and the only clock that takes part in a validity decision (`PROTO §7`).

### rejection code

One of the 29 closed, stable strings that name why an envelope was rejected, from `E_WRONG_DOMAIN` to `E_ALGORITHM` (`PROTO §6.3`).

### retirement time

The record time from which a classical algorithm is retired on a domain: its lanes and new delegations are rejected with `E_QUANTUM_DAY`. A domain keeps at most one for each classical algorithm it accepts (`PROTO §9`).

### revocation

A record, signed by the party's root key, that makes a lane `Revoked` from its record time on (`PROTO §4.3`).

### root key

The post-quantum key that is a party's identity: `slh-dsa-sha2-128s` by default, or `ml-dsa-65` or `ml-dsa-87`, as far as the domain accepts it (`PROTO §3`). It signs registrations, delegations and revocations, and nothing else.

### scope

The part of a delegation that limits what its lane may do: a list of template names (empty means every template) and an optional upper bound on the `amount` argument (`PROTO §4.2`).

### sealed submission

An envelope encrypted to the ordering service with a hybrid key exchange of the domain's sealing set (`x25519+ml-kem-768` with ChaCha20-Poly1305, or `p384+ml-kem-1024` with AES-256-GCM), so that a network observer sees no revealed key before it is ordered (`PROTO §11`). It does not protect against the ordering service.

### sequencer

Another name for the ordering service, used in the code and in the routes (`hw-sequencer`).

### shared domain

See confluence.

### signatory

A party whose authority a contract requires to exist. Every signatory of a new contract must be in the authority set (`PROTO §10`).

### simulated adversary

The `hw-adversary` service, which models an attacker who recovers a classical private key a fixed time after the public key appears, and a dishonest ordering operator. It reads recovered keys from the escrow file and holds no key of its own.

### single-use key

A classical key derived from a lane seed that signs exactly one submission, after which its commitment is replaced and the key is public (`PROTO §4.5`).

### SLH-DSA

The hash-based post-quantum signature scheme of FIPS 205. `slh-dsa-sha2-128s` is the default root key (`PROTO §3`).

### state digest

`H("hw/state/v1", ...)` over the canonical list of active contracts ordered by id, taken after a batch (`PROTO §10`, `PROTO §8`).

### static lane

A lane that authorizes one post-quantum key (`ml-dsa-44`, `ml-dsa-65` or `ml-dsa-87`) for repeated use inside the window. It is how a party authorizes after a quantum day (`PROTO §4.2`).

### submission

A command, the domain, a random submission id, a latest sequencing time and one to `limits.max_authorizations` authorizations (`PROTO §5`).

### supersession

A delegation that names an earlier delegation of the same party in `supersedes`. When it is accepted the earlier lane becomes `Revoked` (`PROTO §4.2`).

### tap

The adversary's forwarding proxy in front of the sequencer, which records every submission body it carries.

### tau

The delay, `adversary.tau_ms`, between a public key appearing and the adversary recovering its private key.

### template

A contract type, written in Rust and registered at build time: its argument type, signatories, observers, optional amount, reassigners and choices (`PROTO §10`).

### treasury member

A party named in the `members` list of a `Treasury` contract. Members propose, approve, execute, expire and renew proposals (`PROTO §10`).

### treasury party

The ordinary party that stands for a treasury as the issuer of what the treasury creates. It signs once, as one authorization on the submission that creates the `Treasury` (`PROTO §10`).

### tributary domain

A domain operated by one group for its own members (`PROTO §14.1`).

### unassign

The command that takes a contract out of the source domain's contract store, toward a named target (`PROTO §15.1`).

### window check

One of the rules 8 to 12, applied after every link has been processed: the sequencing time, the lane's validity window, the use limit, the quantum day and the scope (`PROTO §6.1`).

### watershed

A confluence together with its tributary domains (`PROTO §14.1`).
