// SPDX-License-Identifier: Apache-2.0

//! The single entry point for every validity decision (filled by a later task).

use crate::state::State;
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};

pub fn apply(_state: &mut State, _record_time: u64, _envelope: &Envelope) -> Outcome {
    Outcome::Rejected(Reject::Malformed)
}
