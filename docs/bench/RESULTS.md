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
| commit | c2cc050 |
| Docker server version | 29.8.2 |
| runs | 3 |
| counts | full |

## Measurement 1: bytes per transaction

*Machine: unknown; 8 cores; commit c2cc050.*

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

*Machine: unknown; 8 cores; commit c2cc050.*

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

*Machine: unknown; 8 cores; commit c2cc050.*

Envelope bytes and wall time of one complete k-of-n round, and the bytes of the create that precedes the rounds.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| accumulating.2-of-3.create_bytes | 1059 | 1059 | 1059 | 1059 | 1059 | 1059 |  |
| accumulating.2-of-3.envelope_bytes | 1449 | 1449 | 1449 | 1449 | 1449 | 1449 |  |
| accumulating.2-of-3.wall_ms | 1.443333 | 1.4255419999999999 | 1.4486670000000001 | 1.443333 | 1.4255419999999999 | 1.4486670000000001 |  |
| accumulating.5-of-7.create_bytes | 2023 | 2023 | 2023 | 2023 | 2023 | 2023 |  |
| accumulating.5-of-7.envelope_bytes | 2499 | 2499 | 2499 | 2499 | 2499 | 2499 |  |
| accumulating.5-of-7.wall_ms | 2.54925 | 2.501042 | 2.5244590000000002 | 2.5244590000000002 | 2.501042 | 2.54925 |  |

## Domain scaling

*Machine: unknown; 8 cores; commit c2cc050.*

Accepted transactions per second added over independent domains on one host. Domains on one host share its cores, so the number is a floor on what separate hosts would give, not a prediction.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| domains.1.tps | 1045.9333333333334 | 1045.3333333333333 | 1038.9333333333334 | 1045.3333333333333 | 1038.9333333333334 | 1045.9333333333334 |  |
| domains.2.tps | 2050.866666666667 | 2051.166666666667 | 2062.5 | 2051.166666666667 | 2050.866666666667 | 2062.5 |  |
| domains.3.tps | 2718.3 | 2626.9333333333334 | 2719.4333333333334 | 2718.3 | 2626.9333333333334 | 2719.4333333333334 |  |

## Reassignment round trips

*Machine: unknown; 8 cores; commit c2cc050.*

Moves from `coop` to `main` per second, and the wall-clock latency from unassign submitted to assign accepted.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| reassign.coop-main.p50_ms | 286.22004200000003 | 293.18 | 294.896416 | 293.18 | 286.22004200000003 | 294.896416 |  |
| reassign.coop-main.p99_ms | 560.252167 | 561.576042 | 563.071375 | 561.576042 | 560.252167 | 563.071375 |  |
| reassign.coop-main.round_trips_per_second | 16.271785152794035 | 16.02464694090533 | 15.820942598417423 | 16.02464694090533 | 15.820942598417423 | 16.271785152794035 |  |

## Measurement 2: sign and verify time per scheme

*Machine: unknown; 8 cores; commit c2cc050.*

Single thread, nanoseconds per operation.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| primitives.ed25519.sign.median_ns | 16625 | 16667 | 16667 | 16667 | 16625 | 16667 |  |
| primitives.ed25519.sign.p99_ns | 20375 | 20500 | 21375 | 20500 | 20375 | 21375 |  |
| primitives.ed25519.verify.median_ns | 26708 | 25250 | 24541 | 25250 | 24541 | 26708 |  |
| primitives.ed25519.verify.p99_ns | 33833 | 31458 | 28750 | 31458 | 28750 | 33833 | yes |
| primitives.falcon-512.sign.median_ns | 152375 | 153583 | 153209 | 153209 | 152375 | 153583 |  |
| primitives.falcon-512.sign.p99_ns | 174667 | 176167 | 175209 | 175209 | 174667 | 176167 |  |
| primitives.falcon-512.verify.median_ns | 14083 | 15125 | 14083 | 14083 | 14083 | 15125 |  |
| primitives.falcon-512.verify.p99_ns | 17917 | 18792 | 17667 | 17917 | 17667 | 18792 |  |
| primitives.ml-dsa-44.sign.median_ns | 292584 | 294500 | 297667 | 294500 | 292584 | 297667 |  |
| primitives.ml-dsa-44.sign.p99_ns | 1210250 | 1231375 | 1244458 | 1231375 | 1210250 | 1244458 |  |
| primitives.ml-dsa-44.verify.median_ns | 62292 | 63458 | 62500 | 62500 | 62292 | 63458 |  |
| primitives.ml-dsa-44.verify.p99_ns | 72000 | 69833 | 71542 | 71542 | 69833 | 72000 |  |
| primitives.ml-dsa-65.sign.median_ns | 498250 | 503334 | 512417 | 503334 | 498250 | 512417 |  |
| primitives.ml-dsa-65.sign.p99_ns | 1980791 | 2039250 | 2069750 | 2039250 | 1980791 | 2069750 |  |
| primitives.ml-dsa-65.verify.median_ns | 97875 | 96291 | 98709 | 97875 | 96291 | 98709 |  |
| primitives.ml-dsa-65.verify.p99_ns | 114292 | 109417 | 111708 | 111708 | 109417 | 114292 |  |
| primitives.p256.sign.median_ns | 92417 | 94000 | 91167 | 92417 | 91167 | 94000 |  |
| primitives.p256.sign.p99_ns | 109917 | 120750 | 112000 | 112000 | 109917 | 120750 |  |
| primitives.p256.verify.median_ns | 144042 | 144167 | 152125 | 144167 | 144042 | 152125 |  |
| primitives.p256.verify.p99_ns | 175417 | 181041 | 182459 | 181041 | 175417 | 182459 |  |
| primitives.slh-dsa-sha2-128s.sign.median_ns | 138164333 | 139797667 | 143651667 | 139797667 | 138164333 | 143651667 |  |
| primitives.slh-dsa-sha2-128s.sign.p99_ns | 147173208 | 148299167 | 150786375 | 148299167 | 147173208 | 150786375 |  |
| primitives.slh-dsa-sha2-128s.verify.median_ns | 128833 | 128500 | 128625 | 128625 | 128500 | 128833 |  |
| primitives.slh-dsa-sha2-128s.verify.p99_ns | 155500 | 154834 | 155334 | 155334 | 154834 | 155500 |  |

## Measurement 3: in-process throughput

*Machine: unknown; 8 cores; commit c2cc050.*

`apply` calls per second through `build_batch`, single thread, submissions pre-signed.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| inprocess.direct-ecdsa.apply_per_second | 6533.183291984522 | 6339.891904804984 | 6328.478322529237 | 6339.891904804984 | 6328.478322529237 | 6533.183291984522 |  |
| inprocess.direct-mldsa44.apply_per_second | 14683.947299712545 | 14661.880991567587 | 14574.410804648505 | 14661.880991567587 | 14574.410804648505 | 14683.947299712545 |  |
| inprocess.headwater-ed25519.apply_per_second | 35267.239508793726 | 34987.745926854324 | 34656.281606907876 | 34987.745926854324 | 34656.281606907876 | 35267.239508793726 |  |
| inprocess.headwater-p256.apply_per_second | 6530.6612019330205 | 6350.916394938687 | 6336.483009153909 | 6350.916394938687 | 6336.483009153909 | 6530.6612019330205 |  |

## Measurement 4: end-to-end throughput and latency

*Machine: unknown; 8 cores; commit c2cc050.*

Accepted transactions per second through compose, and submit-to-batch latency percentiles.

| key | driver | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| e2e.direct-ecdsa.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 53.644 | 53.54 | 53.778 | 53.644 | 53.54 | 53.778 |  |
| e2e.direct-ecdsa.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 99.017 | 99.051 | 98.961 | 99.017 | 98.961 | 99.051 |  |
| e2e.direct-ecdsa.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1052.4 | 1054.6666666666667 | 1051.6 | 1052.4 | 1051.6 | 1054.6666666666667 |  |
| e2e.direct-mldsa44.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 26.523 | 26.615 | 26.687 | 26.615 | 26.523 | 26.687 |  |
| e2e.direct-mldsa44.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 66.07 | 66.217 | 66.196 | 66.196 | 66.07 | 66.217 |  |
| e2e.direct-mldsa44.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1273.7666666666667 | 1272.7 | 1266.8 | 1272.7 | 1266.8 | 1273.7666666666667 |  |
| e2e.headwater-ed25519.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 28.426 | 28.478 | 28.271 | 28.426 | 28.271 | 28.478 |  |
| e2e.headwater-ed25519.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 66.634 | 66.726 | 66.768 | 66.726 | 66.634 | 66.768 |  |
| e2e.headwater-ed25519.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1733.3333333333333 | 1733.5 | 1727.7 | 1733.3333333333333 | 1727.7 | 1733.5 |  |
| e2e.headwater-p256.p50_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 52.008 | 51.748 | 51.931 | 51.931 | 51.748 | 52.008 |  |
| e2e.headwater-p256.p99_ms | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 98.801 | 98.891 | 98.839 | 98.839 | 98.801 | 98.891 |  |
| e2e.headwater-p256.tps | 3 client tasks, 3 parties, 4 lanes and 32 in flight per party, closed loop, back to back, a short pause when busy | 1046.0333333333333 | 1046.3333333333333 | 1047.3333333333333 | 1046.3333333333333 | 1046.0333333333333 | 1047.3333333333333 |  |

## Measurement 5: lane sweep

*Machine: unknown; 8 cores; commit c2cc050.*

End-to-end throughput per party against the number of lanes, with the re-anchors observed during it.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| lane_sweep.headwater-p256.1.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.1.tps_per_party | 160.0 | 160.0 | 160.0 | 160.0 | 160.0 | 160.0 |  |
| lane_sweep.headwater-p256.16.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.16.tps_per_party | 54.1 | 54.577777777777776 | 53.74444444444444 | 54.1 | 53.74444444444444 | 54.577777777777776 |  |
| lane_sweep.headwater-p256.2.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.2.tps_per_party | 286.9111111111111 | 284.1666666666667 | 284.6666666666667 | 284.6666666666667 | 284.1666666666667 | 286.9111111111111 |  |
| lane_sweep.headwater-p256.4.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.4.tps_per_party | 180.55555555555554 | 180.82222222222222 | 180.79999999999998 | 180.79999999999998 | 180.55555555555554 | 180.82222222222222 |  |
| lane_sweep.headwater-p256.8.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.8.tps_per_party | 99.34444444444445 | 99.85555555555555 | 98.77777777777777 | 99.34444444444445 | 98.77777777777777 | 99.85555555555555 |  |

## Measurement 6: single-use key derivation

*Machine: unknown; 8 cores; commit c2cc050.*

Keys derived per second, per lane algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| derivation.ed25519.keys_per_second | 125902.36586283252 | 123440.15313392885 | 123878.63971392854 | 123878.63971392854 | 123440.15313392885 | 125902.36586283252 |  |
| derivation.p256.keys_per_second | 22834.8342940127 | 22628.19507229326 | 21547.571725816793 | 22628.19507229326 | 21547.571725816793 | 22834.8342940127 |  |

## Measurement 7: delegation cost

*Machine: unknown; 8 cores; commit c2cc050.*

Bytes and verify time of one delegation, per root algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| delegations.ml-dsa-65.delegation_bytes | 3457 | 3457 | 3457 | 3457 | 3457 | 3457 |  |
| delegations.ml-dsa-65.verify_median_ns | 98333 | 96083 | 97375 | 97375 | 96083 | 98333 |  |
| delegations.ml-dsa-65.verify_p99_ns | 114125 | 109959 | 114708 | 114125 | 109959 | 114708 |  |
| delegations.slh-dsa-sha2-128s.delegation_bytes | 8004 | 8004 | 8004 | 8004 | 8004 | 8004 |  |
| delegations.slh-dsa-sha2-128s.verify_median_ns | 133333 | 132625 | 132875 | 132875 | 132625 | 133333 |  |
| delegations.slh-dsa-sha2-128s.verify_p99_ns | 160250 | 166375 | 165792 | 165792 | 160250 | 166375 |  |

## Measurement 8: storage arithmetic

*Machine: unknown; 8 cores; commit c2cc050.*

Bytes per day at the target rate, computed from measurement 1; arithmetic, not measured.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| storage.direct-ecdsa.bytes_per_day | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 |  |
| storage.direct-falcon512.bytes_per_day | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 |  |
| storage.direct-mldsa44.bytes_per_day | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 |  |
| storage.headwater-ed25519.bytes_per_day | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 |  |
| storage.headwater-p256.bytes_per_day | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 |  |

## Measurement 9: Merkle-variant arithmetic

*Machine: unknown; 8 cores; commit c2cc050.*

Extra bytes per delegation for a Merkle variant, one hash per level of the tree; arithmetic, the variant is not built.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| merkle.10.extra_bytes | 320 | 320 | 320 | 320 | 320 | 320 |  |
| merkle.16.extra_bytes | 512 | 512 | 512 | 512 | 512 | 512 |  |
| merkle.20.extra_bytes | 640 | 640 | 640 | 640 | 640 | 640 |  |

## What this report is

This is one machine, one ordering node and Rust reference implementations. The numbers show how the design behaves on that machine; they are not a claim about other hardware, a replicated ordering service or optimised implementations.
