---
title: "The Other Half"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 10 of 12
date: 2027-01-07
needs: design only
---

Nine posts about signatures. Not one about encryption.

That's a problem, because for a payment network the encryption half is the more urgent one.

## Forgery needs a quantum computer. Harvesting needs a hard drive.

To forge a signature, an attacker needs a working quantum computer at the moment of the attack. Until that machine exists, classical signatures are fine. That's what let me design around short exposure windows.

Encryption doesn't get that grace.

An attacker can record encrypted traffic today and keep it. When the machine arrives, in five years or fifteen, they decrypt everything they saved. The attack starts now. Only the payoff waits.

For most web traffic that's a shrug. Who cares about a session cookie from 2026?

Payment data is different. Who paid whom, how much, under what terms. Counterparty relationships between institutions. A decade of that, decrypted in bulk, is a serious intelligence product. And a lot of it is covered by confidentiality obligations that don't expire.

Nothing in posts 1 through 9 helps. You can rotate signing keys every transaction and it does nothing for a ciphertext someone already has.

## What needs encrypting

In the family of ledgers I've been borrowing from, privacy works by giving each party only the parts of a transaction it's entitled to see. A transaction is split into views. Each view is encrypted to the participants hosting its stakeholders.

Today that key exchange is classical, and every view recorded off the wire is waiting on it.

The fix has a well-understood shape:

1. Encrypt each view under a fresh symmetric key. AES-256-GCM or XChaCha20-Poly1305. Symmetric encryption at 256 bits is fine against quantum attackers.
2. Wrap that key for each recipient using a hybrid KEM: classical X25519 combined with ML-KEM-768.

Hybrid means both have to be broken. If ML-KEM turns out to have a flaw, X25519 still protects you from today's attackers. If a quantum computer arrives, ML-KEM still protects you from that. It's what browsers already ship for TLS.

## The bill

Here's the part that deserves a number.

An ML-KEM-768 ciphertext is 1,088 bytes. That's per recipient, per view.

I spent three posts fighting to get the signature overhead down to 129 bytes. Then confidentiality walks in and adds a kilobyte for every party that needs to see every piece of every transaction.

A simple payment between two parties on two participants, with one view, is a couple of kilobytes of key wrapping. A transaction with five stakeholders and three views can be fifteen.

So the size story for the whole system is 129 bytes plus whatever confidentiality costs, and confidentiality can easily cost more.

Some things that should help:

- **Wrap per participant node.** If one bank hosts forty parties on one node, that's one wrap where there were forty.
- **Session keys.** Two participants that transact constantly can establish a shared key with one KEM exchange and derive per-transaction keys from it symmetrically, refreshing on a schedule. That turns a per-transaction kilobyte into a per-hour kilobyte.
- **Batching.** One KEM ciphertext can cover several views bound for the same recipient.

Each of those trades something away. Session keys weaken forward secrecy between refreshes. Per-node wrapping assumes the node is the trust boundary. I haven't worked the trade-offs through, and I'm not going to pretend I have.

## Encryption keys need a life cycle too

Signing keys in this design are disposable by construction. Encryption keys can't be.

If a participant throws away a decryption key, it can no longer read its own history. Auditors and dispute processes need old transactions to be readable years later, by the right people.

So participant encryption keys need rotation with archival. Old keys are kept, protected and eventually retired on a schedule tied to retention rules. That's key management of the ordinary, tedious, essential kind, and it has to be designed alongside the signing scheme.

## What the proof of concept does

Very little, and the README says so.

Submissions from a participant to the sequencer are sealed with the hybrid construction above. That closes one specific gap from post 4: an outside observer on the network can't see a single-use public key before it's sequenced.

[[POC: scenario S11, the network tap. Keys observed early with sealing on (zero) and with sealing off.]]

That's it. There are no views. Every participant sees every contract. The sequencer decrypts everything it orders.

I left it out on purpose. Confidentiality done halfway is worse than confidentiality clearly marked as absent, because someone will believe the halfway version.

## Why this post exists

Because any security review of this design at a payment network is going to open with this question, and "I only did signatures" is not an answer I'd accept from someone else.

The answer I can give today:

- The signing design doesn't make confidentiality harder. Identity is a post-quantum root, so there's an obvious place to anchor encryption keys.
- The construction is standard and the primitives are standardized.
- The cost is real, probably larger than the signature savings for multi-party transactions, and the mitigations are known in outline.
- It's the top item on the work list after the ordering trust model.

Two more posts. Next: measurements.
