// SPDX-License-Identifier: Apache-2.0

//! ECDSA P-384 with SHA-384, low-S: the `p384` chain lane (PROTO section 3). RFC 6979
//! deterministic nonces, 96-byte `r || s`, 49-byte compressed keys, low-S only.

use crate::traits::{KeyPair, LaneScheme};
use hw_types::alg::AlgId;
use p384::ecdsa::signature::{Signer, Verifier};
use p384::ecdsa::{Signature, SigningKey, VerifyingKey};
use p384::elliptic_curve::sec1::ToSec1Point;

pub struct P384Lane;

impl LaneScheme for P384Lane {
    fn alg(&self) -> AlgId {
        AlgId::P384
    }

    fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        let sk: [u8; 48] = sk.try_into().ok()?;
        let key = SigningKey::from_bytes(&p384::FieldBytes::from(sk)).ok()?;
        let sig: Signature = key.try_sign(msg).ok()?;
        let sig = sig.normalize_s();
        Some(sig.to_bytes().to_vec())
    }

    fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        if pk.len() != 49 || !matches!(pk[0], 2 | 3) || sig.len() != 96 {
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
        49
    }

    fn sig_len(&self) -> usize {
        96
    }

    fn keypair_from_bytes(&self, _candidate: &[u8; 32]) -> Option<KeyPair> {
        None
    }

    fn candidate_len(&self) -> usize {
        48
    }

    fn keypair_from_candidate(&self, candidate: &[u8]) -> Option<KeyPair> {
        let c: [u8; 48] = candidate.try_into().ok()?;
        let key = SigningKey::from_bytes(&p384::FieldBytes::from(c)).ok()?;
        let vk = VerifyingKey::from(&key);
        let pk = vk.as_affine().to_sec1_point(true).as_bytes().to_vec();
        Some(KeyPair { pk, sk: c.to_vec() })
    }
}
