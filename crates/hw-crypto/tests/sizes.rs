// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::{lane_scheme, root_scheme, seal};
use hw_types::alg::AlgId;

fn row(name: &str, pk: usize, sig: usize, want_pk: usize, want_sig: usize) {
    println!("{name:<22} pk={pk:>5} sig/ct={sig:>5}");
    assert_eq!(pk, want_pk, "{name} pk");
    assert_eq!(sig, want_sig, "{name} sig");
}

#[test]
fn sizes_match_protocol_table() {
    let msg = b"sizes";
    for (alg, wpk, wsig) in [
        (AlgId::SlhDsaSha2_128s, 32, 7856),
        (AlgId::MlDsa65, 1952, 3309),
    ] {
        let s = root_scheme(alg).unwrap();
        let kp = s.keygen(&vec![7u8; s.seed_len()]).unwrap();
        let sig = s.sign(&kp.sk, msg).unwrap();
        assert!(s.verify(&kp.pk, msg, &sig));
        row(alg.name(), kp.pk.len(), sig.len(), wpk, wsig);
    }
    for (alg, wpk, wsig) in [
        (AlgId::P256, 33, 64),
        (AlgId::Ed25519, 32, 64),
        (AlgId::MlDsa44, 1312, 2420),
    ] {
        let s = lane_scheme(alg).unwrap();
        let kp = s.keypair_from_bytes(&[9u8; 32]).unwrap();
        let sig = s.sign(&kp.sk, msg).unwrap();
        assert!(s.verify(&kp.pk, msg, &sig));
        row(alg.name(), kp.pk.len(), sig.len(), wpk, wsig);
    }
    let sl = seal();
    let keys = sl.keygen(&[5u8; 96]);
    let sealed = sl
        .seal(
            &keys.x25519_pk,
            &keys.mlkem_pk,
            msg,
            &[3u8; 32],
            &[4u8; 32],
            &[1u8; 12],
        )
        .unwrap();
    row(
        AlgId::HybridSeal.name(),
        keys.mlkem_pk.len(),
        sealed.mlkem_ct.len(),
        1184,
        1088,
    );
}
