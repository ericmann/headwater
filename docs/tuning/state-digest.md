# Tuning: the cost of `state_digest` (P3-04)

`state_digest` (PROTO section 10, last line) is `H("hw/state/v1", canonical list of active
contracts ordered by id)`. The ledger recomputes it for every batch, over every active contract,
so its cost grows with the store. This note measures that cost, tries the one avoidable part
(encoding every contract again for each digest) and records whether it earned its place. The
digest's value was not allowed to change.

## The sweep

`hw-bench digest-sweep` builds a state with that many active `Iou`s (one party, one `Chain`
lane, signed creates through the ledger's own `apply`), times `state_digest` 21 times over it
and takes the median, then applies 2000 more creates through `build_batch` (batches of
`batch.max_entries`) and reports the rate. Release build, one thread, one machine.

| active contracts | digest median before (ns) | digest median after (ns) | apply calls per second before | apply calls per second after |
|---|---|---|---|---|
| 100 | 57061 | 56261 | 2790.777315414971 | 2796.3195591376275 |
| 1000 | 619957 | 707889 | 2742.1603896741535 | 2732.5141775917446 |
| 10000 | 8795519 | 7152642 | 2781.09321556579 | 2758.3701459436543 |
| 50000 | 44605650 | 35681598 | 2619.0070210091417 | 2740.833301523679 |

"After" keeps each contract's canonical bytes beside it in `State` and hashes the stored
bytes; every insertion and removal went through one pair of methods that kept the two maps in
step, and the digest fell back to encoding when they were not the same set. The digest cost is
about 0.9 microseconds per contract before and about 0.7 after at the large sizes (hashing, not
encoding, is most of it), and the difference at 1000 contracts is within noise (it went the
other way). The apply rate does not move: a batch is hashed once, and 2000 creates cost far more
to verify and apply than the digest over even 50000 contracts.

## The full benchmark

One full `./scripts/bench.sh` before and one after, same machine, same commit apart from the
change, nothing else running.

| run | `e2e.headwater-p256.tps` | `e2e.headwater-ed25519.tps` | `e2e.direct-ecdsa.tps` | `e2e.direct-mldsa44.tps` |
|---|---|---|---|---|
| before | 303.06666666666666 | 179.86666666666667 | 66.23333333333333 | 63.36666666666667 |
| after | 304.6666666666667 | 202.2 | 82.76666666666667 | 63.36666666666667 |

## Decision

Rule: keep the change if the full run's `e2e.headwater-p256.tps` rose by at least 20 percent.
It rose by 0.5 percent (303.07 to 304.67). **The change is not kept**: `digest.rs`, `state.rs`
and `interpret.rs` of `hw-ledger` are as they were. The other modes moved by more than that
(ed25519 by 12 percent, direct-ecdsa by 25 percent), but run-to-run variation of one full run is
of that size here, and none of them is the metric of the rule.

What stays: the sweep (`hw-bench digest-sweep`, the counts in `sweeps.rs`), the property test
`state_digest_equals_a_naive_recomputation` in `crates/hw-ledger/tests/properties.rs` (it builds
arbitrary sequences of creates, transfers and redemptions through `apply` and compares the
ledger's digest with a recomputation written from PROTO section 10 after every step), and this
record.
