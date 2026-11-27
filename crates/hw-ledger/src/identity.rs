// SPDX-License-Identifier: Apache-2.0

//! Party registration, delegation and revocation (filled by a later task).

use crate::state::State;
use hw_types::records::{Delegation, PartyRegistration, Revocation};
use hw_types::reject::{Outcome, Reject};

pub fn apply_registration(
    _state: &mut State,
    _record_time: u64,
    _reg: &PartyRegistration,
) -> Outcome {
    Outcome::Rejected(Reject::Malformed)
}

pub fn apply_delegation(_state: &mut State, _record_time: u64, _d: &Delegation) -> Outcome {
    Outcome::Rejected(Reject::Malformed)
}

pub fn apply_revocation(_state: &mut State, _record_time: u64, _r: &Revocation) -> Outcome {
    Outcome::Rejected(Reject::Malformed)
}
