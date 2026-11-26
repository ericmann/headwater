---
title: "Numbers"
series: "Post-Quantum Ledgers at Contemporary Speed"
part: 11 of 12
date: 2027-01-12
needs: benchmark results
---

Ten posts of arithmetic and argument. Time to measure something.

The proof of concept is a Rust workspace that runs in Docker: one ordering service, three participants, and a benchmark harness. It's open source under Apache 2.0.

[[ERIC: repository link.]]

Before any numbers, here's what they are and aren't.

## What I measured on

[[POC: machine description. CPU model, cores, memory, kernel, Docker version, commit hash.]]

One machine. One ordering node. Reference implementations of every primitive, in Rust, with no hardware acceleration I didn't get for free. Three runs of each measurement, median reported.

These numbers tell you how the modes compare with each other on the same box. They don't tell you what a production deployment would do. If you quote them, quote the ratios.

## The modes

Every measurement compares the same ledger with a different thing signing each transaction.

| Mode | What signs |
| --- | --- |
| This design, P-256 | A single-use key from a lane |
| This design, Ed25519 | Same, different curve |
| Direct ECDSA | A long-lived P-256 key. The classical baseline, no quantum protection at all |
| Direct ML-DSA-44 | A post-quantum key on every transaction |
| Falcon-512 | Measured for size and sign/verify cost only |

## Bytes

This is the claim the design stands on, so it goes first. Post 3 predicted 129 bytes of key material per transaction against 2,420 for ML-DSA-44.

[[POC: measurement 1. Authorization bytes and whole-envelope bytes per mode, as a table.]]

[[ERIC: one or two sentences reacting to the result. If whole-envelope bytes narrow the ratio, say so plainly. The identifiers and the command are the same size in every mode, so the ratio on the full envelope will be less dramatic than on the signature alone.]]

At an illustrative 10,000 transactions per second, per replica, per day:

[[POC: measurement 8. Storage per day per mode. Labelled as arithmetic from measured sizes.]]

## Signing and verifying

I said in post 3 that CPU is roughly a wash and that anyone claiming otherwise is wrong. Here's the check on me.

[[POC: measurement 2. Sign and verify time per operation, median and p99, per scheme, including SLH-DSA.]]

[[ERIC: react. The SLH-DSA signing time is going to look alarming next to everything else. The point to make is how rarely it runs: once per lane, where the others run once per transaction.]]

One cost this design has that the others don't is deriving a fresh key pair for every transaction.

[[POC: measurement 6. Single-use key derivation rate for both curves.]]

## Throughput and latency

First through the state machine alone, single thread, no network:

[[POC: measurement 3. Validated transactions per second per mode.]]

Then end to end through Docker, participants submitting over HTTP to the sequencer:

[[POC: measurement 4. Accepted transactions per second, p50 and p99 latency, per mode.]]

[[ERIC: react. If end-to-end numbers are nearly identical across modes, that's the honest headline: the network and batching dominate, and signature choice barely moves throughput. The argument for this design was always bytes.]]

## Lanes

Post 6 claimed per-party throughput scales with lane count.

[[POC: measurement 5. Throughput per party at 1, 2, 4, 8 and 16 lanes. A chart if there is one, otherwise the table.]]

[[ERIC: react. Where does it stop scaling, and what's the bottleneck when it does?]]

And the cost of the failure handling from that post: how often a lane had to be abandoned and re-anchored during the run.

[[POC: measurement 7. Delegation bytes and verify time per root algorithm; re-anchor count during the lane sweep.]]

## The variant I didn't build

For completeness, the Merkle alternative from post 6, as arithmetic:

[[POC: measurement 9. Extra bytes per transaction for 2^10, 2^16 and 2^20 keys per delegation.]]

## What surprised me

[[ERIC: this section is yours. Two or three things the measurements showed that the design posts didn't predict. If nothing surprised you, cut the section.]]

## What these numbers don't show

**Confidentiality.** Per post 10, the proof of concept doesn't encrypt views. A full system adds roughly a kilobyte per recipient per view, in every mode. That narrows every ratio on this page.

**A real ordering layer.** One sequencer on one box. A fault-tolerant ordering group adds latency and its own signatures.

**HSMs.** Keys here live in files. Deriving and using thousands of single-use keys a second inside a hardware module is an open operational question, and it could be the thing that decides whether this design is practical. I don't have that measurement.

**Scale.** Three parties. The lane table at a million parties is a different animal.

## Run it yourself

```bash
git clone [[ERIC: repo URL]]
cd [[ERIC: repo name]]
./scripts/demo.sh all
./scripts/bench.sh
```

The first command runs twelve scenarios, including the attacks, and tells you which pass. The second writes the report these tables came from. If your numbers disagree with mine in some way that isn't explained by hardware, I want to know.

Last post next: the paper.
