---
title: "The Paper"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 12 of 12
date: 2027-01-14
needs: outside review done; preprint live
---

The white paper is up.

**Post-Quantum Financial Ledgers at Contemporary Speed**
[[ERIC: preprint link, and the date it was posted.]]

It pulls the last eleven posts into one document, with the protocol specified precisely enough to implement, a security argument, a prior-art comparison, measurements, and a ranked list of what's still open.

The reference implementation is here: [[ERIC: repository link.]] Apache 2.0.

## The design in five sentences

Every party on the ledger is identified by a post-quantum root key that signs rarely. The root authorizes lanes of single-use elliptic-curve keys, each hidden behind a hash until the transaction that spends it. Every validity decision uses record time assigned by an ordering service that signs with a post-quantum key, so a classical key recovered after the fact authorizes nothing and proves nothing. A scheduled, governance-signed cutover retires classical signatures on a known date without touching a single contract, because contracts name parties and never keys. Multi-party control lives in contracts, with no threshold cryptography anywhere.

## What changed between the posts and the paper

Writing in public for six weeks while building the thing turned up problems. That was the idea.

- **The grace policy is gone.** Post 7 tells the story. Under record-time rules it had nothing to do.
- **A bad signature closes a lane.** Early drafts treated it as an ordinary rejection. A key that matches the open commitment is public the moment it's sequenced, valid signature or not.
- **The pipelining leak.** Found while writing validator rules (post 6). The paper states it as a known limitation with a holder-side mitigation, and measures it.
- **Honest byte accounting.** "129 bytes" is key material. The paper reports whole-envelope sizes next to it.

[[ERIC: anything the outside reviewer changed. Name them if they've agreed to be named. If the security argument was restructured, say how.]]

[[ERIC: anything readers caught during the series.]]

## What's still open

The paper has a table of these in priority order. The top of it:

1. **The ordering trust model.** A dishonest ordering operator with a fast enough machine can front-run a revealed key. The proof of concept demonstrates this. Closing it takes a fault-tolerant ordering group and encrypt-then-order submission.
2. **A formal proof.** The paper has a security argument and a set of stated assumptions. It doesn't have game-based definitions and a reduction. [[ERIC: update if the reviewer got further than this.]]
3. **Confidentiality.** Post 10. A hybrid-KEM design for transaction views, with real sizes and a key life cycle.
4. **Cross-domain guarantees.** Post 9. Reassignment proofs, clock rules and a synchronized cutover.
5. **Root key life cycle.** If a party is the hash of its root key, losing that key is fatal. It needs pre-rotation and a recovery story.
6. **Single-use keys in HSMs.** Nobody has told me yet whether hardware modules can do this at volume.

There are eight more below those.

## On prior art

I said in post 2 that nearly every piece of this has been done before, and I meant it. KERI described hash-committed key rotation with a post-quantum rationale in 2019. Short-lived delegated keys under a long-lived one are in TLS and in at least one production ledger. Commit-reveal for quantum resistance on public chains goes back to 2018. Detection-triggered algorithm switches are patented.

What I think this paper adds is the combination, and the argument for why it holds together: a post-quantum root per party, hash-committed classical keys bounded by record time, post-quantum-attested ordering as the thing that keeps the scheme sound after the curve falls, a scheduled cutover, and contract-level multi-party control in place of threshold signatures.

The paper has a table mapping each element to its closest prior work. If I've missed something, or mischaracterized something, tell me and I'll fix it in the next revision.

## Why I published it

I could have kept this in a drawer, or filed a patent on it.

[[ERIC: check the next two paragraphs match how you want to tell this.]]

I looked into the patent. The individual pieces are too well anticipated for a broad claim, and a narrow one would cost years and five figures to defend. More to the point, payment infrastructure doesn't get built on protocols with a patent hanging over them.

Publishing does what I wanted. The design is dated and public. Nobody else can patent it. Anyone can build on it. The code is Apache 2.0 with a NOTICE file, so anyone who uses it carries the attribution with them.

[[ERIC: whatever you want to say about what you're hoping comes of it. Keep it or cut it.]]

## How to tell me I'm wrong

I'd rather hear it now than after someone builds on this.

- Break the protocol. `docs/protocol.md` in the repository is short. Scenario S12 is the attack I already know about. Find another.
- Run the benchmarks on your hardware and send me the report.
- If you run HSMs for a living, tell me what single-use key derivation at a few thousand per second looks like on real hardware.
- If you can see a validator-side fix for the pipelining leak, I'll credit you in the next revision.

[[ERIC: contact. Email, Mastodon, issues on the repo.]]

Thanks for reading all twelve.
