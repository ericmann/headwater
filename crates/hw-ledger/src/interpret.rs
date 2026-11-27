// SPDX-License-Identifier: Apache-2.0

//! Interpretation of a command (PROTO 10). The real interpreter arrives in P2-03.

use crate::state::State;
use hw_types::ids::PartyId;
use hw_types::records::Submission;
use hw_types::reject::Reject;
use std::collections::BTreeSet;

/// Stub: accepts every command.
pub fn interpret(
    _state: &mut State,
    _record_time: u64,
    _submission: &Submission,
    _authority: &BTreeSet<PartyId>,
) -> Result<(), Reject> {
    Ok(())
}
