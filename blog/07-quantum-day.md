---
title: "Quantum Day"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 7 of 12
date: 2026-12-22
needs: cutover drill running in the proof of concept
---

Everything so far keeps elliptic-curve signatures alive on borrowed time. At some point the borrowing stops.

This post is about the day classical signatures get switched off. I've been calling it quantum day.

## I don't trust the alarm

There's a tempting design: watch for evidence that someone has a working quantum computer, and cut over when the alarm goes off.

I don't believe in the alarm.

The first organization with a machine that breaks 256-bit curves has every reason to keep quiet. A covert attacker who can forge signatures on a financial ledger isn't going to announce it by forging one clumsily. Detection-triggered designs assume the adversary cooperates.

There's existing work on detection-triggered upgrades, including a family of patents. I'm deliberately going the other way.

So the cutover is scheduled. Governance picks a date from the published estimates, well ahead of them, and writes it into the ledger. As the estimates fall, the date moves earlier. An emergency path can sit alongside the schedule for the case where an alarm does go off, but the plan doesn't depend on it.

## The record

A quantum-day record is a small ledger entry:

- the record time it takes effect,
- which algorithms it retires,
- signatures from the governance members.

From that record time onward, any transaction authorized by a classical key is rejected. New classical delegations are rejected too.

Parties switch to authorizing with a post-quantum key. Either the root signs directly, which is slow, or the root delegates to an ML-DSA operational key, which is the sensible default. Transactions get bigger. That was always the deal. The design buys years of small signatures and then hands them back on a known date.

## Governance signs k-of-n, the boring way

The record needs approval from, say, two of three governance members.

There's no threshold signature here. Each member signs separately with their own post-quantum key and the record carries each signature. The validator counts them.

Post-quantum threshold signing is still a research topic. A stack of individual ML-DSA signatures on a record that gets written a few times in the life of a network costs a few kilobytes. I'll take the kilobytes. (More on this instinct in the next post.)

The date can be moved while it's pending. Governance signs a new record with a different time, and it replaces the old one, as long as it still gives the minimum notice. Once a quantum day has taken effect it's permanent. There's no record that turns classical signatures back on.

## A grace period that turned out to be nothing

My first draft had a "grace policy" field. Should transactions already in flight at the cutover be drained or rejected?

When I wrote the validator rule, the field evaporated.

Every decision uses record time. A transaction sequenced before the effective time is accepted. A transaction sequenced after is rejected. "In flight" isn't a state the validator can see. All it knows is when it sequenced a thing.

So the drain is the notice period. If governance announces the cutover a month out, participants have a month to open post-quantum lanes. Anyone still sending classical transactions at the deadline gets a rejection code and retries on the new lane.

I took the field out. Fewer knobs.

## The drill

The proof of concept runs this live. Three parties, each holding an IOU, and a three-member governance set.

[[POC: scenario S8 transcript, trimmed to the interesting lines: one member alone rejected; two members accepted; classical transfers succeeding until the effective time; the first rejection after it; a post-quantum lane opened; a transfer on a contract that predates the cutover accepted.]]

Two lines in that transcript are the ones I care about.

The first is the pair of state digests. The proof of concept hashes the full contract store just before the effective time and again just after.

[[POC: the two state digests from S8, shown equal.]]

They're identical. As post 5 argued, contracts name parties, and the parties didn't change.

The second is the contract id in the last transfer. It's the same IOU that existed before the cutover, exercised with a key type that wasn't in use when the contract was created.

And the cost, which I won't hide:

[[POC: authorization bytes per transaction before and after the cutover, from S8.]]

## What's not solved

**Who governs.** I've said "governance members" as if that were a detail. For a real network it's the hardest question in this post. Who holds those keys, how the date is chosen, and what stops them from moving it for bad reasons are all open. I have a mechanism and no policy.

**Many ledgers, one day.** Post 9 splits the network into domains, each with its own sequencer and its own clock. They all have to honor the same cutover. The slowest one to switch becomes the place to attack.

**The date itself.** Too early and you pay for big signatures before you need to. Too late and none of this mattered. I don't have a formula. I have the observation from post 1: the estimates only move one way.

Next: I spent years building threshold signature systems. Here's why this design doesn't use one.
