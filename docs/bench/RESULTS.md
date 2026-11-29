# Headwater benchmark results, 3 runs side by side

Generated from the results files of the runs and `median.json` by `hw-bench report`. Every number below is read from them.

## Machine and run

| field | value |
| --- | --- |
| CPU model | AMD Ryzen 5 3400G with Radeon Vega Graphics |
| cores | 8 |
| memory (bytes) | 33568694272 |
| kernel | 7.2.15-76070215-generic |
| container CPU limit | unlimited |
| container memory limit | unlimited |
| commit | 38125f9 |
| Docker server version | 29.10.1 |
| runs | 3 |
| counts | full |

## Measurement 1: bytes per transaction

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit 38125f9.*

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

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit 38125f9.*

Single thread, nanoseconds per operation.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| primitives.ed25519.sign.median_ns | 48311 | 48982 | 41672 | 48311 | 41672 | 48982 | yes |
| primitives.ed25519.sign.p99_ns | 69082 | 77132 | 67742 | 69082 | 67742 | 77132 | yes |
| primitives.ed25519.verify.median_ns | 73942 | 87752 | 73892 | 73942 | 73892 | 87752 | yes |
| primitives.ed25519.verify.p99_ns | 134974 | 132104 | 144514 | 134974 | 132104 | 144514 |  |
| primitives.falcon-512.sign.median_ns | 312979 | 323479 | 304398 | 312979 | 304398 | 323479 |  |
| primitives.falcon-512.sign.p99_ns | 583116 | 473703 | 457153 | 473703 | 457153 | 583116 | yes |
| primitives.falcon-512.verify.median_ns | 18750 | 20160 | 19491 | 19491 | 18750 | 20160 |  |
| primitives.falcon-512.verify.p99_ns | 29610 | 29211 | 26671 | 29211 | 26671 | 29610 | yes |
| primitives.ml-dsa-44.sign.median_ns | 880744 | 908745 | 878894 | 880744 | 878894 | 908745 |  |
| primitives.ml-dsa-44.sign.p99_ns | 3767941 | 3966288 | 3758151 | 3767941 | 3758151 | 3966288 |  |
| primitives.ml-dsa-44.verify.median_ns | 169474 | 188665 | 186585 | 186585 | 169474 | 188665 | yes |
| primitives.ml-dsa-44.verify.p99_ns | 263557 | 271507 | 274597 | 271507 | 263557 | 274597 |  |
| primitives.ml-dsa-65.sign.median_ns | 1366617 | 1540372 | 1384767 | 1384767 | 1366617 | 1540372 | yes |
| primitives.ml-dsa-65.sign.p99_ns | 6236647 | 6685250 | 6340922 | 6340922 | 6236647 | 6685250 |  |
| primitives.ml-dsa-65.verify.median_ns | 289378 | 293148 | 283528 | 289378 | 283528 | 293148 |  |
| primitives.ml-dsa-65.verify.p99_ns | 591286 | 432621 | 445942 | 445942 | 432621 | 591286 | yes |
| primitives.p256.sign.median_ns | 186235 | 205806 | 195936 | 195936 | 186235 | 205806 | yes |
| primitives.p256.sign.p99_ns | 294398 | 254997 | 278368 | 278368 | 254997 | 294398 | yes |
| primitives.p256.verify.median_ns | 346619 | 363489 | 333569 | 346619 | 333569 | 363489 |  |
| primitives.p256.verify.p99_ns | 641868 | 468363 | 587736 | 587736 | 468363 | 641868 | yes |
| primitives.slh-dsa-sha2-128s.sign.median_ns | 165214753 | 164065765 | 165109437 | 165109437 | 164065765 | 165214753 |  |
| primitives.slh-dsa-sha2-128s.sign.p99_ns | 182674332 | 183772015 | 183505385 | 183505385 | 182674332 | 183772015 |  |
| primitives.slh-dsa-sha2-128s.verify.median_ns | 157934 | 153894 | 157724 | 157724 | 153894 | 157934 |  |
| primitives.slh-dsa-sha2-128s.verify.p99_ns | 179144 | 194605 | 196195 | 194605 | 179144 | 196195 |  |

## Measurement 3: in-process throughput

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit 38125f9.*

`apply` calls per second through `build_batch`, single thread, submissions pre-signed.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| inprocess.direct-ecdsa.apply_per_second | 2732.523686756224 | 2674.513890474959 | 2724.2168221930674 | 2724.2168221930674 | 2674.513890474959 | 2732.523686756224 |  |
| inprocess.direct-mldsa44.apply_per_second | 4926.647633584993 | 5104.102890821294 | 4776.580044387459 | 4926.647633584993 | 4776.580044387459 | 5104.102890821294 |  |
| inprocess.headwater-ed25519.apply_per_second | 10374.290117607212 | 10161.964226104657 | 10510.657962731948 | 10374.290117607212 | 10161.964226104657 | 10510.657962731948 |  |
| inprocess.headwater-p256.apply_per_second | 2695.9598771646865 | 2635.237300641141 | 2745.5529531683937 | 2695.9598771646865 | 2635.237300641141 | 2745.5529531683937 |  |

## Measurement 4: end-to-end throughput and latency

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit 38125f9.*

Accepted transactions per second through compose, and submit-to-batch latency percentiles.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| e2e.direct-ecdsa.p50_ms | 97.255 | 90.1 | 97.485 | 97.255 | 90.1 | 97.485 |  |
| e2e.direct-ecdsa.p99_ms | 205.286 | 154.412 | 112.922 | 154.412 | 112.922 | 205.286 | yes |
| e2e.direct-ecdsa.tps | 61.733333333333334 | 81.46666666666667 | 69.73333333333333 | 69.73333333333333 | 61.733333333333334 | 81.46666666666667 | yes |
| e2e.direct-mldsa44.p50_ms | 101.706 | 98.122 | 98.706 | 98.706 | 98.122 | 101.706 |  |
| e2e.direct-mldsa44.p99_ms | 243.955 | 151.309 | 119.492 | 151.309 | 119.492 | 243.955 | yes |
| e2e.direct-mldsa44.tps | 47.833333333333336 | 62.733333333333334 | 61.53333333333333 | 61.53333333333333 | 47.833333333333336 | 62.733333333333334 | yes |
| e2e.headwater-ed25519.p50_ms | 48.586 | 49.533 | 48.883 | 48.883 | 48.586 | 49.533 |  |
| e2e.headwater-ed25519.p99_ms | 104.109 | 128.593 | 103.869 | 104.109 | 103.869 | 128.593 | yes |
| e2e.headwater-ed25519.tps | 180.06666666666666 | 158.0 | 174.8 | 174.8 | 158.0 | 180.06666666666666 | yes |
| e2e.headwater-p256.p50_ms | 36.701 | 36.278 | 35.796 | 36.278 | 35.796 | 36.701 |  |
| e2e.headwater-p256.p99_ms | 98.932 | 98.509 | 99.031 | 98.932 | 98.509 | 99.031 |  |
| e2e.headwater-p256.tps | 293.03333333333336 | 294.3 | 289.23333333333335 | 293.03333333333336 | 289.23333333333335 | 294.3 |  |

## Measurement 5: lane sweep

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit 38125f9.*

End-to-end throughput per party against the number of lanes, with the re-anchors observed during it.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| lane_sweep.headwater-p256.1.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.1.tps_per_party | 22.444444444444443 | 19.22222222222222 | 20.288888888888888 | 20.288888888888888 | 19.22222222222222 | 22.444444444444443 | yes |
| lane_sweep.headwater-p256.16.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.16.tps_per_party | 17.155555555555555 | 15.5 | 16.48888888888889 | 16.48888888888889 | 15.5 | 17.155555555555555 | yes |
| lane_sweep.headwater-p256.2.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.2.tps_per_party | 22.099999999999998 | 20.444444444444446 | 18.677777777777777 | 20.444444444444446 | 18.677777777777777 | 22.099999999999998 | yes |
| lane_sweep.headwater-p256.4.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.4.tps_per_party | 20.977777777777778 | 20.2 | 15.844444444444443 | 20.2 | 15.844444444444443 | 20.977777777777778 | yes |
| lane_sweep.headwater-p256.8.reanchors | 0 | 0 | 0 | 0 | 0 | 0 |  |
| lane_sweep.headwater-p256.8.tps_per_party | 20.3 | 14.799999999999999 | 15.4 | 15.4 | 14.799999999999999 | 20.3 | yes |

## Measurement 6: single-use key derivation

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit 38125f9.*

Keys derived per second, per lane algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| derivation.ed25519.keys_per_second | 41713.13127119908 | 40506.94391703841 | 45041.844030751025 | 41713.13127119908 | 40506.94391703841 | 45041.844030751025 | yes |
| derivation.p256.keys_per_second | 10281.196058419731 | 9836.502572491334 | 10577.26616885807 | 10281.196058419731 | 9836.502572491334 | 10577.26616885807 |  |

## Measurement 7: delegation cost

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit 38125f9.*

Bytes and verify time of one delegation, per root algorithm.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| delegations.ml-dsa-65.delegation_bytes | 3457 | 3457 | 3457 | 3457 | 3457 | 3457 |  |
| delegations.ml-dsa-65.verify_median_ns | 259357 | 299578 | 270457 | 270457 | 259357 | 299578 | yes |
| delegations.ml-dsa-65.verify_p99_ns | 411191 | 451052 | 589716 | 451052 | 411191 | 589716 | yes |
| delegations.slh-dsa-sha2-128s.delegation_bytes | 8004 | 8004 | 8004 | 8004 | 8004 | 8004 |  |
| delegations.slh-dsa-sha2-128s.verify_median_ns | 163454 | 160764 | 162825 | 162825 | 160764 | 163454 |  |
| delegations.slh-dsa-sha2-128s.verify_p99_ns | 185045 | 185375 | 209465 | 185375 | 185045 | 209465 | yes |

## Measurement 8: storage arithmetic

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit 38125f9.*

Bytes per day at the target rate, computed from measurement 1; arithmetic, not measured.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| storage.direct-ecdsa.bytes_per_day | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 | 274752000000 |  |
| storage.direct-falcon512.bytes_per_day | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 | 794880000000 |  |
| storage.direct-mldsa44.bytes_per_day | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 | 2310336000000 |  |
| storage.headwater-ed25519.bytes_per_day | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 | 302400000000 |  |
| storage.headwater-p256.bytes_per_day | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 | 303264000000 |  |

## Measurement 9: Merkle-variant arithmetic

*Machine: AMD Ryzen 5 3400G with Radeon Vega Graphics; 8 cores; commit 38125f9.*

Extra bytes per delegation for a Merkle variant, one hash per level of the tree; arithmetic, the variant is not built.

| key | run 1 | run 2 | run 3 | median | lowest | highest | runs disagree |
| --- | --- | --- | --- | --- | --- | --- | --- |
| merkle.10.extra_bytes | 320 | 320 | 320 | 320 | 320 | 320 |  |
| merkle.16.extra_bytes | 512 | 512 | 512 | 512 | 512 | 512 |  |
| merkle.20.extra_bytes | 640 | 640 | 640 | 640 | 640 | 640 |  |

## What this report is

This is one machine, one ordering node and Rust reference implementations. The numbers show how the design behaves on that machine; they are not a claim about other hardware, a replicated ordering service or optimised implementations.
