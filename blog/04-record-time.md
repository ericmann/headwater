---
title: "Record Time"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 4 of 12
date: 2026-12-10
needs: design only
---

Last time I said a validator checks that "the time is inside the delegation's window."

Whose time?

If the answer is "the time written in the transaction," the whole design falls over. This post is about why, and about the part of the system that has to be post-quantum even though it never touches a user's key.

## The attack I was worried about

Say I spend a single-use key at noon. By 12:15 an attacker with a fast machine has my private key. The key is spent, so in theory it's worthless.

Now the attacker writes a transaction, signs it with my recovered key, and stamps it 11:59.

If validators believe the timestamp, the signature checks out and the delegation was valid at 11:59. The forgery is indistinguishable from something I really signed.

Every scheme that leans on "the key expired before it could be broken" has this problem. Expiry means nothing unless something the attacker can't influence decides when a transaction happened.

## The sequencer decides

Ledgers in this family have an ordering service, usually called a sequencer. It takes in transactions, puts them in order and assigns each a record time.

The rule is short. Every validity check uses record time. The submitter's own claim about time is ignored for anything that matters.

The attacker's backdated forgery gets sequenced at 12:16, whatever it says inside. At 12:16 the commitment it reveals was consumed sixteen minutes ago. Rejected.

The submitter does get one time-related field: a deadline. "Don't sequence this after T." It lets a sender bound how long a revealed key can float around. It can only make a transaction fail sooner.

## So the sequencer has to be post-quantum

This moves the trust. The design's security now rests on nobody being able to forge the ordering.

If the sequencer signs its output with ECDSA, a quantum attacker forges the sequencer's signature and rewrites history. I'd have built a careful post-quantum identity scheme on top of a classical clock.

So the ordering layer signs with a post-quantum key. In my sketch that's ML-DSA-65 over each batch of ordered transactions.

This is cheap. The signature is 3.3 KB, paid once per batch. With a couple of thousand transactions in a batch that's under two bytes each.

The transport needs care too. If someone watching the wire sees my public key before the sequencer does, the exposure window starts early. So participants talk to the sequencer over a hybrid key exchange, classical X25519 combined with ML-KEM. An outside observer never sees a key before it's ordered.

## What an old signature proves

Here's the dispute problem. In 2031 someone contests a payment from 2027. The evidence is an ECC signature. By 2031 anyone with the right hardware can produce that signature.

So the signature stops being the evidence.

What proves the payment happened is that it was included, at a specific position, in a batch the ordering service signed with a post-quantum key. The proof is a small bundle:

- the transaction,
- a Merkle path from it to the batch,
- the batch header,
- the post-quantum signature over the header.

Checking it needs one public key and no network connection. It doesn't matter if the ECC signature inside is forgeable by then. The ECC signature did its job in the half second between reveal and sequencing. After that, the record carries the proof.

[[POC: a real evidence bundle verified offline, and the same bundle failing after a one-bit change. Transcript from scenario S5.]]

## The gap I haven't closed

There's a hole in this, and I'd rather point at it myself.

The sequencer sees my public key before it assigns record time. For an honest sequencer that window is milliseconds. A dishonest sequencer operator with a fast enough quantum computer could read my key off the incoming queue, break it, and order its own forgery ahead of my real transaction.

"Fast enough" here means faster than the batching interval, which is far beyond even the minutes estimate. Today this is not a practical attack. But I started this series by saying that constants tied to break time go stale, and I'd be a hypocrite to wave it away.

The fix is known in outline. Run ordering as a group of nodes where no single one controls the order, and have participants encrypt submissions so that nothing is decrypted until its position is fixed. That's a real distributed-systems project and I haven't specified it.

What I did do is make the proof of concept demonstrate the attack. One scenario plays a dishonest sequencer and shows the forgery winning when the simulated break time is shorter than the batch interval, and losing when it's longer.

[[POC: both runs of scenario S12, with the two intervals printed.]]

If you're reviewing this design, start there.

Next: why none of this ever touches a contract.
