---
title: "PQ Roots, ECC Speed"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 3 of 12
date: 2026-12-08
needs: design only
---

Here's the design in one paragraph.

Every party is identified by a post-quantum key that almost never signs. That root authorizes chains of single-use elliptic-curve keys. Each of those keys stays hidden behind a hash until the moment it's spent. Day-to-day transactions carry a small ECC signature. The trust sits with the root.

The rest of this post is the detail.

## A party is its root key

A party's identifier is the hash of its post-quantum public key. Nothing else.

For the root I default to SLH-DSA, the hash-based scheme NIST standardized as FIPS 205. Its signatures are huge, nearly 8 KB in the smallest parameter set. Signing is slow.

I don't care. The root signs when a party is created, when it authorizes a new chain of keys, and when it revokes one. That's a handful of signatures a day at most. In exchange, the root's security rests on hash functions and nothing else. If I'm going to anchor decades of identity on one key, I want the most boring assumption available.

ML-DSA-65 is the alternative if 8 KB bothers you. It's a lattice scheme and a third of the size.

## The delegation record

The root signs a delegation. It's a ledger record with these fields:

| Field | What it holds |
| --- | --- |
| party | Hash of the root public key |
| domain | Which ledger this is valid on |
| algorithm | P-256 or Ed25519 |
| first commitment | Hash of the first single-use public key |
| scope | Which contract templates this chain may act on, and an optional value limit |
| not before / not after | Validity window |
| max uses | Upper bound on keys spent from the chain |
| root signature | Post-quantum signature over all of it |

No ECC public key appears anywhere in it. Only a hash of the first one.

Validators check the root signature once, when the delegation lands. After that the chain's state is two values in a table: the commitment that's currently open, and a counter.

## What a transaction carries

Each transaction on the chain reveals the current key, signs with it, and commits to the next:

- the public key (33 bytes compressed, for P-256),
- the signature (64 bytes),
- the hash of the next public key (32 bytes).

That's 129 bytes of key material. There are identifiers on top of that, a party and a delegation id, but every design needs those.

A validator accepts the transaction if:

1. the revealed key hashes to the open commitment,
2. the signature verifies, and covers the next commitment,
3. the time is inside the delegation's window,
4. the chain hasn't hit its use limit, and the command is in scope.

Then the open commitment moves to the next hash. The key that just signed is finished. Nothing it signs later will ever be accepted.

That last property carries the whole design. A quantum attacker can take the revealed public key and recover the private key. It gets a key that has already been spent.

## The arithmetic

Here's what each option puts on the wire per transaction.

| Scheme | Public key | Signature | Per transaction |
| --- | --- | --- | --- |
| This design, P-256 | 33 B, revealed each time | 64 B | 129 B, including the next commitment |
| Falcon-512 | 897 B, registered once | about 666 B | about 666 B |
| ML-DSA-44 | 1,312 B, registered once | 2,420 B | 2,420 B |
| ML-DSA-65 | 1,952 B, registered once | 3,309 B | 3,309 B |

Against ML-DSA-44 the saving is about 2,290 bytes per transaction.

Pick an illustrative 10,000 transactions per second. That's roughly 23 MB every second, or about 2 TB a day, for every replica that stores the ledger, before retention policy multiplies it. Against Falcon-512 the gap is smaller, around 537 bytes per transaction or a bit under half a terabyte a day. Falcon has its own baggage: floating-point arithmetic in signing, and a reputation for being hard to implement without side channels.

[[POC: measured bytes per transaction for each mode, from the benchmark report, replacing or confirming the arithmetic above.]]

## What you don't get

I should be straight about CPU. Post-quantum verification is quick. ML-DSA verifies in tens of microseconds, about the same as ECDSA. If someone tells you this design is faster because lattices are slow, they're wrong.

The saving is in bytes. It's also in everything already built around small ECC signatures: HSMs, wire formats, hardware acceleration, and a generation of engineers who know where the sharp edges are.

It costs complexity. There's a chain to track per signer, a root to guard, and a rule about never signing twice with the same key that a careless implementation will absolutely violate. Whether that trade is worth it depends on volume. At a few transactions a second, just use ML-DSA everywhere and go home.

At card-network volume I think it's worth a serious look.

One thing I've skipped: "the time is inside the delegation's window." Whose time? Next post.
