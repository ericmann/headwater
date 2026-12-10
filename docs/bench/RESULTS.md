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
| commit | 4f3154e |
| Docker server version | 29.8.2 |
| runs | 3 |
| counts | full |

## Measurement 1: bytes per transaction

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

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

## Reassignment record sizes

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Canonical bytes of the records that link domains and move a contract between them, per lane algorithm, and the share of the assign that is the source's attestation in parts per million.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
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

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Envelope bytes and wall time of one complete k-of-n round, and the bytes of the create that precedes the rounds.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| accumulating.2-of-3.create_bytes | 1059 | 1059 | 1059 | 1059 | 1059 | 1059 |  |
| accumulating.2-of-3.envelope_bytes | 1449 | 1449 | 1449 | 1449 | 1449 | 1449 |  |
| accumulating.2-of-3.wall_ms | 1.4827919999999999 | 1.502292 | 1.510125 | 1.502292 | 1.4827919999999999 | 1.510125 |  |
| accumulating.5-of-7.create_bytes | 2023 | 2023 | 2023 | 2023 | 2023 | 2023 |  |
| accumulating.5-of-7.envelope_bytes | 2499 | 2499 | 2499 | 2499 | 2499 | 2499 |  |
| accumulating.5-of-7.wall_ms | 2.546042 | 2.560584 | 2.570667 | 2.560584 | 2.546042 | 2.570667 |  |

## Domain scaling

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Accepted transactions per second added over independent domains on one host. Domains on one host share its cores, so the number is a floor on what separate hosts would give, not a prediction.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| domains.1.tps | 1050.8666666666666 | 1049.6 | 1054.4333333333334 | 1050.8666666666666 | 1049.6 | 1054.4333333333334 |  |
| domains.2.tps | 2053.3999999999996 | 2046.3666666666666 | 2049.633333333333 | 2049.633333333333 | 2046.3666666666666 | 2053.3999999999996 |  |
| domains.3.tps | 2676.3 | 2722.6666666666665 | 2733.5 | 2722.6666666666665 | 2676.3 | 2733.5 |  |

## Reassignment round trips

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Moves from `coop` to `main` per second, and the wall-clock latency from unassign submitted to assign accepted.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| reassign.coop-main.p50_ms | 294.209458 | 293.08779200000004 | 328.6715 | 294.209458 | 293.08779200000004 | 328.6715 | yes |
| reassign.coop-main.p99_ms | 556.689042 | 541.987042 | 561.1318749999999 | 556.689042 | 541.987042 | 561.1318749999999 |  |
| reassign.coop-main.round_trips_per_second | 15.97005132888643 | 15.96751233334445 | 16.060257032761292 | 15.97005132888643 | 15.96751233334445 | 16.060257032761292 |  |

## Measurement 2: sign and verify time per scheme

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Single thread, nanoseconds per operation.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| primitives.ed25519.sign.median_ns | 16791 | 16792 | 16833 | 16792 | 16791 | 16833 |  |
| primitives.ed25519.sign.p99_ns | 21334 | 23166 | 21417 | 21417 | 21334 | 23166 |  |
| primitives.ed25519.verify.median_ns | 24542 | 24541 | 24500 | 24541 | 24500 | 24542 |  |
| primitives.ed25519.verify.p99_ns | 32958 | 31250 | 31209 | 31250 | 31209 | 32958 |  |
| primitives.falcon-512.sign.median_ns | 152916 | 150458 | 149917 | 150458 | 149917 | 152916 |  |
| primitives.falcon-512.sign.p99_ns | 173834 | 171083 | 173208 | 173208 | 171083 | 173834 |  |
| primitives.falcon-512.verify.median_ns | 13834 | 14125 | 14125 | 14125 | 13834 | 14125 |  |
| primitives.falcon-512.verify.p99_ns | 17584 | 18041 | 19750 | 18041 | 17584 | 19750 | yes |
| primitives.ml-dsa-44.sign.median_ns | 296000 | 295708 | 297500 | 296000 | 295708 | 297500 |  |
| primitives.ml-dsa-44.sign.p99_ns | 1244458 | 1234334 | 1234250 | 1234334 | 1234250 | 1244458 |  |
| primitives.ml-dsa-44.verify.median_ns | 62625 | 63125 | 62416 | 62625 | 62416 | 63125 |  |
| primitives.ml-dsa-44.verify.p99_ns | 74667 | 77250 | 75500 | 75500 | 74667 | 77250 |  |
| primitives.ml-dsa-65.sign.median_ns | 525250 | 515250 | 506708 | 515250 | 506708 | 525250 |  |
| primitives.ml-dsa-65.sign.p99_ns | 2115458 | 2082875 | 2000417 | 2082875 | 2000417 | 2115458 |  |
| primitives.ml-dsa-65.verify.median_ns | 96750 | 98542 | 96875 | 96875 | 96750 | 98542 |  |
| primitives.ml-dsa-65.verify.p99_ns | 113916 | 115250 | 110917 | 113916 | 110917 | 115250 |  |
| primitives.p256.sign.median_ns | 97375 | 91750 | 98792 | 97375 | 91750 | 98792 |  |
| primitives.p256.sign.p99_ns | 112125 | 114041 | 124000 | 114041 | 112125 | 124000 | yes |
| primitives.p256.verify.median_ns | 151209 | 147500 | 144875 | 147500 | 144875 | 151209 |  |
| primitives.p256.verify.p99_ns | 176667 | 179166 | 183625 | 179166 | 176667 | 183625 |  |
| primitives.slh-dsa-sha2-128s.sign.median_ns | 133073792 | 133537416 | 130603250 | 133073792 | 130603250 | 133537416 |  |
| primitives.slh-dsa-sha2-128s.sign.p99_ns | 147916875 | 148080166 | 145116500 | 147916875 | 145116500 | 148080166 |  |
| primitives.slh-dsa-sha2-128s.verify.median_ns | 127167 | 129292 | 126875 | 127167 | 126875 | 129292 |  |
| primitives.slh-dsa-sha2-128s.verify.p99_ns | 165042 | 170917 | 158292 | 165042 | 158292 | 170917 |  |

## Measurement 3: in-process throughput

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

`apply` calls per second through `build_batch`, single thread, submissions pre-signed.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| inprocess.direct-ecdsa.apply_per_second | 6280.654903080425 | 6427.096639431845 | 6232.170067203575 | 6280.654903080425 | 6232.170067203575 | 6427.096639431845 |  |
| inprocess.direct-mldsa44.apply_per_second | 14463.73662151189 | 14560.708407119482 | 14626.738865020046 | 14560.708407119482 | 14463.73662151189 | 14626.738865020046 |  |
| inprocess.headwater-ed25519.apply_per_second | 34095.15165136475 | 34797.180483985314 | 34703.253881540724 | 34703.253881540724 | 34095.15165136475 | 34797.180483985314 |  |
| inprocess.headwater-p256.apply_per_second | 6264.262123553325 | 6448.26483307909 | 6264.051457589149 | 6264.262123553325 | 6264.051457589149 | 6448.26483307909 |  |

## Measurement 4: end-to-end throughput and latency

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Accepted transactions per second through compose, and submit-to-batch latency percentiles.

| key | driver | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| e2e.direct-ecdsa.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 51.897 | 50.346 | 51.12 | 51.12 | 50.346 | 51.897 |  |
| e2e.direct-ecdsa.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 98.911 | 98.586 | 98.775 | 98.775 | 98.586 | 98.911 |  |
| e2e.direct-ecdsa.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1060.1666666666667 | 1070.3 | 1065.6 | 1065.6 | 1060.1666666666667 | 1070.3 |  |
| e2e.direct-mldsa44.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 26.801 | 26.817 | 26.803 | 26.803 | 26.801 | 26.817 |  |
| e2e.direct-mldsa44.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 66.344 | 66.504 | 66.376 | 66.376 | 66.344 | 66.504 |  |
| e2e.direct-mldsa44.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1251.6666666666667 | 1254.1333333333334 | 1255.0 | 1254.1333333333334 | 1251.6666666666667 | 1255.0 |  |
| e2e.headwater-ed25519.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 28.318 | 28.412 | 28.334 | 28.334 | 28.318 | 28.412 |  |
| e2e.headwater-ed25519.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 66.888 | 66.93 | 66.8 | 66.888 | 66.8 | 66.93 |  |
| e2e.headwater-ed25519.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1709.8666666666666 | 1707.0333333333333 | 1710.6 | 1709.8666666666666 | 1707.0333333333333 | 1710.6 |  |
| e2e.headwater-p256.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 49.784 | 49.406 | 48.933 | 49.406 | 48.933 | 49.784 |  |
| e2e.headwater-p256.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 98.931 | 98.993 | 98.696 | 98.931 | 98.696 | 98.993 |  |
| e2e.headwater-p256.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1047.7 | 1055.1333333333334 | 1057.4666666666667 | 1055.1333333333334 | 1047.7 | 1057.4666666666667 |  |

## Measurement 5: lane sweep

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

End-to-end throughput per party against the number of lanes, with the re-anchors observed during it.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| lane_sweep.headwater-p256.1.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.1.tps_per_party | 160.0 | 160.0 | 160.0 | 160.0 | 160.0 | 160.0 |  |
| lane_sweep.headwater-p256.16.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.16.tps_per_party | 54.75555555555556 | 53.34444444444444 | 52.23333333333333 | 53.34444444444444 | 52.23333333333333 | 54.75555555555556 |  |
| lane_sweep.headwater-p256.2.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.2.tps_per_party | 278.0444444444444 | 282.22222222222223 | 283.9222222222222 | 282.22222222222223 | 278.0444444444444 | 283.9222222222222 |  |
| lane_sweep.headwater-p256.4.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.4.tps_per_party | 176.91111111111113 | 175.54444444444445 | 172.66666666666666 | 175.54444444444445 | 172.66666666666666 | 176.91111111111113 |  |
| lane_sweep.headwater-p256.8.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.8.tps_per_party | 98.98888888888888 | 97.35555555555555 | 97.85555555555555 | 97.85555555555555 | 97.35555555555555 | 98.98888888888888 |  |

## Measurement 6: single-use key derivation

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Keys derived per second, per lane algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| derivation.ed25519.keys_per_second | 120628.23231641682 | 122575.05779475263 | 123463.39465295101 | 122575.05779475263 | 120628.23231641682 | 123463.39465295101 |  |
| derivation.p256.keys_per_second | 21842.915957810346 | 22173.162031731892 | 21238.323472400985 | 21842.915957810346 | 21238.323472400985 | 22173.162031731892 |  |

## Measurement 7: delegation cost

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Bytes and verify time of one delegation, per root algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| delegations.ml-dsa-65.delegation_bytes | 3457 | 3457 | 3457 | 3457 | 3457 | 3457 |  |
| delegations.ml-dsa-65.verify_median_ns | 96750 | 98708 | 96750 | 96750 | 96750 | 98708 |  |
| delegations.ml-dsa-65.verify_p99_ns | 112583 | 114500 | 111083 | 112583 | 111083 | 114500 |  |
| delegations.slh-dsa-sha2-128s.delegation_bytes | 8004 | 8004 | 8004 | 8004 | 8004 | 8004 |  |
| delegations.slh-dsa-sha2-128s.verify_median_ns | 162292 | 130625 | 131041 | 131041 | 130625 | 162292 | yes |
| delegations.slh-dsa-sha2-128s.verify_p99_ns | 203708 | 164083 | 163416 | 164083 | 163416 | 203708 | yes |

## Measurement 8: storage arithmetic

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Bytes per day at the target rate, computed from measurement 1; arithmetic, not measured.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| storage.direct-ecdsa.bytes_per_day | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 |  |
| storage.direct-falcon512.bytes_per_day | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 |  |
| storage.direct-mldsa44.bytes_per_day | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 |  |
| storage.headwater-ed25519.bytes_per_day | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 |  |
| storage.headwater-p256.bytes_per_day | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 |  |

## Measurement 9: Merkle-variant arithmetic

*Machine: Apple M4 Max; 8 cores; commit 4f3154e.*

Extra bytes per delegation for a Merkle variant, one hash per level of the tree; arithmetic, the variant is not built.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| merkle.10.extra_bytes | 320 | 320 | 320 | 320 | 320 | 320 |  |
| merkle.16.extra_bytes | 512 | 512 | 512 | 512 | 512 | 512 |  |
| merkle.20.extra_bytes | 640 | 640 | 640 | 640 | 640 | 640 |  |

## What this report is

This is one machine, one ordering node and Rust reference implementations. The numbers show how the design behaves on that machine; they are not a claim about other hardware, a replicated ordering service or optimised implementations.
