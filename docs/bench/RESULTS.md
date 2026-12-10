# Headwater benchmark results, 3 runs side by side

Generated from the results files of the runs and `median.json` by `hw-bench report`. Every number below is read from them.

## Machine and run

| field | value |
| --- | --- |
| CPU model | Apple M4 Max |
| cores | 8 |
| memory (bytes) | 24632393728 |
| kernel | 7.0.14-linuxkit |
| container CPU limit | unlimited |
| container memory limit | unlimited |
| commit | 19c9c98 |
| Docker server version | 29.8.2 |
| runs | 3 |
| counts | full |

## Measurement 1: bytes per transaction

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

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
| schemes.ml-dsa-87.pk_bytes | 2592 | 2592 | 2592 | 2592 | 2592 | 2592 |  |
| schemes.ml-dsa-87.sig_bytes | 4627 | 4627 | 4627 | 4627 | 4627 | 4627 |  |
| schemes.p256.pk_bytes | 33 | 33 | 33 | 33 | 33 | 33 |  |
| schemes.p256.sig_bytes | 64 | 64 | 64 | 64 | 64 | 64 |  |
| schemes.p384.pk_bytes | 49 | 49 | 49 | 49 | 49 | 49 |  |
| schemes.p384.sig_bytes | 96 | 96 | 96 | 96 | 96 | 96 |  |
| schemes.slh-dsa-sha2-128s.pk_bytes | 32 | 32 | 32 | 32 | 32 | 32 |  |
| schemes.slh-dsa-sha2-128s.sig_bytes | 7856 | 7856 | 7856 | 7856 | 7856 | 7856 |  |
| sizes.cnsa.attestation_bytes | 4627 | 4627 | 4627 | 4627 | 4627 | 4627 |  |
| sizes.cnsa.evidence_bytes | 4946 | 4946 | 4946 | 4946 | 4946 | 4946 |  |
| sizes.cnsa.genesis2_bytes | 12051 | 12051 | 12051 | 12051 | 12051 | 12051 |  |
| sizes.cnsa.headwater-p384.authorization_bytes | 257 | 257 | 257 | 257 | 257 | 257 |  |
| sizes.cnsa.headwater-p384.core_bytes | 177 | 177 | 177 | 177 | 177 | 177 |  |
| sizes.cnsa.headwater-p384.envelope_bytes | 399 | 399 | 399 | 399 | 399 | 399 |  |
| sizes.cnsa.headwater-static-ml-dsa-87.authorization_bytes | 4739 | 4739 | 4739 | 4739 | 4739 | 4739 |  |
| sizes.cnsa.headwater-static-ml-dsa-87.core_bytes | 4659 | 4659 | 4659 | 4659 | 4659 | 4659 |  |
| sizes.cnsa.headwater-static-ml-dsa-87.envelope_bytes | 4881 | 4881 | 4881 | 4881 | 4881 | 4881 |  |
| sizes.cnsa.sealed2_overhead_bytes | 1658 | 1658 | 1658 | 1658 | 1658 | 1658 |  |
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
| sizes.headwater-static-ml-dsa-44.authorization_bytes | 2532 | 2532 | 2532 | 2532 | 2532 | 2532 |  |
| sizes.headwater-static-ml-dsa-44.core_bytes | 2452 | 2452 | 2452 | 2452 | 2452 | 2452 |  |
| sizes.headwater-static-ml-dsa-44.envelope_bytes | 2674 | 2674 | 2674 | 2674 | 2674 | 2674 |  |
| sizes.headwater-static-ml-dsa-65.authorization_bytes | 3421 | 3421 | 3421 | 3421 | 3421 | 3421 |  |
| sizes.headwater-static-ml-dsa-65.core_bytes | 3341 | 3341 | 3341 | 3341 | 3341 | 3341 |  |
| sizes.headwater-static-ml-dsa-65.envelope_bytes | 3563 | 3563 | 3563 | 3563 | 3563 | 3563 |  |

## Reassignment record sizes

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Canonical bytes of the records that link domains and move a contract between them, per lane algorithm, and the share of the assign that is the source's attestation in parts per million.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| reassign_sizes.cnsa.ml-dsa-87.assign_attestation_share_ppm | 314826 | 314826 | 314826 | 314826 | 314826 | 314826 |  |
| reassign_sizes.cnsa.ml-dsa-87.assign_bytes | 14697 | 14697 | 14697 | 14697 | 14697 | 14697 |  |
| reassign_sizes.cnsa.ml-dsa-87.domain_link_bytes | 21376 | 21376 | 21376 | 21376 | 21376 | 21376 |  |
| reassign_sizes.cnsa.ml-dsa-87.evidence_16_bytes | 9829 | 9829 | 9829 | 9829 | 9829 | 9829 |  |
| reassign_sizes.cnsa.ml-dsa-87.evidence_1_bytes | 9701 | 9701 | 9701 | 9701 | 9701 | 9701 |  |
| reassign_sizes.cnsa.ml-dsa-87.evidence_256_bytes | 9957 | 9957 | 9957 | 9957 | 9957 | 9957 |  |
| reassign_sizes.cnsa.ml-dsa-87.reclaim_bytes | 24302 | 24302 | 24302 | 24302 | 24302 | 24302 |  |
| reassign_sizes.cnsa.ml-dsa-87.unassign_bytes | 4897 | 4897 | 4897 | 4897 | 4897 | 4897 |  |
| reassign_sizes.cnsa.p384.assign_attestation_share_ppm | 807081 | 807081 | 807081 | 807081 | 807081 | 807081 |  |
| reassign_sizes.cnsa.p384.assign_bytes | 5733 | 5733 | 5733 | 5733 | 5733 | 5733 |  |
| reassign_sizes.cnsa.p384.domain_link_bytes | 21376 | 21376 | 21376 | 21376 | 21376 | 21376 |  |
| reassign_sizes.cnsa.p384.evidence_16_bytes | 5347 | 5347 | 5347 | 5347 | 5347 | 5347 |  |
| reassign_sizes.cnsa.p384.evidence_1_bytes | 5219 | 5219 | 5219 | 5219 | 5219 | 5219 |  |
| reassign_sizes.cnsa.p384.evidence_256_bytes | 5475 | 5475 | 5475 | 5475 | 5475 | 5475 |  |
| reassign_sizes.cnsa.p384.reclaim_bytes | 10856 | 10856 | 10856 | 10856 | 10856 | 10856 |  |
| reassign_sizes.cnsa.p384.unassign_bytes | 415 | 415 | 415 | 415 | 415 | 415 |  |
| reassign_sizes.ml-dsa-44.assign_attestation_share_ppm | 369102 | 369102 | 369102 | 369102 | 369102 | 369102 |  |
| reassign_sizes.ml-dsa-44.assign_bytes | 8965 | 8965 | 8965 | 8965 | 8965 | 8965 |  |
| reassign_sizes.ml-dsa-44.domain_link_bytes | 15758 | 15758 | 15758 | 15758 | 15758 | 15758 |  |
| reassign_sizes.ml-dsa-44.evidence_16_bytes | 6304 | 6304 | 6304 | 6304 | 6304 | 6304 |  |
| reassign_sizes.ml-dsa-44.evidence_1_bytes | 6176 | 6176 | 6176 | 6176 | 6176 | 6176 |  |
| reassign_sizes.ml-dsa-44.evidence_256_bytes | 6432 | 6432 | 6432 | 6432 | 6432 | 6432 |  |
| reassign_sizes.ml-dsa-44.reclaim_bytes | 15045 | 15045 | 15045 | 15045 | 15045 | 15045 |  |
| reassign_sizes.ml-dsa-44.unassign_bytes | 2690 | 2690 | 2690 | 2690 | 2690 | 2690 |  |
| reassign_sizes.p256.assign_attestation_share_ppm | 766149 | 766149 | 766149 | 766149 | 766149 | 766149 |  |
| reassign_sizes.p256.assign_bytes | 4319 | 4319 | 4319 | 4319 | 4319 | 4319 |  |
| reassign_sizes.p256.domain_link_bytes | 15758 | 15758 | 15758 | 15758 | 15758 | 15758 |  |
| reassign_sizes.p256.evidence_16_bytes | 3981 | 3981 | 3981 | 3981 | 3981 | 3981 |  |
| reassign_sizes.p256.evidence_1_bytes | 3853 | 3853 | 3853 | 3853 | 3853 | 3853 |  |
| reassign_sizes.p256.evidence_256_bytes | 4109 | 4109 | 4109 | 4109 | 4109 | 4109 |  |
| reassign_sizes.p256.reclaim_bytes | 8076 | 8076 | 8076 | 8076 | 8076 | 8076 |  |
| reassign_sizes.p256.unassign_bytes | 367 | 367 | 367 | 367 | 367 | 367 |  |

## Accumulating authorization

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Envelope bytes and wall time of one complete k-of-n round, and the bytes of the create that precedes the rounds.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| accumulating.2-of-3.create_bytes | 1059 | 1059 | 1059 | 1059 | 1059 | 1059 |  |
| accumulating.2-of-3.envelope_bytes | 1449 | 1449 | 1449 | 1449 | 1449 | 1449 |  |
| accumulating.2-of-3.wall_ms | 1.4767919999999999 | 1.5143330000000002 | 1.395791 | 1.4767919999999999 | 1.395791 | 1.5143330000000002 |  |
| accumulating.5-of-7.create_bytes | 2023 | 2023 | 2023 | 2023 | 2023 | 2023 |  |
| accumulating.5-of-7.envelope_bytes | 2499 | 2499 | 2499 | 2499 | 2499 | 2499 |  |
| accumulating.5-of-7.wall_ms | 2.5560840000000002 | 2.56825 | 2.391083 | 2.5560840000000002 | 2.391083 | 2.56825 |  |

## Domain scaling

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Accepted transactions per second added over independent domains on one host. Domains on one host share its cores, so the number is a floor on what separate hosts would give, not a prediction.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| domains.1.tps | 1056.2666666666667 | 1056.8 | 1054.5666666666666 | 1056.2666666666667 | 1054.5666666666666 | 1056.8 |  |
| domains.2.tps | 2067.333333333333 | 2055.4 | 2073.4 | 2067.333333333333 | 2055.4 | 2073.4 |  |
| domains.3.tps | 2717.3333333333335 | 2723.233333333333 | 2727.4333333333334 | 2723.233333333333 | 2717.3333333333335 | 2727.4333333333334 |  |

## Reassignment round trips

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Moves from `coop` to `main` per second, and the wall-clock latency from unassign submitted to assign accepted.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| reassign.coop-main.p50_ms | 293.757584 | 291.683917 | 293.014375 | 293.014375 | 291.683917 | 293.757584 |  |
| reassign.coop-main.p99_ms | 568.210917 | 528.332208 | 530.658875 | 530.658875 | 528.332208 | 568.210917 |  |
| reassign.coop-main.round_trips_per_second | 15.903461739110895 | 16.393194842498186 | 16.18806453605958 | 16.18806453605958 | 15.903461739110895 | 16.393194842498186 |  |

## Measurement 2: sign and verify time per scheme

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Single thread, nanoseconds per operation.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| primitives.ed25519.sign.median_ns | 16708 | 16625 | 17583 | 16708 | 16625 | 17583 |  |
| primitives.ed25519.sign.p99_ns | 24000 | 20375 | 22500 | 22500 | 20375 | 24000 | yes |
| primitives.ed25519.verify.median_ns | 25416 | 24584 | 24917 | 24917 | 24584 | 25416 |  |
| primitives.ed25519.verify.p99_ns | 32542 | 31333 | 30916 | 31333 | 30916 | 32542 |  |
| primitives.falcon-512.sign.median_ns | 153958 | 152583 | 156209 | 153958 | 152583 | 156209 |  |
| primitives.falcon-512.sign.p99_ns | 203334 | 177500 | 190000 | 190000 | 177500 | 203334 | yes |
| primitives.falcon-512.verify.median_ns | 13875 | 14041 | 13833 | 13875 | 13833 | 14041 |  |
| primitives.falcon-512.verify.p99_ns | 21667 | 18209 | 19959 | 19959 | 18209 | 21667 | yes |
| primitives.kem.p384-ml-kem-1024.decapsulate_us | 527.375 | 507.5 | 505.833 | 507.5 | 505.833 | 527.375 |  |
| primitives.kem.p384-ml-kem-1024.encapsulate_us | 600.291 | 580.334 | 575.708 | 580.334 | 575.708 | 600.291 |  |
| primitives.kem.x25519-ml-kem-768.decapsulate_us | 82.958 | 85.875 | 82.292 | 82.958 | 82.292 | 85.875 |  |
| primitives.kem.x25519-ml-kem-768.encapsulate_us | 60.375 | 60.5 | 60.333 | 60.375 | 60.333 | 60.5 |  |
| primitives.ml-dsa-44.sign.median_ns | 308458 | 297209 | 299875 | 299875 | 297209 | 308458 |  |
| primitives.ml-dsa-44.sign.p99_ns | 1252709 | 1243750 | 1260875 | 1252709 | 1243750 | 1260875 |  |
| primitives.ml-dsa-44.verify.median_ns | 64041 | 63083 | 64667 | 64041 | 63083 | 64667 |  |
| primitives.ml-dsa-44.verify.p99_ns | 91458 | 74792 | 75416 | 75416 | 74792 | 91458 | yes |
| primitives.ml-dsa-65.sign.median_ns | 508000 | 508083 | 503958 | 508000 | 503958 | 508083 |  |
| primitives.ml-dsa-65.sign.p99_ns | 2059417 | 2031583 | 2019167 | 2031583 | 2019167 | 2059417 |  |
| primitives.ml-dsa-65.verify.median_ns | 98041 | 96250 | 97208 | 97208 | 96250 | 98041 |  |
| primitives.ml-dsa-65.verify.p99_ns | 131875 | 111667 | 121666 | 121666 | 111667 | 131875 | yes |
| primitives.ml-dsa-87.sign.median_ns | 640833 | 631041 | 613208 | 631041 | 613208 | 640833 |  |
| primitives.ml-dsa-87.sign.p99_ns | 2345833 | 2303959 | 2197875 | 2303959 | 2197875 | 2345833 |  |
| primitives.ml-dsa-87.verify.median_ns | 154542 | 151000 | 150459 | 151000 | 150459 | 154542 |  |
| primitives.ml-dsa-87.verify.p99_ns | 212959 | 172250 | 171667 | 172250 | 171667 | 212959 | yes |
| primitives.p256.sign.median_ns | 98833 | 91584 | 97041 | 97041 | 91584 | 98833 |  |
| primitives.p256.sign.p99_ns | 123250 | 111708 | 121125 | 121125 | 111708 | 123250 | yes |
| primitives.p256.verify.median_ns | 155084 | 145334 | 144084 | 145334 | 144084 | 155084 |  |
| primitives.p256.verify.p99_ns | 201542 | 178375 | 178916 | 178916 | 178375 | 201542 | yes |
| primitives.p384.sign.median_ns | 242625 | 233833 | 232750 | 233833 | 232750 | 242625 |  |
| primitives.p384.sign.p99_ns | 302167 | 269416 | 268833 | 269416 | 268833 | 302167 | yes |
| primitives.p384.verify.median_ns | 447750 | 435125 | 431833 | 435125 | 431833 | 447750 |  |
| primitives.p384.verify.p99_ns | 539250 | 523834 | 503917 | 523834 | 503917 | 539250 |  |
| primitives.slh-dsa-sha2-128s.sign.median_ns | 138506792 | 134241125 | 134338834 | 134338834 | 134241125 | 138506792 |  |
| primitives.slh-dsa-sha2-128s.sign.p99_ns | 152491542 | 147151250 | 146726458 | 147151250 | 146726458 | 152491542 |  |
| primitives.slh-dsa-sha2-128s.verify.median_ns | 127334 | 127416 | 127208 | 127334 | 127208 | 127416 |  |
| primitives.slh-dsa-sha2-128s.verify.p99_ns | 163167 | 157208 | 157833 | 157833 | 157208 | 163167 |  |

## Measurement 3: in-process throughput

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

`apply` calls per second through `build_batch`, single thread, submissions pre-signed.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| inprocess.cnsa.headwater-p384.apply_per_second | 2124.851529146837 | 2266.8122975391357 | 2290.280876229908 | 2266.8122975391357 | 2124.851529146837 | 2290.280876229908 |  |
| inprocess.cnsa.headwater-static-ml-dsa-87.apply_per_second | 6032.100878027235 | 6376.683610466208 | 6411.105141944817 | 6376.683610466208 | 6032.100878027235 | 6411.105141944817 |  |
| inprocess.direct-ecdsa.apply_per_second | 6074.91739703209 | 5903.420699135601 | 6495.1228891897135 | 6074.91739703209 | 5903.420699135601 | 6495.1228891897135 | yes |
| inprocess.direct-falcon512.apply_per_second | 65087.12854291656 | 66603.88318222377 | 67415.85342782227 | 66603.88318222377 | 65087.12854291656 | 67415.85342782227 |  |
| inprocess.direct-mldsa44.apply_per_second | 13869.736516476698 | 14715.21324802173 | 14549.176902104156 | 14549.176902104156 | 13869.736516476698 | 14715.21324802173 |  |
| inprocess.direct-mldsa87.apply_per_second | 6002.106136642505 | 6377.943449004529 | 6418.335724866199 | 6377.943449004529 | 6002.106136642505 | 6418.335724866199 |  |
| inprocess.headwater-ed25519.apply_per_second | 32919.218615930055 | 23062.869105580525 | 35011.96489259949 | 32919.218615930055 | 23062.869105580525 | 35011.96489259949 | yes |
| inprocess.headwater-p256.apply_per_second | 6240.651858453111 | 6362.855850619294 | 6456.05664658503 | 6362.855850619294 | 6240.651858453111 | 6456.05664658503 |  |

## Measurement 4: end-to-end throughput and latency

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Accepted transactions per second through compose, and submit-to-batch latency percentiles.

| key | driver | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| e2e.cnsa.headwater-p384.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 49.335 | 48.802 | 48.785 | 48.802 | 48.785 | 49.335 |  |
| e2e.cnsa.headwater-p384.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 102.015 | 101.854 | 102.102 | 102.015 | 101.854 | 102.102 |  |
| e2e.cnsa.headwater-p384.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 513.5333333333333 | 512.6 | 513.5333333333333 | 513.5333333333333 | 512.6 | 513.5333333333333 |  |
| e2e.cnsa.headwater-static-ml-dsa-87.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 28.672 | 28.671 | 28.586 | 28.671 | 28.586 | 28.672 |  |
| e2e.cnsa.headwater-static-ml-dsa-87.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 64.329 | 64.318 | 64.2 | 64.318 | 64.2 | 64.329 |  |
| e2e.cnsa.headwater-static-ml-dsa-87.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 651.2 | 652.9333333333333 | 651.6 | 651.6 | 651.2 | 652.9333333333333 |  |
| e2e.direct-ecdsa.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 52.984 | 50.878 | 51.155 | 51.155 | 50.878 | 52.984 |  |
| e2e.direct-ecdsa.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 99.289 | 98.877 | 98.842 | 98.877 | 98.842 | 99.289 |  |
| e2e.direct-ecdsa.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1040.8 | 1065.4666666666667 | 1067.9 | 1065.4666666666667 | 1040.8 | 1067.9 |  |
| e2e.direct-mldsa44.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 26.848 | 26.786 | 26.855 | 26.848 | 26.786 | 26.855 |  |
| e2e.direct-mldsa44.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 66.493 | 66.336 | 66.417 | 66.417 | 66.336 | 66.493 |  |
| e2e.direct-mldsa44.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1243.0333333333333 | 1256.0 | 1257.5 | 1256.0 | 1243.0333333333333 | 1257.5 |  |
| e2e.headwater-ed25519.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 28.14 | 28.343 | 28.382 | 28.343 | 28.14 | 28.382 |  |
| e2e.headwater-ed25519.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 67.527 | 66.685 | 66.663 | 66.685 | 66.663 | 67.527 |  |
| e2e.headwater-ed25519.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1638.4666666666667 | 1711.5666666666666 | 1714.4333333333334 | 1711.5666666666666 | 1638.4666666666667 | 1714.4333333333334 |  |
| e2e.headwater-p256.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 48.52 | 49.0 | 48.541 | 48.541 | 48.52 | 49.0 |  |
| e2e.headwater-p256.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 98.655 | 98.567 | 98.2 | 98.567 | 98.2 | 98.655 |  |
| e2e.headwater-p256.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1027.0666666666666 | 1060.5 | 1060.6666666666667 | 1060.5 | 1027.0666666666666 | 1060.6666666666667 |  |

## Measurement 5: lane sweep

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

End-to-end throughput per party against the number of lanes, with the re-anchors observed during it.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| lane_sweep.headwater-p256.1.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.1.tps_per_party | 160.0 | 160.0 | 160.0 | 160.0 | 160.0 | 160.0 |  |
| lane_sweep.headwater-p256.16.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.16.tps_per_party | 53.31111111111111 | 53.588888888888896 | 54.36666666666667 | 53.588888888888896 | 53.31111111111111 | 54.36666666666667 |  |
| lane_sweep.headwater-p256.2.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.2.tps_per_party | 281.3666666666667 | 281.2888888888889 | 281.5 | 281.3666666666667 | 281.2888888888889 | 281.5 |  |
| lane_sweep.headwater-p256.4.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.4.tps_per_party | 175.65555555555557 | 176.57777777777778 | 174.15555555555557 | 175.65555555555557 | 174.15555555555557 | 176.57777777777778 |  |
| lane_sweep.headwater-p256.8.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.8.tps_per_party | 96.84444444444445 | 97.2 | 98.84444444444445 | 97.2 | 96.84444444444445 | 98.84444444444445 |  |

## Measurement 6: single-use key derivation

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Keys derived per second, per lane algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| derivation.ed25519.keys_per_second | 72935.60333242771 | 106750.5959779023 | 126201.6765892735 | 106750.5959779023 | 72935.60333242771 | 126201.6765892735 | yes |
| derivation.p256.keys_per_second | 18468.563619007382 | 19276.885435008204 | 22503.562612133708 | 19276.885435008204 | 18468.563619007382 | 22503.562612133708 | yes |
| derivation.p384.keys_per_second | 8082.8609054034905 | 8413.885467833441 | 8366.844861832049 | 8366.844861832049 | 8082.8609054034905 | 8413.885467833441 |  |

## Measurement 7: delegation cost

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Bytes and verify time of one delegation, per root algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| delegations.ml-dsa-65.delegation_bytes | 3457 | 3457 | 3457 | 3457 | 3457 | 3457 |  |
| delegations.ml-dsa-65.verify_median_ns | 96916 | 96541 | 98000 | 96916 | 96541 | 98000 |  |
| delegations.ml-dsa-65.verify_p99_ns | 126083 | 119792 | 117834 | 119792 | 117834 | 126083 |  |
| delegations.ml-dsa-87.delegation_bytes | 4775 | 4775 | 4775 | 4775 | 4775 | 4775 |  |
| delegations.ml-dsa-87.verify_median_ns | 153833 | 151250 | 152708 | 152708 | 151250 | 153833 |  |
| delegations.ml-dsa-87.verify_p99_ns | 197167 | 184125 | 186042 | 186042 | 184125 | 197167 |  |
| delegations.slh-dsa-sha2-128s.delegation_bytes | 8004 | 8004 | 8004 | 8004 | 8004 | 8004 |  |
| delegations.slh-dsa-sha2-128s.verify_median_ns | 144334 | 134000 | 130959 | 134000 | 130959 | 144334 | yes |
| delegations.slh-dsa-sha2-128s.verify_p99_ns | 200750 | 169292 | 160041 | 169292 | 160041 | 200750 | yes |

## Measurement 8: storage arithmetic

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Bytes per day at the target rate, computed from measurement 1; arithmetic, not measured.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| storage.direct-ecdsa.bytes_per_day | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 |  |
| storage.direct-falcon512.bytes_per_day | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 |  |
| storage.direct-mldsa44.bytes_per_day | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 |  |
| storage.headwater-ed25519.bytes_per_day | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 |  |
| storage.headwater-p256.bytes_per_day | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 |  |

## Measurement 9: Merkle-variant arithmetic

*Machine: Apple M4 Max; 8 cores; commit 19c9c98.*

Extra bytes per delegation for a Merkle variant, one hash per level of the tree; arithmetic, the variant is not built.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| merkle.10.extra_bytes | 320 | 320 | 320 | 320 | 320 | 320 |  |
| merkle.16.extra_bytes | 512 | 512 | 512 | 512 | 512 | 512 |  |
| merkle.20.extra_bytes | 640 | 640 | 640 | 640 | 640 | 640 |  |

## Profile comparison

| profile and lane | envelope bytes | envelope relative to default | storage per day (bytes) at the comparison rate | in-process validations per second | lane sign (median ns) | lane verify (median ns) |
| --- | --- | --- | --- | --- | --- | --- |
| default (P-256) | 351 | 1.000 | 303264000000 | 6362.855850619294 | 97041 | 145334 |
| default with Ed25519 lanes | 350 | 0.997 | 302400000000 | 32919.218615930055 | 16708 | 24917 |
| cnsa (P-384) | 399 | 1.137 | 344736000000 | 2266.8122975391357 | 233833 | 435125 |
| direct ML-DSA-44 | 2674 | 7.618 | 2310336000000 | 14549.176902104156 | 299875 | 64041 |
| direct ML-DSA-87 | 4881 | 13.906 | 4217184000000 | 6377.943449004529 | 631041 | 151000 |
| direct Falcon-512 | 920 | 2.621 | 794880000000 | 66603.88318222377 | 153958 | 13875 |

Storage per day is arithmetic: the envelope bytes times 10000 transactions per second times 86400 seconds. The Falcon-512 in-process figure is a signature check outside the ledger, which has no such lane. The direct ML-DSA-87 envelope is that of the `ml-dsa-87` `Static` lane of a `cnsa` domain.

Machine: Apple M4 Max; 8 cores; commit 19c9c98.

Each cell is a median of three runs.

## After the quantum day

| lane | authorization bytes | envelope bytes |
| --- | --- | --- |
| ml-dsa-44 | 2532 | 2674 |
| ml-dsa-65 | 3421 | 3563 |
| ml-dsa-87 | 4739 | 4881 |

Machine: Apple M4 Max; 8 cores; commit 19c9c98.

Each cell is a median of three runs.

## What this report is

This is one machine, one ordering node and Rust reference implementations. The numbers show how the design behaves on that machine; they are not a claim about other hardware, a replicated ordering service or optimised implementations.
