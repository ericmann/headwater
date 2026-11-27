# Headwater benchmark results

Generated from `out/bench/results.json` by `hw-bench report`. Every number below is read from that file.

## Machine and run

| field | value |
| --- | --- |
| CPU model | AMD Ryzen 5 3400G with Radeon Vega Graphics |
| cores | 8 |
| memory (bytes) | 33568694272 |
| kernel | 7.2.15-76070215-generic |
| container CPU limit | unlimited |
| container memory limit | unlimited |
| commit | f1836cb |
| counts | full |

### Configuration

| key | value |
| --- | --- |
| adversary.escrow | false |
| adversary.tau_ms | 200 |
| algs.lane | p256 |
| algs.root | slh-dsa-sha2-128s |
| algs.static_lane | ml-dsa-44 |
| batch.interval_ms | 50 |
| batch.max_entries | 2000 |
| bench.allow_classical_static | true |
| bench.duration_secs | 30 |
| bench.lane_sweep | 1,2,4,8,16 |
| bench.parties | 3 |
| bench.target_tps | 10000 |
| bench.warmup_secs | 5 |
| demo.max_scenario_secs | 60 |
| governance.members | 3 |
| governance.threshold | 2 |
| lane.lanes_per_party | 4 |
| lane.max_uses | 10000 |
| lane.pipeline_depth | 8 |
| lane.ttl_secs | 3600 |
| limits.max_authorizations | 8 |
| limits.max_record_bytes | 65536 |
| quantum_day.min_notice_ms | 1000 |
| submit.max_sequencing_ms | 2000 |
| submit.sealed | true |

## Measurement 1: bytes per transaction

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit f1836cb.*

Bytes on the wire and in the batch log for one `Iou` transfer, per mode. The Falcon-512 row is measured for size only and is not wired into the ledger.

| mode | authorization bytes | key, signature and next commitment bytes | envelope bytes | note |
| --- | --- | --- | --- | --- |
| headwater-p256 | 209 | 129 | 351 |  |
| headwater-ed25519 | 208 | 128 | 350 |  |
| direct-ecdsa | 176 | 96 | 318 |  |
| direct-mldsa44 | 2532 | 2452 | 2674 |  |
| direct-falcon512 | 778 | 698 | 920 | not wired into the ledger |

## Measurement 2: sign and verify time per scheme

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit f1836cb.*

Single thread, nanoseconds per operation.

| scheme | operation | operations | median ns | p99 ns |
| --- | --- | --- | --- | --- |
| slh-dsa-sha2-128s | sign | 1000 | 165636265 | 182020389 |
| slh-dsa-sha2-128s | verify | 10000 | 156425 | 195665 |
| ml-dsa-65 | sign | 10000 | 1378288 | 6139436 |
| ml-dsa-65 | verify | 10000 | 289168 | 438602 |
| ml-dsa-44 | sign | 10000 | 886024 | 3808593 |
| ml-dsa-44 | verify | 10000 | 186135 | 278078 |
| p256 | sign | 10000 | 203795 | 296278 |
| p256 | verify | 10000 | 357310 | 518675 |
| ed25519 | sign | 10000 | 47961 | 75122 |
| ed25519 | verify | 10000 | 86353 | 117033 |
| falcon-512 | sign | 10000 | 311128 | 520134 |
| falcon-512 | verify | 10000 | 20530 | 29090 |

## Measurement 3: in-process throughput

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit f1836cb.*

`apply` calls per second through `build_batch`, single thread, submissions pre-signed.

| mode | transactions | accepted | apply calls per second |
| --- | --- | --- | --- |
| headwater-p256 | 20000 | 20000 | 2657.5198006435476 |
| headwater-ed25519 | 20000 | 20000 | 10532.038799580167 |
| direct-ecdsa | 20000 | 20000 | 2764.0784384009826 |
| direct-mldsa44 | 20000 | 20000 | 4923.043917778672 |

## Measurement 4: end-to-end throughput and latency

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit f1836cb.*

Accepted transactions per second through compose, and submit-to-batch latency percentiles.

| mode | parties | duration secs | accepted | transactions per second | p50 ms | p99 ms |
| --- | --- | --- | --- | --- | --- | --- |
| headwater-p256 | 3 | 30 | 9166 | 305.53333333333336 | 35.821 | 99.691 |
| headwater-ed25519 | 3 | 30 | 5441 | 181.36666666666667 | 48.521 | 104.946 |
| direct-ecdsa | 3 | 30 | 2076 | 69.2 | 97.305 | 119.578 |
| direct-mldsa44 | 3 | 30 | 1840 | 61.333333333333336 | 98.612 | 118.813 |

## Measurement 5: lane sweep

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit f1836cb.*

End-to-end throughput per party against the number of lanes, with the re-anchors observed during it.

| mode | lanes | transactions per second per party | re-anchors |
| --- | --- | --- | --- |
| headwater-p256 | 1 | 20.233333333333334 | 0 |
| headwater-p256 | 2 | 19.055555555555554 | 0 |
| headwater-p256 | 4 | 17.98888888888889 | 0 |
| headwater-p256 | 8 | 15.344444444444443 | 0 |
| headwater-p256 | 16 | 17.566666666666666 | 0 |

## Measurement 6: single-use key derivation

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit f1836cb.*

Keys derived per second, per lane algorithm.

| algorithm | keys derived | keys per second |
| --- | --- | --- |
| p256 | 10000 | 10167.778957797105 |
| ed25519 | 10000 | 42028.07059878661 |

## Measurement 7: delegation cost

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit f1836cb.*

Bytes and verify time of one delegation, per root algorithm. The re-anchors observed during the lane sweep are in the last column of its table.

| root algorithm | delegation bytes | verifications | verify median ns | verify p99 ns |
| --- | --- | --- | --- | --- |
| slh-dsa-sha2-128s | 8004 | 10000 | 161334 | 174895 |
| ml-dsa-65 | 3457 | 10000 | 290218 | 455222 |

## Measurement 8: storage arithmetic

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit f1836cb.*

Bytes per day at the target rate, computed from measurement 1; arithmetic, not measured.

| mode | envelope bytes | target transactions per second | bytes per day | kind |
| --- | --- | --- | --- | --- |
| headwater-p256 | 351 | 10000 | 303264000000 | arithmetic |
| headwater-ed25519 | 350 | 10000 | 302400000000 | arithmetic |
| direct-ecdsa | 318 | 10000 | 274752000000 | arithmetic |
| direct-mldsa44 | 2674 | 10000 | 2310336000000 | arithmetic |
| direct-falcon512 | 920 | 10000 | 794880000000 | arithmetic |

## Measurement 9: Merkle-variant arithmetic

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit f1836cb.*

Extra bytes per delegation for a Merkle variant, one hash per level of the tree; arithmetic, the variant is not built.

| log2 of N | N | extra bytes | kind |
| --- | --- | --- | --- |
| 10 | 1024 | 320 | arithmetic |
| 16 | 65536 | 512 | arithmetic |
| 20 | 1048576 | 640 | arithmetic |

## What this report is

This is one machine, one ordering node and Rust reference implementations. The numbers show how the design behaves on that machine; they are not a claim about other hardware, a replicated ordering service or optimised implementations.
