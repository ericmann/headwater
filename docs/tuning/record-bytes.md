# Tuning: limits.max_record_bytes

The key is the largest canonical record a domain accepts. Reassignment added the largest
records the ledger carries, because an `Assign` and a `Reclaim` carry evidence from another
domain. Default: 65536.

## How it was measured

The size of a `Reclaim` on an ML-DSA-44 lane is the benchmark key
`reassign_sizes.ml-dsa-44.reclaim_bytes` (`hw-bench static`), which `hw-bench check` holds
to the exact value in `docs/bench/thresholds.toml`.

The largest record of each network and accumulating-authorization scenario was taken once,
by running the scenario in process and encoding every entry of every domain's batch feed.
`S17` stops a process and runs only over compose; it was not measured, and its records are
an `Unassign` and an `Assign` of the same shapes as those of the other scenarios.

## Results

| what | bytes | share of 65536 |
|---|---|---|
| `Reclaim`, ML-DSA-44 lane (`reassign_sizes.ml-dsa-44.reclaim_bytes`) | 15045 | 23 % |
| `Assign`, ML-DSA-44 lane (`reassign_sizes.ml-dsa-44.assign_bytes`) | 8965 | 14 % |
| `DomainLink` with the threshold of approvals (`reassign_sizes.p256.domain_link_bytes`) | 15758 | 24 % |

| scenario | largest record | its kind | largest submission |
|---|---|---|---|
| S13 | 15758 | `DomainLink` | 354 |
| S14 | 15758 | `DomainLink` | 4319 |
| S15 | 15758 | `DomainLink` | 4319 |
| S16 | 15758 | `DomainLink` | 4351 |
| S18 | 15758 | `DomainLink` | 4319 |
| S19 | 15758 | `DomainLink` | 10399 |
| S20 | 8005 | `Delegation` | 1057 |
| S21 | 15758 | `DomainLink` | 8076 |

Before and after are the same: the default was 65536 before reassignment existed, the
reassignment rules left it there, and nothing here changes it.

## Decision

The rule: raise the default only if it is below the measured `Reclaim` size, to the next
power of two above twice that size. 65536 is above 15045, so the default stays 65536 and
`docs/CLAIMS.md` gains no claim about it.
