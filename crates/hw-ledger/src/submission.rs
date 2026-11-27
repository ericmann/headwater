// SPDX-License-Identifier: Apache-2.0

//! Submission validation (filled by a later task).

use crate::state::State;
use hw_types::records::Submission;
use hw_types::reject::{Outcome, Reject};

pub fn apply_submission(_state: &mut State, _record_time: u64, _s: &Submission) -> Outcome {
    Outcome::Rejected(Reject::Malformed)
}
