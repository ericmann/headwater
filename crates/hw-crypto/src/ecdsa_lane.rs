// SPDX-License-Identifier: Apache-2.0

//! ECDSA P-256 chain lane scheme (PROTO sections 3 and 4.5): SHA-256 prehash,
//! RFC 6979 deterministic nonces, 64-byte `r || s`, low-S only.

use crate::traits::{KeyPair, LaneScheme};
use hw_types::alg::AlgId;
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use p256::elliptic_curve::sec1::ToSec1Point;

pub struct P256Lane;

impl LaneScheme for P256Lane {
    fn alg(&self) -> AlgId {
        AlgId::P256
    }

    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        let sk: [u8; 32] = sk.try_into().ok()?;
        let key = SigningKey::from_bytes(&p256::FieldBytes::from(sk)).ok()?;
        let sig: Signature = key.try_sign(msg).ok()?;
        let sig = sig.normalize_s();
        Some(sig.to_bytes().to_vec())
    }

    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        if pk.len() != 33 || !matches!(pk[0], 2 | 3) || sig.len() != 64 {
            return false;
        }
        let Ok(vk) = VerifyingKey::from_sec1_bytes(pk) else {
            return false;
        };
        let Ok(sig) = Signature::from_slice(sig) else {
            return false;
        };
        if sig.normalize_s() != sig {
            return false;
        }
        vk.verify(msg, &sig).is_ok()
    }

    fn pk_len(&self) -> usize {
        33
    }

    fn sig_len(&self) -> usize {
        64
    }

    fn keypair_from_bytes(&self, candidate: &[u8; 32]) -> Option<KeyPair> {
        let key = SigningKey::from_bytes(&p256::FieldBytes::from(*candidate)).ok()?;
        let vk = VerifyingKey::from(&key);
        let pk = vk.as_affine().to_sec1_point(true).as_bytes().to_vec();
        Some(KeyPair {
            pk,
            sk: candidate.to_vec(),
        })
    }
}
