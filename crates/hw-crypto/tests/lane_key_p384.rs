// SPDX-License-Identifier: Apache-2.0

use hw_crypto::ecdsa_lane::P256Lane;
use hw_crypto::ecdsa_p384::P384Lane;
use hw_crypto::eddsa_lane::Ed25519Lane;
use hw_crypto::hash::h;
use hw_crypto::lane_key::derive_lane_key;
use hw_types::hexfmt;
use hw_types::tags;

// P-384 group order n, written out for the range check of the second implementation.
const N_HEX: &str = "ffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973";

/// PROTO sections 1 and 4.5, assembled byte by byte.
fn expected_sk(seed: &[u8; 32], i: u64) -> Vec<u8> {
    let n = hexfmt::decode(N_HEX).unwrap();
    let mut counter: u32 = 0;
    loop {
        let mut d0 = Vec::new();
        d0.extend_from_slice(seed);
        d0.extend_from_slice(&i.to_be_bytes());
        d0.extend_from_slice(&counter.to_be_bytes());
        let mut d1 = d0.clone();
        d0.push(0);
        d1.push(1);
        let mut cand = h(tags::LANE_KEY, &d0).to_vec();
        cand.extend_from_slice(&h(tags::LANE_KEY, &d1)[..16]);
        let nonzero = cand.iter().any(|b| *b != 0);
        if nonzero && cand < n {
            return cand;
        }
        counter += 1;
    }
}

#[test]
fn p384_derivation_matches_a_second_implementation() {
    for seed in [[7u8; 32], [0xa5u8; 32]] {
        for i in 1..=32u64 {
            let kp = derive_lane_key(&P384Lane, &seed, i);
            assert_eq!(kp.sk, expected_sk(&seed, i), "index {i}");
            assert_eq!(kp.pk.len(), 49);
        }
    }
}

#[test]
fn p384_scalars_are_in_range_for_ten_thousand_indexes() {
    let n = hexfmt::decode(N_HEX).unwrap();
    for i in 1..=10_000u64 {
        let kp = derive_lane_key(&P384Lane, &[3u8; 32], i);
        assert_eq!(kp.sk.len(), 48);
        assert!(kp.sk.iter().any(|b| *b != 0));
        assert!(kp.sk < n);
    }
}

#[test]
fn p256_and_ed25519_derivations_are_unchanged() {
    // Computed with the 0.3 derivation before the 48-byte path existed.
    let p256 = [
        (
            "2583d82d40313eb2bd18124592d01d55f9b763bea28e5cfa32df1e710f7225c1",
            "0305e9f1181362dff9450f6c1841e239a785f302a324cc2df234c1d0e4a5e49a7d",
        ),
        (
            "a212137c94c86bfbce48f54b9393ccde08b0c6f389512a57aaf2d4bece3d2d8d",
            "0354714410a057854fd4efbd4424496bfd236e6b32752e019528c8439a3bf1e820",
        ),
        (
            "592bce038eb735e942a970c992feb656de4433e91309463d3ebeba294549bfe7",
            "03636d8eafe44aa047849df430a0b2d589875e1b0ae706777b6455dcaa19565fa6",
        ),
    ];
    let ed = [
        (
            "a62bd518b0c89cf057eab1f449d2fdb9d4e6cafb72cef89b9db84e165dd3d3f5",
            "f5d5ab672e56fd986e1966c3c95cf3164983ac7df731c09dd03006f6641c778c",
        ),
        (
            "5b7dd872b7818f61aba680a6c902e7a095e05680e7ac818040f76245bf5da26b",
            "fc3b4334f8492c867d7b746f3af51db1926d0cecd14d7e6f726e98563238744d",
        ),
        (
            "9d402e29b66aa5522b80f495f614e33f0e29cfc0782926b56bafa59a9c9485cf",
            "65c37121ac2bedf0713509b4fa9ee83acb8d12af5b4303ec2866245a722a2607",
        ),
    ];
    for (k, i) in (1u64..=3).enumerate() {
        let a = derive_lane_key(&P256Lane, &[7u8; 32], i);
        assert_eq!(hexfmt::encode(&a.sk), p256[k].0);
        assert_eq!(hexfmt::encode(&a.pk), p256[k].1);
        let b = derive_lane_key(&Ed25519Lane, &[9u8; 32], i);
        assert_eq!(hexfmt::encode(&b.sk), ed[k].0);
        assert_eq!(hexfmt::encode(&b.pk), ed[k].1);
    }
}
