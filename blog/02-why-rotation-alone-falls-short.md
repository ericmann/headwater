---
title: "Why Rotation Alone Falls Short"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 2 of 12
date: 2026-12-03
needs: design only
---

My first idea was simple, and I was pleased with it for about an afternoon.

Give every party a post-quantum key. Use it rarely. Its only job is to authorize an ordinary elliptic-curve key, on the ledger, with an expiry date. Set the expiry well inside the time a quantum computer needs to break the key. Rotate constantly.

Day-to-day signatures stay small and fast. The post-quantum key is the root of trust. If an attacker breaks an ECC key, it has already expired.

It's a certificate hierarchy with a post-quantum root. It almost works.

## I was measuring the wrong window

The flaw is in the phrase "well inside the time needed to break the key."

When I register an ECC public key on the ledger, everyone can see it. The attacker's clock starts at registration. It doesn't wait for me to use the key.

Give the key a one-day lifetime and a slow-clock attacker, the one who needs weeks, is shut out. Fine.

The fast-clock attacker from the last post needs minutes. Against that machine a one-day key is exposed for hundreds of times longer than it takes to break. An hour is too long. Any lifetime a real operations team could live with is too long.

And the estimates are falling. A rotation period tuned to this year's paper is wrong by next year's.

What matters is how long the public key is visible before it stops being useful. I'd been tuning the lifetime of the key, which is a different thing.

## Hide the key until you spend it

The fix is old. Bitcoin stumbled into it in 2009.

A pay-to-public-key-hash address doesn't publish a public key. It publishes a hash of one. The key itself shows up for the first time in the transaction that spends from the address. If you never reuse an address, your public key is only ever visible between broadcast and confirmation.

A quantum computer breaks elliptic curves. It doesn't break hash functions in any way that matters here. Grover's algorithm gives a quadratic speedup, which still leaves a 256-bit hash with about 128 bits of security.

So: register a hash of the ECC key. Reveal the key only in the transaction it signs. Never use it again.

Now the exposure window is the gap between reveal and finality. On a ledger with a sequencer, that's well under a second. That beats even the minutes estimate, with a lot of room.

## Chain them

One key per transaction means a lot of registering. Unless each transaction registers the next key itself.

Every signature carries three things:

- the public key being revealed,
- the signature made with it,
- a hash of the *next* public key.

The signature covers that next hash. So each transaction spends one key and commits to its successor in the same breath. The post-quantum root signs once to start the chain and stays in the vault after that.

I did not invent this. [KERI](https://arxiv.org/abs/1907.02143) calls it pre-rotation and has described it since 2019, with the post-quantum argument spelled out. Google's [2026 paper](https://arxiv.org/abs/2603.28846) recommends commit-reveal and minimal key exposure for public chains, and ties the attack window to settlement time. There's a W3C proposal that does the same for data-integrity proofs.

I'll be careful about this through the whole series. Almost every individual piece of this design has prior art. What I think is worth writing down is how the pieces fit a permissioned financial ledger, and what has to be true of the rest of the system for the argument to hold.

## What rotation and hiding still don't cover

Hiding the key shrinks the window. Three problems are left over, and each gets its own post.

**Forgeries after the fact.** Once a key is revealed and spent, a quantum attacker can recover the private key at leisure. Then it can sign anything, including a transaction it claims happened last month. Whether that's harmless depends entirely on who decides what time it is. (Post 4.)

**Old signatures as evidence.** In a dispute years later, an ECC signature on its own proves nothing. Something else has to carry the proof. (Also post 4.)

**Confidentiality.** None of this protects the contents of a payment from someone recording traffic today and decrypting it later. Signing and encryption are separate problems. (Post 10.)

And one I didn't see coming: if every key is single-use and each one commits to the next, a party can only sign one transaction at a time. For a payment network that's a strange property. It turned out to be more interesting than I expected. (Post 6.)

Next: the actual design. A post-quantum root, a delegation record, and how small a transaction gets.
