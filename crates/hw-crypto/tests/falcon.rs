// SPDX-License-Identifier: Apache-2.0

use hw_crypto::falcon::Falcon512;

const MSG: &[u8] = b"falcon baseline message";

#[test]
fn falcon_512_roundtrip() {
    let f = Falcon512;
    let kp = f.keygen();
    let sig = f.sign(&kp.sk, MSG).unwrap();
    assert!(f.verify(&kp.pk, MSG, &sig));
}

#[test]
fn falcon_512_rejects_tampered_message() {
    let f = Falcon512;
    let kp = f.keygen();
    let sig = f.sign(&kp.sk, MSG).unwrap();
    assert!(!f.verify(&kp.pk, b"other message", &sig));
    let mut bad = sig.clone();
    bad[10] ^= 1;
    assert!(!f.verify(&kp.pk, MSG, &bad));
}

#[test]
fn falcon_512_never_panics_on_wrong_lengths() {
    let f = Falcon512;
    let kp = f.keygen();
    let sig = f.sign(&kp.sk, MSG).unwrap();
    for n in [0usize, 1, 100, 896, 898, 2000] {
        assert!(!f.verify(&vec![0u8; n], MSG, &sig));
        assert!(!f.verify(&kp.pk, MSG, &vec![0u8; n]));
        assert!(f.sign(&vec![0u8; n], MSG).is_none());
    }
    assert!(!f.verify(&kp.pk, MSG, &sig[..sig.len() - 1]));
    assert!(!f.verify(&[], &[], &[]));
}

#[test]
fn sizes_falcon_512() {
    let f = Falcon512;
    let kp = f.keygen();
    let sig = f.sign(&kp.sk, MSG).unwrap();
    println!("falcon-512 pk {} B, sig {} B", kp.pk.len(), sig.len());
    assert_eq!(kp.pk.len(), 897);
    assert_eq!(f.pk_len(), 897);
    assert!(sig.len() <= 666);
    assert_eq!(f.sig_len(), sig.len());
}
