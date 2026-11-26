---
title: "The Quantum Clock"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 1 of 12
date: 2026-12-01
needs: design only
---

How long would it take a quantum computer to break one of the keys that signs your money? I went looking for a real number. I found three.

This is the first post in a series about a ledger design I've been sketching: post-quantum security for financial ledgers, without giving up the speed and size of the elliptic-curve signatures we use today. It's design exploration. I'll show the reasoning, the parts I think work, and the parts I already know are weak.

[[ERIC: one or two sentences linking back to the Canton series and why this follows from it.]]

First, the clock.

## I wanted one number and got three

Three resource estimates for breaking a 256-bit elliptic-curve key landed in 2026. They disagree in a useful way.

| Estimate | Logical qubits | Physical qubits | Time for one key |
| --- | --- | --- | --- |
| [Babbush et al.](https://arxiv.org/abs/2603.28846), March 2026, superconducting | about 1,200 to 1,450 | under 500,000 | minutes |
| [IonQ](https://ionq.com/blog/the-first-full-stack-blueprint-for-breaking-256-bit-elliptic-curve-signatures), September 2026, trapped ion | 1,457 | 19,397 | 25.7 days |
| Chevignard, Fouque and Schrottenloher, EUROCRYPT 2026 | 1,098 | not given | weeks to months, by my inference |

[[ERIC: recheck every figure against the sources before publishing. They're carried over from the white paper draft.]]

Nobody has built either machine. These are blueprints. But they're detailed blueprints, and the spread between them matters more than any single figure.

## Fast clocks and slow clocks

The difference comes down to how quickly the hardware can run one logical operation. Superconducting machines cycle fast and need a lot of physical qubits. Trapped-ion machines need far fewer qubits and take their time.

So there are two attackers to plan for. One breaks a key in minutes. The other needs most of a month.

A detail that surprised me: breaking one key is a sequential job. Throwing more qubits at it lets an attacker work on more keys at once. It doesn't make any single key fall faster. A bigger machine is a wider attack. The clock on each key stays about where it was.

## The estimates keep falling

A few years ago the same attack was costed at millions of physical qubits and hours to days. The qubit counts have dropped by more than an order of magnitude since.

I can't tell you when a machine like this will exist. Neither can anyone selling you a date. What I can say is that any design with a constant in it that means "longer than it takes to break a key" has a constant that's going stale.

That one observation shaped everything else in this series.

## Why a ledger feels this more than a web server

TLS has a clean migration story. Swap the key exchange, reissue certificates, move on. Certificates expire on their own within about a year.

A financial ledger has three problems a web server doesn't.

- **Identity is long-lived.** A party on a ledger might hold the same identity for decades. On many chains the identity is the key.
- **Signatures are evidence.** A payment dispute five years from now will point at a signature made today. If that signature can be forged by then, what does it prove?
- **Volume.** A card network clears tens of thousands of transactions a second. Post-quantum signatures are 10 to 40 times larger than the ones they replace. That's a storage and bandwidth bill somebody has to pay for every transaction, forever.

The standard answer is to move everything to ML-DSA and eat the size. That works. It's also expensive at volume, and it throws away twenty years of tooling built around small elliptic-curve signatures.

I wanted to know if there was a middle path. A post-quantum root of trust for every party, with fast, small, classical signatures on the hot path, arranged so that breaking the classical key gets an attacker nothing.

## Where this is going

Twelve posts, twice a week, through mid-January.

1. The quantum clock (this one)
2. Why rotating keys isn't enough on its own
3. Post-quantum roots with elliptic-curve speed
4. Record time, and why the clock has to be post-quantum too
5. Parties, not keys
6. Lanes and chains: concurrency with single-use keys
7. Quantum day: a scheduled cutover
8. Multisig without threshold signatures
9. Tributaries: partitioning a worldwide network
10. The other half: confidentiality
11. Numbers from a reference implementation
12. The paper

There's a proof of concept you can run in Docker, and a white paper at the end that pulls it together. Both are open. The code is Apache 2.0.

Next up: my first idea, and the afternoon it took to find the hole in it.
