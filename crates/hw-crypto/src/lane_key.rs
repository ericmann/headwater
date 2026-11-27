// SPDX-License-Identifier: Apache-2.0

//! Single-use lane key derivation and commitments (PROTO sections 1 and 4.5).

use crate::hash::h;
use crate::traits::{KeyPair, LaneScheme};
use hw_types::alg::AlgId;
use hw_types::records::commit_preimage;
use hw_types::tags;

/// Derive the key for `index` from a lane seed. Candidates are
/// `h(LANE_KEY, seed || u64_be(index) || u32_be(counter))` for `counter` from 0; the
/// first one the scheme accepts as a valid scalar wins.
pub fn derive_lane_key(scheme: &dyn LaneScheme, seed: &[u8; 32], index: u64) -> KeyPair {
    let mut data = Vec::with_capacity(44);
    data.extend_from_slice(seed);
    data.extend_from_slice(&index.to_be_bytes());
    data.extend_from_slice(&[0u8; 4]);
    for counter in 0..=u32::MAX {
        data[40..].copy_from_slice(&counter.to_be_bytes());
        let candidate = h(tags::LANE_KEY, &data);
        if let Some(kp) = scheme.keypair_from_bytes(&candidate) {
            return kp;
        }
    }
    unreachable!("a valid scalar appears within a few counters with overwhelming probability")
}

/// `c = h(COMMIT, alg || len-prefixed pk)`.
pub fn commit(alg: AlgId, pk: &[u8]) -> [u8; 32] {
    h(tags::COMMIT, &commit_preimage(alg.to_u8(), pk))
}
