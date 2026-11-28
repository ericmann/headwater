# The problem

This page states the threat the design answers, explains why replacing every classical signature with a post-quantum one does not work at ledger volume, and gives the design's answer in five sentences. It motivates `PROTO §3` (algorithms), `PROTO §4` (identity and delegation), `PROTO §6` (submissions), `PROTO §9` (the quantum day) and `PROTO §10` (contracts), and the rest of the guide explains each of them in turn. It states no rule; `docs/protocol.md` does.

## The threat

A ledger keeps signatures. Anyone can record them today, and a signature made with a classical scheme (**ECDSA** over P-256, or **Ed25519**) stays valid evidence only while nobody can compute the private key from the public key. A sufficiently large quantum computer would make that computation possible. The ledger cannot know when that happens, and this guide gives no date for it and no estimate of the machine it needs.

Three properties of a ledger make the exposure worse than it is for a session key.

- Recording is cheap and happens now. An attacker needs no quantum computer today, only a copy of the public keys and signatures, and can compute on them later.
- Identities live for years. A party that registers a classical key today expects it to name the same owner far into the future.
- A signature is evidence later. A contract, a transfer or an approval is checked after the fact by people who were not present, so a forged signature that is indistinguishable from a real one destroys the record, not only a session.

## Why post-quantum signatures cannot simply replace classical ones

The post-quantum signature schemes this repository uses are **ML-DSA** (FIPS 204), **SLH-DSA** (FIPS 205) and, for comparison only, Falcon-512. They resist the attack above. Their cost at ledger volume is bytes. Sizes below are exact and come from `docs/bench/thresholds.toml`, the keys `schemes.<scheme>.sig_bytes` and `schemes.<scheme>.pk_bytes`.

| scheme | signature (bytes) | public key (bytes) | signature as a multiple of a P-256 signature |
| --- | --- | --- | --- |
| P-256 ECDSA | 64 | 33 | 1 |
| Ed25519 | 64 | 32 | 1 |
| Falcon-512 | 666 | 897 | 10.4 |
| ML-DSA-44 | 2420 | 1312 | 37.8 |
| ML-DSA-65 | 3309 | 1952 | 51.7 |
| SLH-DSA-SHA2-128s | 7856 | 32 | 123 |

A transaction carries more than a signature, so the figure that matters is the whole envelope of one transfer. In the baseline mode where every transaction is signed with ML-DSA-44 the envelope is 2674 bytes (`C-13`), against 351 bytes for the same transfer on a lane of single-use P-256 keys (`C-05`). That is 7.62 times as many bytes (`C-16`). A baseline signed with Falcon-512 is 2.62 times as many (`C-17`). The saving this design claims is bytes. It claims no saving in CPU time.

Timings, one thread of the measuring machine, medians from `docs/bench/RESULTS.md`, show why the cost is not simply a matter of speed.

- Signing with ML-DSA-44 takes 881000 ns (`C-25`) and with P-256 196000 ns (`C-29`): about 4.5 times as long.
- Verifying with ML-DSA-44 takes 187000 ns (`C-26`) and with P-256 347000 ns (`C-30`): about 0.54 times as long, so verification is not where a post-quantum scheme loses.
- Signing with SLH-DSA-SHA2-128s takes 165000000 ns (`C-21`), about 840 times the P-256 figure. Signing with ML-DSA-65 takes 1380000 ns (`C-23`), about 7 times it.

A scheme with a small public key and a small signature does not exist among the standardized post-quantum choices, and a ledger that signs every transaction with one pays the byte cost on every transaction, in every batch, in every copy of the log. A scheme that is cheap to verify but 38 times as large still multiplies the log.

## The design's answer

1. A post-quantum root key identifies each party and signs rarely, once per lane delegation rather than once per transaction (`PROTO §4`).
2. Transactions are signed with lanes of single-use classical keys, each key revealed once and committed to beforehand by a hash, so a key that has been used is of no use to a later attacker (`PROTO §6`).
3. Validity is decided on the record time that the ordering service attests, not on any time the submitter states, so a signature is judged by when the ledger recorded it (`PROTO §6`, `C-06`).
4. A scheduled cutover, the quantum day, moves lanes to a post-quantum key without changing any contract or the state digest (`PROTO §9`, `C-11`).
5. Control by several parties is expressed in contracts as ordinary single-party authorizations, with no threshold signature (`PROTO §10`, `C-09`).

Prior art for the parts is named in `15-prior-art.md`. What the repository claims is the combination and the argument that it holds together, with its limits stated in the claims ledger (`C-33` to `C-38`).
