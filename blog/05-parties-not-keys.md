---
title: "Parties, Not Keys"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 5 of 12
date: 2026-12-15
needs: design only
---

Most blockchains have a migration problem baked into their addresses.

On Bitcoin and Ethereum, who you are is a function of your key. Your address is derived from it. Your assets are locked to it. Every contract that names you names that address.

So when the signature scheme has to change, identity changes with it. Every account moves. Every contract that hard-codes an address is now pointing at the old you. The proposals for migrating those chains to post-quantum signatures are long, clever and contentious, and the reason is that the key was welded to everything on day one.

I didn't want that weld. Fortunately someone had already designed around it.

## I borrowed the authorization model

The smart contract language Daml gets one thing very right, and it's the reason I keep coming back to its structure even when I'm building something that has nothing to do with its ecosystem.

A Daml contract names parties. It never names keys.

Each contract has:

- **signatories**, the parties whose authority was needed to create it,
- **observers**, parties who can see it,
- **choices**, the things that can be done to it, each with **controllers**, the parties allowed to do them.

"Alice" is a party. How Alice proves she's Alice is somebody else's problem, one layer down. The contract doesn't know and can't find out.

That separation is the whole trick. My delegation chains, single-use keys and post-quantum roots all live in that lower layer. The contract layer sees a set of parties who authorized a transaction and nothing else.

## How authority moves

The model has one more idea worth understanding, because it shows up again when I get to multisig.

Take an IOU. The bank issues it, so the bank is the signatory. Alice owns it, so Alice is the controller of the `Transfer` choice.

When Alice transfers it to Bob, the old IOU is archived and a new one is created: same bank, new owner. The bank is a signatory of the new contract.

The bank didn't sign that transaction. Alice did.

It's allowed because the bank, when it signed the original, agreed to the terms of the `Transfer` choice. Inside that choice, the bank's authority is available. So Alice's single signature, plus the authority the bank already committed, is enough to create a contract with the bank as signatory.

Authority follows the contract. A party consents once, up front, to exactly the things the contract says can happen, and never has to be online for them.

My proof of concept implements this as a small interpreter. It tracks an authority set through each transaction and rejects anything that tries to create a contract without its signatories' authority present.

[[POC: scenario S6 transcript. The unauthorized transfer and the forged create both rejected, then the real transfer accepted with the issuer as signatory of a contract it never signed for.]]

## Why this makes migration free

Here's the payoff.

Somewhere down the road, classical signatures get retired entirely. Every party starts signing with a post-quantum key directly. (Post 7 covers how that switch gets thrown.)

On that day, what changes in the contract store?

Nothing. No bytes change at all.

Every contract still names the same parties. Every party is still identified by the hash of the same post-quantum root it has had since it registered. The only thing that changed is which kind of delegation sits underneath, and no contract ever knew what was underneath.

The proof of concept tests this literally. It hashes the entire contract store immediately before the cutover and immediately after, and asserts the two hashes are equal. Then it exercises a choice on a contract created before the cutover, using a post-quantum key, and the contract neither knows nor cares.

Compare that to moving every account on a public chain to a new address format.

## What I'm claiming

I want to be precise here.

The party model has been in production for years. I'm using it because it's right, and I had no part in inventing it.

I'm claiming it's the precondition for everything else in this series. A post-quantum root with disposable classical keys only works cleanly if identity is already separate from keys. If your ledger welds them together, you have to break the weld first, and that's the expensive part of your migration.

And there's a design rule that falls out, one I've turned into a test: no contract may contain a key, a key hash or a delegation id. The proof of concept scans every stored contract for every registered public key and commitment, and fails the build if it finds one.

It's a small check. It's also the reason quantum day changes policy and leaves the data alone.

## A note on what's missing

I've described signatories and controllers. I've skipped privacy, which in this family of ledgers means each party only receives the contracts it's a stakeholder in. My proof of concept doesn't do that. Everyone sees everything. Post 10 explains why I left it out and what it'll take to add.

Next: the limitation I mentioned in post 2. If every key is single-use and each commits to the next, how does a busy party sign more than one transaction at a time?
