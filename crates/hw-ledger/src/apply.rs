// SPDX-License-Identifier: Apache-2.0

//! The single entry point for every validity decision.

use crate::identity::{apply_delegation, apply_registration, apply_revocation};
use crate::links::{apply_domain_link, apply_domain_link2};
use crate::quantum_day::apply_quantum_day;
use crate::state::State;
use crate::submission::apply_submission;
use hw_types::records::Envelope;
use hw_types::reject::Outcome;

/// Dispatch on the envelope variant. Never panics; a rejection changes nothing.
pub fn apply(state: &mut State, record_time: u64, envelope: &Envelope) -> Outcome {
    match envelope {
        Envelope::PartyRegistration(r) => apply_registration(state, record_time, r),
        Envelope::Delegation(d) => apply_delegation(state, record_time, d),
        Envelope::Revocation(r) => apply_revocation(state, record_time, r),
        Envelope::Submission(s) => apply_submission(state, record_time, s),
        Envelope::QuantumDay(q) => apply_quantum_day(state, record_time, q),
        Envelope::DomainLink(l) => apply_domain_link(state, l),
        Envelope::DomainLink2(l) => apply_domain_link2(state, l),
    }
}
