# Headwater benchmark results, 3 runs side by side

Generated from the results files of the runs and `median.json` by `hw-bench report`. Every number below is read from them.

## Machine and run

| field | value |
| --- | --- |
| CPU model | unknown |
| cores | 8 |
| memory (bytes) | 24632393728 |
| kernel | 7.0.14-linuxkit |
| container CPU limit | unlimited |
| container memory limit | unlimited |
| commit | f16885a |
| Docker server version | 29.8.2 |
| runs | 3 |
| counts | full |

## Measurement 1: bytes per transaction

*Machine: unknown; 8 cores; commit f16885a.*

Bytes on the wire and in the batch log for one `Iou` transfer, per mode, and the key and signature bytes of each scheme.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| schemes.ed25519.pk_bytes | 32 | 32 | 32 | 32 | 32 | 32 |  |
| schemes.ed25519.sig_bytes | 64 | 64 | 64 | 64 | 64 | 64 |  |
| schemes.falcon-512.pk_bytes | 897 | 897 | 897 | 897 | 897 | 897 |  |
| schemes.falcon-512.sig_bytes | 666 | 666 | 666 | 666 | 666 | 666 |  |
| schemes.ml-dsa-44.pk_bytes | 1312 | 1312 | 1312 | 1312 | 1312 | 1312 |  |
| schemes.ml-dsa-44.sig_bytes | 2420 | 2420 | 2420 | 2420 | 2420 | 2420 |  |
| schemes.ml-dsa-65.pk_bytes | 1952 | 1952 | 1952 | 1952 | 1952 | 1952 |  |
| schemes.ml-dsa-65.sig_bytes | 3309 | 3309 | 3309 | 3309 | 3309 | 3309 |  |
| schemes.p256.pk_bytes | 33 | 33 | 33 | 33 | 33 | 33 |  |
| schemes.p256.sig_bytes | 64 | 64 | 64 | 64 | 64 | 64 |  |
| schemes.slh-dsa-sha2-128s.pk_bytes | 32 | 32 | 32 | 32 | 32 | 32 |  |
| schemes.slh-dsa-sha2-128s.sig_bytes | 7856 | 7856 | 7856 | 7856 | 7856 | 7856 |  |
| sizes.direct-ecdsa.authorization_bytes | 176 | 176 | 176 | 176 | 176 | 176 |  |
| sizes.direct-ecdsa.core_bytes | 96 | 96 | 96 | 96 | 96 | 96 |  |
| sizes.direct-ecdsa.envelope_bytes | 318 | 318 | 318 | 318 | 318 | 318 |  |
| sizes.direct-falcon512.authorization_bytes | 778 | 778 | 778 | 778 | 778 | 778 |  |
| sizes.direct-falcon512.core_bytes | 698 | 698 | 698 | 698 | 698 | 698 |  |
| sizes.direct-falcon512.envelope_bytes | 920 | 920 | 920 | 920 | 920 | 920 |  |
| sizes.direct-mldsa44.authorization_bytes | 2532 | 2532 | 2532 | 2532 | 2532 | 2532 |  |
| sizes.direct-mldsa44.core_bytes | 2452 | 2452 | 2452 | 2452 | 2452 | 2452 |  |
| sizes.direct-mldsa44.envelope_bytes | 2674 | 2674 | 2674 | 2674 | 2674 | 2674 |  |
| sizes.headwater-ed25519.authorization_bytes | 208 | 208 | 208 | 208 | 208 | 208 |  |
| sizes.headwater-ed25519.core_bytes | 128 | 128 | 128 | 128 | 128 | 128 |  |
| sizes.headwater-ed25519.envelope_bytes | 350 | 350 | 350 | 350 | 350 | 350 |  |
| sizes.headwater-p256.authorization_bytes | 209 | 209 | 209 | 209 | 209 | 209 |  |
| sizes.headwater-p256.core_bytes | 129 | 129 | 129 | 129 | 129 | 129 |  |
| sizes.headwater-p256.envelope_bytes | 351 | 351 | 351 | 351 | 351 | 351 |  |

## Measurement 2: sign and verify time per scheme

*Machine: unknown; 8 cores; commit f16885a.*

Single thread, nanoseconds per operation.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| primitives.ed25519.sign.median_ns | 16666 | 16666 | 17458 | 16666 | 16666 | 17458 |  |
| primitives.ed25519.sign.p99_ns | 20083 | 23792 | 22708 | 22708 | 20083 | 23792 | yes |
| primitives.ed25519.verify.median_ns | 25000 | 24583 | 24750 | 24750 | 24583 | 25000 |  |
| primitives.ed25519.verify.p99_ns | 29875 | 32250 | 28833 | 29875 | 28833 | 32250 | yes |
| primitives.falcon-512.sign.median_ns | 149583 | 153792 | 152625 | 152625 | 149583 | 153792 |  |
| primitives.falcon-512.sign.p99_ns | 168042 | 173042 | 175291 | 173042 | 168042 | 175291 |  |
| primitives.falcon-512.verify.median_ns | 14125 | 14042 | 14000 | 14042 | 14000 | 14125 |  |
| primitives.falcon-512.verify.p99_ns | 19666 | 17625 | 18375 | 18375 | 17625 | 19666 | yes |
| primitives.ml-dsa-44.sign.median_ns | 296542 | 295417 | 292958 | 295417 | 292958 | 296542 |  |
| primitives.ml-dsa-44.sign.p99_ns | 1236834 | 1220167 | 1219833 | 1220167 | 1219833 | 1236834 |  |
| primitives.ml-dsa-44.verify.median_ns | 62125 | 62584 | 63583 | 62584 | 62125 | 63583 |  |
| primitives.ml-dsa-44.verify.p99_ns | 70625 | 74250 | 73792 | 73792 | 70625 | 74250 |  |
| primitives.ml-dsa-65.sign.median_ns | 518542 | 517667 | 507041 | 517667 | 507041 | 518542 |  |
| primitives.ml-dsa-65.sign.p99_ns | 2083542 | 2082000 | 2027583 | 2082000 | 2027583 | 2083542 |  |
| primitives.ml-dsa-65.verify.median_ns | 96417 | 96125 | 98542 | 96417 | 96125 | 98542 |  |
| primitives.ml-dsa-65.verify.p99_ns | 110083 | 108834 | 111959 | 110083 | 108834 | 111959 |  |
| primitives.p256.sign.median_ns | 91292 | 92000 | 92959 | 92000 | 91292 | 92959 |  |
| primitives.p256.sign.p99_ns | 115375 | 109958 | 148000 | 115375 | 109958 | 148000 | yes |
| primitives.p256.verify.median_ns | 144459 | 146875 | 144208 | 144459 | 144208 | 146875 |  |
| primitives.p256.verify.p99_ns | 179958 | 180583 | 178500 | 179958 | 178500 | 180583 |  |
| primitives.slh-dsa-sha2-128s.sign.median_ns | 140576208 | 139177250 | 136586000 | 139177250 | 136586000 | 140576208 |  |
| primitives.slh-dsa-sha2-128s.sign.p99_ns | 148490542 | 147999708 | 144105541 | 147999708 | 144105541 | 148490542 |  |
| primitives.slh-dsa-sha2-128s.verify.median_ns | 128250 | 127500 | 184167 | 128250 | 127500 | 184167 | yes |
| primitives.slh-dsa-sha2-128s.verify.p99_ns | 159333 | 155542 | 220958 | 159333 | 155542 | 220958 | yes |

## Measurement 3: in-process throughput

*Machine: unknown; 8 cores; commit f16885a.*

`apply` calls per second through `build_batch`, single thread, submissions pre-signed.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| inprocess.direct-ecdsa.apply_per_second | 6461.495948871423 | 6450.245694583311 | 6467.118855420695 | 6461.495948871423 | 6450.245694583311 | 6467.118855420695 |  |
| inprocess.direct-mldsa44.apply_per_second | 14762.717915957623 | 14430.322849533746 | 14671.05075416705 | 14671.05075416705 | 14430.322849533746 | 14762.717915957623 |  |
| inprocess.headwater-ed25519.apply_per_second | 34947.73675180445 | 35079.972532521824 | 34939.23514967556 | 34947.73675180445 | 34939.23514967556 | 35079.972532521824 |  |
| inprocess.headwater-p256.apply_per_second | 6488.3693418263965 | 6470.016095957233 | 6458.0824435575705 | 6470.016095957233 | 6458.0824435575705 | 6488.3693418263965 |  |

## Measurement 4: end-to-end throughput and latency

*Machine: unknown; 8 cores; commit f16885a.*

Accepted transactions per second through compose, and submit-to-batch latency percentiles.

| key | driver | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| e2e.direct-ecdsa.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 51.098 | 51.063 | 51.152 | 51.098 | 51.063 | 51.152 |  |
| e2e.direct-ecdsa.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 98.554 | 98.633 | 98.789 | 98.633 | 98.554 | 98.789 |  |
| e2e.direct-ecdsa.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1076.3333333333333 | 1072.8666666666666 | 1073.4666666666667 | 1073.4666666666667 | 1072.8666666666666 | 1076.3333333333333 |  |
| e2e.direct-mldsa44.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 26.533 | 26.611 | 26.537 | 26.537 | 26.533 | 26.611 |  |
| e2e.direct-mldsa44.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 66.158 | 66.136 | 66.161 | 66.158 | 66.136 | 66.161 |  |
| e2e.direct-mldsa44.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1277.0666666666666 | 1277.6333333333334 | 1277.5333333333333 | 1277.5333333333333 | 1277.0666666666666 | 1277.6333333333334 |  |
| e2e.headwater-ed25519.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 28.069 | 28.073 | 28.025 | 28.069 | 28.025 | 28.073 |  |
| e2e.headwater-ed25519.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 66.826 | 66.753 | 66.687 | 66.753 | 66.687 | 66.826 |  |
| e2e.headwater-ed25519.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1719.5666666666666 | 1724.9333333333334 | 1723.6 | 1723.6 | 1719.5666666666666 | 1724.9333333333334 |  |
| e2e.headwater-p256.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 49.056 | 48.977 | 49.66 | 49.056 | 48.977 | 49.66 |  |
| e2e.headwater-p256.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 98.869 | 98.575 | 98.665 | 98.665 | 98.575 | 98.869 |  |
| e2e.headwater-p256.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1071.5 | 1069.8 | 1067.7 | 1069.8 | 1067.7 | 1071.5 |  |

## Measurement 5: lane sweep

*Machine: unknown; 8 cores; commit f16885a.*

End-to-end throughput per party against the number of lanes, with the re-anchors observed during it.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| lane_sweep.headwater-p256.1.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.1.tps_per_party | 160.0 | 160.0 | 160.0 | 160.0 | 160.0 | 160.0 |  |
| lane_sweep.headwater-p256.16.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.16.tps_per_party | 53.56666666666666 | 53.44444444444445 | 53.94444444444445 | 53.56666666666666 | 53.44444444444445 | 53.94444444444445 |  |
| lane_sweep.headwater-p256.2.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.2.tps_per_party | 288.72222222222223 | 288.0111111111111 | 289.65555555555557 | 288.72222222222223 | 288.0111111111111 | 289.65555555555557 |  |
| lane_sweep.headwater-p256.4.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.4.tps_per_party | 181.13333333333333 | 181.13333333333333 | 180.46666666666667 | 181.13333333333333 | 180.46666666666667 | 181.13333333333333 |  |
| lane_sweep.headwater-p256.8.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.8.tps_per_party | 98.96666666666665 | 98.42222222222222 | 98.78888888888889 | 98.78888888888889 | 98.42222222222222 | 98.96666666666665 |  |

## Measurement 6: single-use key derivation

*Machine: unknown; 8 cores; commit f16885a.*

Keys derived per second, per lane algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| derivation.ed25519.keys_per_second | 124063.44967081439 | 124222.95899411303 | 120872.76177640654 | 124063.44967081439 | 120872.76177640654 | 124222.95899411303 |  |
| derivation.p256.keys_per_second | 22706.19637135591 | 22395.660036415837 | 22597.0869548357 | 22597.0869548357 | 22395.660036415837 | 22706.19637135591 |  |

## Measurement 7: delegation cost

*Machine: unknown; 8 cores; commit f16885a.*

Bytes and verify time of one delegation, per root algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| delegations.ml-dsa-65.delegation_bytes | 3457 | 3457 | 3457 | 3457 | 3457 | 3457 |  |
| delegations.ml-dsa-65.verify_median_ns | 96292 | 96791 | 99333 | 96791 | 96292 | 99333 |  |
| delegations.ml-dsa-65.verify_p99_ns | 105750 | 110791 | 113542 | 110791 | 105750 | 113542 |  |
| delegations.slh-dsa-sha2-128s.delegation_bytes | 8004 | 8004 | 8004 | 8004 | 8004 | 8004 |  |
| delegations.slh-dsa-sha2-128s.verify_median_ns | 132125 | 131875 | 131958 | 131958 | 131875 | 132125 |  |
| delegations.slh-dsa-sha2-128s.verify_p99_ns | 162625 | 158084 | 162458 | 162458 | 158084 | 162625 |  |

## Measurement 8: storage arithmetic

*Machine: unknown; 8 cores; commit f16885a.*

Bytes per day at the target rate, computed from measurement 1; arithmetic, not measured.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| storage.direct-ecdsa.bytes_per_day | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 |  |
| storage.direct-falcon512.bytes_per_day | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 |  |
| storage.direct-mldsa44.bytes_per_day | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 |  |
| storage.headwater-ed25519.bytes_per_day | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 |  |
| storage.headwater-p256.bytes_per_day | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 |  |

## Measurement 9: Merkle-variant arithmetic

*Machine: unknown; 8 cores; commit f16885a.*

Extra bytes per delegation for a Merkle variant, one hash per level of the tree; arithmetic, the variant is not built.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| merkle.10.extra_bytes | 320 | 320 | 320 | 320 | 320 | 320 |  |
| merkle.16.extra_bytes | 512 | 512 | 512 | 512 | 512 | 512 |  |
| merkle.20.extra_bytes | 640 | 640 | 640 | 640 | 640 | 640 |  |

## What this report is

This is one machine, one ordering node and Rust reference implementations. The numbers show how the design behaves on that machine; they are not a claim about other hardware, a replicated ordering service or optimised implementations.
