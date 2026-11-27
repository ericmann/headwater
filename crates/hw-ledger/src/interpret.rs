// SPDX-License-Identifier: Apache-2.0

//! Interpretation of a command (PROTO 10) against the ledger's contract store.

use crate::state::State;
use hw_contracts::Registry;
use hw_crypto::hash::Sha3Hasher;
use hw_types::ids::PartyId;
use hw_types::records::Submission;
use hw_types::reject::Reject;
use std::collections::BTreeSet;

/// Run the command with `authority` as the initial authority set. On success the
/// archives and creates are applied to the store; on failure the store is unchanged.
pub fn interpret(
    state: &mut State,
    record_time: u64,
    submission: &Submission,
    authority: &BTreeSet<PartyId>,
) -> Result<(), Reject> {
    let effects = hw_contracts::interpret(
        &Registry::builtin(),
        &state.contracts,
        &Sha3Hasher,
        &submission.submission_id,
        record_time,
        &submission.command,
        authority,
    )?;
    for id in &effects.archived {
        state.contracts.remove(id);
    }
    for contract in effects.created {
        state.contracts.insert(contract.id, contract);
    }
    Ok(())
}
