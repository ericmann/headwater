---
title: "Lanes and Chains"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 6 of 12
date: 2026-12-17
needs: working lanes in the proof of concept
---

A hash chain of single-use keys has an obvious problem. Each signature reveals one key and commits to the next. You can't reveal key 6 until key 5 has landed.

One transaction at a time, per party. For a payment network that sounds disqualifying.

I thought so too, for a few days.

## A chain serializes a signer

The mistake was in "per party."

A party can hold as many delegations as it wants. Each one is its own chain with its own sequence of keys. A bank with forty payment gateways gets forty chains. A processor with two hundred HSM partitions gets two hundred.

I've started calling them lanes. Traffic within a lane is strictly ordered. Lanes don't know about each other.

So throughput per party scales with the number of lanes. Each lane costs one post-quantum signature to open, about 8 KB with a hash-based root, and then runs for thousands of transactions.

[[POC: lane sweep. Transactions per second per party at 1, 2, 4, 8 and 16 lanes.]]

I've come around to thinking the serial order inside a lane is a feature. It's the reason every key is single-use without a global nonce and without the ledger keeping an ever-growing list of spent keys. Lane state is one hash and one counter.

## Spend the key when it's sequenced

Now the uncomfortable edge cases. There are three.

First: what if the transaction is sequenced and then fails? Say the lane's delegation expired, or the contract it targets was already archived.

It's tempting to say the key went unused, so the lane shouldn't advance. That would be a mistake. The public key was revealed. It's sitting in the log. If the lane doesn't advance, that revealed key still matches the open commitment, and an attacker has all the time in the world to break it.

So the rule is: the link is consumed when the transaction is sequenced. The business outcome doesn't matter. A rejected transaction burns a key. Keys are cheap.

There's a sharper version. If a transaction reveals a key that matches the open commitment but the signature is invalid, the lane closes on the spot. A matching key is public and no commitment to a successor can be trusted. The party opens a new lane.

## The submission that never arrives

Second: a transaction is sent and never sequenced. A network partition, a crashed gateway, a deadline that passed.

The key may or may not have been seen by someone. The lane's open commitment still points at it.

The safe assumption is that it was seen. The party abandons the lane and opens a new one whose delegation explicitly supersedes the old. That costs one post-quantum signature per abandoned lane. If the late transaction turns up afterward, it hits a revoked lane and bounces.

## Pipelining, and a leak I found while writing the spec

Third, and this one I didn't see until I wrote the validator rules down step by step.

Waiting for each transaction to be sequenced before sending the next is slow. A lane holding its next eight keys can send eight transactions back to back. That's pipelining, and you want it.

Now suppose transaction 5 gets lost and 6 arrives.

Transaction 6 reveals key 6. The validator is still waiting for key 5, so it rejects 6: the revealed key doesn't match the open commitment. Lane state doesn't change. Fine so far.

But key 6 is now public. And if transaction 5 shows up late and gets sequenced, the lane advances and the open commitment becomes the hash of key 6. A key that has been sitting in the log.

The validator can't prevent this. It has never seen the commitment to key 6. That commitment is inside transaction 5, which hasn't arrived.

For now the fix lives with the key holder. On any mismatch in its own lane, a participant stops using the lane immediately and supersedes it. The proof of concept does this and measures how long the gap is between the first mismatch and the superseding delegation landing.

[[POC: scenario S7 transcript. The dropped submission, the mismatches that follow, the re-anchor, the measured gap, and the late delivery bouncing off the revoked lane.]]

I don't love it. A rule that depends on every participant behaving correctly under failure is weaker than a rule the validator enforces. This is on the open list for the paper. If you can see a validator-side fix that doesn't require committing to all the keys up front, I'd like to hear it.

## The alternative I didn't build

There is a way to commit to all the keys up front. Instead of a chain, the delegation holds a Merkle root over, say, 65,536 one-time key hashes. Any key can be used in any order. No serialization, no pipelining hazard.

Every transaction then carries a Merkle path. At 65,536 keys that's 16 hashes, or 512 extra bytes. Add it to the 129 and you're at 641 bytes per transaction.

Falcon-512 is about 666.

So the Merkle variant gives back nearly the entire size advantage that justified the design. It's the right choice for a party that needs unordered fan-out and doesn't mind the bytes. For everyone else: lanes, serial within each, consumed on sequencing.

Next: throwing the switch.
