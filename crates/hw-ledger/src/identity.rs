// SPDX-License-Identifier: Apache-2.0

//! Party registration, delegation and revocation (filled by a later task).

use crate::hashes::{party_id, party_reg_hash};
use crate::state::{PartyRecord, State};
use hw_crypto::registry::root_scheme;
use hw_types::alg::AlgId;
use hw_types::records::{Delegation, PartyRegistration, Revocation};
use hw_types::reject::{Outcome, Reject};

/// The longest registration label, in bytes (PROTO 4.1).
const MAX_LABEL_BYTES: usize = 64;

pub fn apply_registration(
    state: &mut State,
    _record_time: u64,
    reg: &PartyRegistration,
) -> Outcome {
    let scheme = match AlgId::from_u8(reg.root_alg)
        .filter(|a| a.is_root())
        .and_then(root_scheme)
    {
        Some(s) => s,
        None => return Outcome::Rejected(Reject::Malformed),
    };
    if reg.label.len() > MAX_LABEL_BYTES {
        return Outcome::Rejected(Reject::Malformed);
    }
    if !scheme.verify(&reg.root_pk, &party_reg_hash(reg), &reg.self_sig) {
        return Outcome::Rejected(Reject::BadRootSignature);
    }
    let id = party_id(reg.root_alg, &reg.root_pk);
    if state.parties.contains_key(&id) {
        return Outcome::Rejected(Reject::Duplicate);
    }
    state.parties.insert(
        id,
        PartyRecord {
            root_alg: reg.root_alg,
            root_pk: reg.root_pk.clone(),
        },
    );
    Outcome::Accepted
}

pub fn apply_delegation(_state: &mut State, _record_time: u64, _d: &Delegation) -> Outcome {
    Outcome::Rejected(Reject::Malformed)
}

pub fn apply_revocation(_state: &mut State, _record_time: u64, _r: &Revocation) -> Outcome {
    Outcome::Rejected(Reject::Malformed)
}
