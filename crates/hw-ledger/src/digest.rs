// SPDX-License-Identifier: Apache-2.0

//! The contract-store digest: contracts only, never lanes or parties.

use crate::state::State;
use hw_crypto::hash::h;
use hw_types::canon::Writer;
use hw_types::tags;

/// `H("hw/state/v1", canonical list of active contracts ordered by id)`.
pub fn state_digest(state: &State) -> [u8; 32] {
    let mut w = Writer::new();
    w.count(state.contracts.len());
    // BTreeMap iterates in id order.
    for c in state.contracts.values() {
        w.put(c);
    }
    h(tags::STATE, &w.finish())
}
