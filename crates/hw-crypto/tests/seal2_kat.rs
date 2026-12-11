// SPDX-License-Identifier: Apache-2.0

mod common;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use common::parse_vectors;
#[allow(deprecated)]
use ml_kem::ExpandedKeyEncoding;
use ml_kem::kem::{Decapsulate, KeyExport};
use ml_kem::{B32, DecapsulationKey, EncapsulationKey, MlKem1024, Seed};
use p384::elliptic_curve::sec1::ToSec1Point;

const ECDH: &str = include_str!("vectors/p384/ecdh_p384.txt");
const KEYGEN: &str = include_str!("vectors/mlkem/mlkem1024_keygen.txt");
const ENCAP: &str = include_str!("vectors/mlkem/mlkem1024_encap.txt");
const DECAP: &str = include_str!("vectors/mlkem/mlkem1024_decap.txt");
const AES: &str = include_str!("vectors/aesgcm/aes256gcm.txt");

fn compressed(x: &[u8], y: &[u8]) -> Vec<u8> {
    let mut out = vec![if y[y.len() - 1] & 1 == 0 { 2 } else { 3 }];
    out.extend_from_slice(x);
    out
}

fn dh(sk: &[u8], pk: &[u8]) -> Vec<u8> {
    let sk = p384::SecretKey::from_slice(sk).unwrap();
    let pk = p384::PublicKey::from_sec1_bytes(pk).unwrap();
    p384::ecdh::diffie_hellman(sk.to_nonzero_scalar(), pk.as_affine())
        .raw_secret_bytes()
        .to_vec()
}

#[test]
fn ecdh_p384_vectors() {
    let vs = parse_vectors(ECDH);
    assert!(!vs.is_empty());
    for v in vs {
        let pub_i = compressed(&v["gix"], &v["giy"]);
        let pub_r = compressed(&v["grx"], &v["gry"]);
        assert_eq!(dh(&v["i"], &pub_r), v["girx"]);
        assert_eq!(dh(&v["r"], &pub_i), v["girx"]);
        let sk = p384::SecretKey::from_slice(&v["i"]).unwrap();
        assert_eq!(sk.public_key().to_sec1_point(true).as_bytes(), &pub_i[..]);
    }
}

#[test]
#[allow(deprecated)]
fn mlkem1024_keygen_vectors() {
    let vs = parse_vectors(KEYGEN);
    assert!(!vs.is_empty());
    for v in vs {
        let mut dz = [0u8; 64];
        dz[..32].copy_from_slice(&v["d"]);
        dz[32..].copy_from_slice(&v["z"]);
        let dk = DecapsulationKey::<MlKem1024>::from_seed(Seed::from(dz));
        assert_eq!(dk.encapsulation_key().to_bytes().to_vec(), v["ek"]);
        assert_eq!(dk.to_expanded_bytes().to_vec(), v["dk"]);
    }
}

#[test]
fn mlkem1024_encap_vectors() {
    let vs = parse_vectors(ENCAP);
    assert!(!vs.is_empty());
    for v in vs {
        let ek_bytes =
            ml_kem::kem::Key::<EncapsulationKey<MlKem1024>>::try_from(v["ek"].as_slice()).unwrap();
        let ek = EncapsulationKey::<MlKem1024>::new(&ek_bytes).unwrap();
        let m: [u8; 32] = v["m"].as_slice().try_into().unwrap();
        let (ct, k) = ek.encapsulate_deterministic(&B32::from(m));
        assert_eq!(ct.to_vec(), v["c"]);
        assert_eq!(k.to_vec(), v["k"]);
    }
}

#[test]
#[allow(deprecated)]
fn mlkem1024_decap_vectors() {
    let vs = parse_vectors(DECAP);
    assert!(!vs.is_empty());
    for v in vs {
        let enc =
            ml_kem::ExpandedDecapsulationKey::<MlKem1024>::try_from(v["dk"].as_slice()).unwrap();
        let dk = DecapsulationKey::<MlKem1024>::from_expanded_bytes(&enc).unwrap();
        let ct = ml_kem::Ciphertext::<MlKem1024>::try_from(v["c"].as_slice()).unwrap();
        assert_eq!(dk.decapsulate(&ct).to_vec(), v["k"]);
    }
}

#[test]
fn aes256gcm_vectors() {
    let vs = parse_vectors(AES);
    assert!(!vs.is_empty());
    let (mut valid, mut invalid) = (0, 0);
    for v in vs {
        let key: [u8; 32] = v["key"].as_slice().try_into().unwrap();
        let iv: [u8; 12] = v["iv"].as_slice().try_into().unwrap();
        let cipher = Aes256Gcm::new(&key.into());
        let mut ct_tag = v["ct"].clone();
        ct_tag.extend_from_slice(&v["tag"]);
        let dec = cipher.decrypt(
            &Nonce::from(iv),
            Payload {
                msg: &ct_tag,
                aad: &v["aad"],
            },
        );
        if v["ok"] == [1] {
            valid += 1;
            assert_eq!(dec.unwrap(), v["msg"]);
            let enc = cipher
                .encrypt(
                    &Nonce::from(iv),
                    Payload {
                        msg: &v["msg"],
                        aad: &v["aad"],
                    },
                )
                .unwrap();
            assert_eq!(enc, ct_tag);
        } else {
            invalid += 1;
            assert!(dec.is_err());
        }
    }
    assert!(valid > 0 && invalid > 0);
}
