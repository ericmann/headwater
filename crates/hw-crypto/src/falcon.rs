// SPDX-License-Identifier: Apache-2.0

//! Falcon-512 (FN-DSA, logn 9) for the benchmark baseline only. It implements no ledger
//! trait and is registered nowhere (PROTO section 3, last row).

use crate::random::os_random;
use crate::traits::KeyPair;
use fn_dsa::{
    DOMAIN_NONE, FN_DSA_LOGN_512, HASH_ID_RAW, KeyPairGenerator, KeyPairGeneratorStandard,
    SigningKey, SigningKeyStandard, VerifyingKey, VerifyingKeyStandard, sign_key_size,
    signature_size, vrfy_key_size,
};

/// Operating-system randomness behind the `fn-dsa` RNG interface.
struct OsRng;

impl fn_dsa::CryptoRng for OsRng {}

impl fn_dsa::RngCore for OsRng {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        os_random(&mut b);
        u32::from_le_bytes(b)
    }
    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        os_random(&mut b);
        u64::from_le_bytes(b)
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        os_random(dest);
    }
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), fn_dsa::RngError> {
        os_random(dest);
        Ok(())
    }
}

/// Falcon-512.
#[derive(Clone, Copy, Debug, Default)]
pub struct Falcon512;

impl Falcon512 {
    /// A fresh key pair from OS randomness.
    pub fn keygen(&self) -> KeyPair {
        let mut kg = KeyPairGeneratorStandard::default();
        let mut sk = vec![0u8; sign_key_size(FN_DSA_LOGN_512)];
        let mut pk = vec![0u8; vrfy_key_size(FN_DSA_LOGN_512)];
        kg.keygen(FN_DSA_LOGN_512, &mut OsRng, &mut sk, &mut pk);
        KeyPair { pk, sk }
    }

    /// Randomised signature; `None` when `sk` does not decode.
    pub fn sign(&self, sk: &[u8], msg: &[u8]) -> Option<Vec<u8>> {
        let mut key = SigningKeyStandard::decode(sk)?;
        if key.get_logn() != FN_DSA_LOGN_512 {
            return None;
        }
        let mut sig = vec![0u8; signature_size(FN_DSA_LOGN_512)];
        key.sign(&mut OsRng, &DOMAIN_NONE, &HASH_ID_RAW, msg, &mut sig);
        Some(sig)
    }

    /// `false` on any malformed input.
    pub fn verify(&self, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
        if pk.len() != self.pk_len() || sig.len() != self.sig_len() {
            return false;
        }
        match VerifyingKeyStandard::decode(pk) {
            Some(key) => key.verify(sig, &DOMAIN_NONE, &HASH_ID_RAW, msg),
            None => false,
        }
    }

    /// Public key size in bytes.
    pub fn pk_len(&self) -> usize {
        vrfy_key_size(FN_DSA_LOGN_512)
    }

    /// The crate's fixed signature size in bytes (`signature_size(9)`); every signature
    /// this module produces has exactly this length.
    pub fn sig_len(&self) -> usize {
        signature_size(FN_DSA_LOGN_512)
    }
}
