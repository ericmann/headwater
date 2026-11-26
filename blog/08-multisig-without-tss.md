---
title: "Multisig Without TSS"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 8 of 12
date: 2026-12-29
needs: treasury demo in the proof of concept
---

I've spent a good part of my career on threshold signatures. GG20. DKLs23. Key ceremonies, presigning rounds, the whole apparatus for letting several machines produce one signature without any of them holding the key.

[[ERIC: one or two sentences of your own history here. THORChain days, the Bitcoin rails work, whatever you want on the record. I've kept it generic.]]

It's beautiful cryptography. I'm leaving it out of this design, and I think that's the right call.

## The threshold schemes we have fall with the curve

Every production threshold signature scheme I've worked with produces an ECDSA or Schnorr signature. They exist to do exactly that: the output is an ordinary signature an ordinary chain can verify.

It also means their security is the curve's security. When a quantum computer breaks the curve, it doesn't matter that the private key was never assembled in one place. The public key is right there. The attacker derives the private key from it and skips the ceremony entirely.

So every custody product built on ECC threshold signing has the same expiry date as ECC.

## Post-quantum threshold signing isn't ready

There's serious research on threshold versions of lattice signatures. NIST has a process underway. Some of the constructions are clever.

None of it is something I'd put under a payment network today. The schemes are young, the round counts and signature sizes are still moving, and nobody has years of production scars from running them. I've seen what it takes to get a threshold ECDSA implementation right. I'm not volunteering to be early on the lattice version with other people's money.

## Put the threshold in the contract

Here's the alternative. It's almost embarrassingly plain.

Two-of-three control doesn't have to be a property of a key. It can be a property of a contract.

A treasury contract names its members and a threshold. To move money:

1. A member exercises `Propose`. That creates a proposal contract describing the action.
2. Other members exercise `Approve`, each with their own ordinary signature from their own lane.
3. Once the approvals reach the threshold, any member exercises `Execute`.

Each of those is a normal transaction. Each member authorizes with their own post-quantum-rooted keys. The ledger counts approvals.

No key ceremony. No distributed key generation. No presignatures. No new cryptographic assumption of any kind.

This leans on the authority rule from post 5. Every member is a signatory of the treasury and of each proposal. So inside `Execute`, the authority of all the members is present, because they all agreed to the contract's terms when it was created. The member who presses the button is exercising a right every member granted in advance, subject to the approval count.

[[ERIC: the prototype. When you built it, what prompted it, how close the proof-of-concept version is to the original.]]

[[POC: scenario S10 transcript. Treasury created with all members authorizing; execute refused at one approval; a double approval refused; execute accepted at two; the resulting IOU; an expired proposal refusing to execute.]]

## It survives quantum day untouched

This is where it pays off.

When the cutover from the last post happens, the treasury contract doesn't change. The members are the same parties. They approve with post-quantum keys now. The threshold logic is a few lines of ordinary contract code that never knew what a signature was.

[[POC: the same propose, approve, approve, execute sequence after quantum day, same treasury contract id.]]

An ECC threshold wallet on that day needs a new key, a new ceremony, a new address and a migration of everything it holds. And that's assuming a post-quantum threshold scheme exists to migrate to.

## What it costs

There are real costs.

**It's slower.** A threshold signature is one transaction. This is a proposal plus k approvals plus an execute. For a two-of-three, that's four ledger entries and four round trips where there was one.

**Signers have to be live.** Each approver submits their own transaction. With presigning, threshold schemes can get closer to non-interactive.

**It's visible.** Everyone who can see the contract can see who approved and when. A threshold signature reveals nothing about which members signed. For regulated custody, visibility is usually what you want. For some uses it's a leak.

**It only works where the contract lives.** A threshold ECDSA key can sign for Bitcoin, Ethereum and anything else with the right curve. Contract-level multisig controls assets on this ledger and nowhere else. If you need to hold native bitcoin, you still need a key, and that key still has a quantum problem.

That last one is the real boundary. I'm describing how to build multi-party control for assets issued on a ledger like this one. I'm not describing a universal custody solution.

## And then DeFi, without a VM

The same pattern scales out. A liquidity pool is a contract whose signatories include the liquidity providers. An escrow is a contract with a buyer, a seller and an arbiter. A governance treasury is the two-of-three above with more members.

They compose through choices. One contract's choice exercises another's. No general-purpose virtual machine, no gas accounting, and no new signature primitive.

I haven't built those. The treasury is the only multi-party contract in the proof of concept. But there's nothing between it and a pool except more contract code.

Next: one sequencer can't serve the planet. Splitting the network up, and what a credit union cooperative has to do with it.
