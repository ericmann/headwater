---
title: "Tributaries"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 9 of 12
date: 2027-01-05
needs: design only (the two-domain demo is a later build)
---

Everything in this series so far has had one sequencer. One service orders every transaction and stamps the time.

That doesn't scale to a worldwide payment network, and it shouldn't have to.

## Most payments are local

Think about a credit union cooperative. A few dozen institutions in one region, moving money among their own members all day. The overwhelming majority of that traffic never leaves the cooperative.

There's no reason for it to queue behind transactions between two global banks on another continent. There's also no reason for a global sequencer operator to see it.

So the cooperative runs its own ordering domain. Its own sequencer, its own record time, its own batches signed with its own post-quantum key. Internal traffic stays internal.

When a member needs to pay someone at a large bank outside the cooperative, that transaction goes to a domain both sides share. Call it the global domain.

I think of the small domains as tributaries. Each carries its own water. They join the river where they need to.

Capacity then grows with the number of domains. No single sequencer has to carry the planet.

## Identity doesn't belong to a domain

This is where the earlier posts pay off again.

A party is the hash of its post-quantum root key (post 3). That identifier doesn't mention a domain. The same party can be known on the cooperative's domain and on the global one, with the same root.

What does belong to a domain is a lane. Every delegation names the domain it's valid on, and the validator rejects it anywhere else. Without that, a chain of keys revealed on one domain could be replayed on another where the same commitments were still open.

So a party active on two domains holds separate lanes on each, all hanging off one root.

## Moving a contract between domains

Sometimes a contract has to move. An IOU created on the cooperative's domain needs to be settled on the global one.

The contract is reassigned: taken out of one domain and brought into the other. The receiving domain needs to know the contract was really active on the source domain and has really been removed from it.

It can't take an elliptic-curve signature's word for that. By now you know why.

What crosses the boundary is the same kind of evidence bundle from post 4: the unassignment record, its Merkle path, and the source domain's post-quantum batch signature. The receiving domain verifies it against the source domain's ordering key.

The rule I'd write on the wall is that no classical signature ever vouches for anything across a domain boundary. Classical keys are good for half a second inside one domain. They carry no weight anywhere else.

## One cutover for everyone

Post 7 scheduled quantum day at a record time. With many domains there are many clocks.

They can't each pick their own day. If the global domain retires classical keys in March and one cooperative waits until June, then for three months the cooperative is where an attacker goes. Contracts reassigned out of it carry whatever was forged inside it.

So quantum day has to be network policy, honored by every domain. I don't have a finished mechanism. My working assumption is that the global domain's governance sets the date, each domain's sequencer commits to it in its own record time, and a domain that hasn't committed can't reassign contracts out after the date.

That last clause does a lot of work and I haven't tested it.

## The questions I can't answer yet

This post is the thinnest in the series. The proof of concept runs a single domain. Everything above is design, and the list of open questions is longer than the list of answers.

**Atomic settlement.** If a payment touches contracts on two domains, either both sides commit or neither does. Reassigning everything to one shared domain first is simple and slow. A two-phase commit across domains is fast and much harder to get right, especially when the two domains' clocks disagree.

**Small-domain ordering.** In post 4 I said a dishonest sequencer is the main unclosed gap and that the fix is a fault-tolerant group of ordering nodes. A global domain can afford that. Can a twelve-member credit union cooperative? What's the smallest ordering setup that's honest about its trust assumptions and that a small IT team can actually run? Maybe the cooperative delegates ordering to a provider and accepts that trust explicitly. Maybe that's fine. It needs to be written down either way.

**Clock skew.** Each domain's record time is its own. Deadlines and expiries that span domains need a rule for which clock counts.

**Who decides what's shared.** A global domain that every large institution joins is a concentration of power, whatever the cryptography says.

[[ERIC: if you want it, a paragraph on why this matters to you. Cooperatives and small institutions getting first-class infrastructure instead of renting a seat on someone else's.]]

## Why include it at all

Fair question, given how much is unresolved.

Because partitioning is where the throughput comes from. Posts 3 and 6 are about making each transaction small and letting each party sign in parallel. That gets one sequencer a long way. It doesn't get one sequencer to global card volume, and nothing will.

If the design can't be partitioned, the per-transaction savings don't add up to a network. So I wanted the identity scheme, the evidence format and the cutover to be designed from the start so that domains can exist. I believe they are. A second build will find out.

Next: the half of the problem I've been avoiding.
