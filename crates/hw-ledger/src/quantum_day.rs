// SPDX-License-Identifier: Apache-2.0

//! Quantum day records (PROTO 9): governance schedules the day classical keys stop counting.

use crate::hashes::quantum_day_hash;
use crate::state::State;
use hw_crypto::registry::governance_scheme;
use hw_types::alg::{self, AlgId};
use hw_types::records::{Approval, QuantumDay};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

/// True when an accepted quantum day is effective at record time `t`.
pub fn effective_at(state: &State, t: u64) -> bool {
    state.quantum_day.is_some_and(|e| e <= t)
}

fn affected_ok(affected: &[u8]) -> bool {
    let [a, b] = alg::V1_CHAIN_ALGS.map(AlgId::to_u8);
    affected.len() == 2
        && affected.contains(&a)
        && affected.contains(&b)
        && affected[0] != affected[1]
}

/// Whether at least `governance.threshold` distinct genesis members signed `digest`
/// with their governance keys. Used by every record governance approves.
pub(crate) fn meets_threshold(state: &State, digest: &[u8; 32], approvals: &[Approval]) -> bool {
    let Some(scheme) = governance_scheme(state.params.governance_alg) else {
        return false;
    };
    let mut seen = BTreeSet::new();
    for a in approvals {
        let Some(pk) = usize::try_from(a.member)
            .ok()
            .and_then(|i| state.governance.get(i))
        else {
            continue;
        };
        if scheme.verify(pk, digest, &a.sig) {
            seen.insert(a.member);
        }
    }
    seen.len() as u64 >= u64::from(state.rules.governance_threshold)
}

pub fn apply_quantum_day(state: &mut State, t: u64, q: &QuantumDay) -> Outcome {
    if q.domain != state.domain {
        return Outcome::Rejected(Reject::WrongDomain);
    }
    if !affected_ok(&q.affected) {
        return Outcome::Rejected(Reject::Malformed);
    }
    let digest = quantum_day_hash(q);
    if !meets_threshold(state, &digest, &q.approvals) {
        return Outcome::Rejected(Reject::Governance);
    }
    let earliest = t.saturating_add(state.rules.min_notice_ms.saturating_mul(1000));
    if q.effective_record_time < earliest {
        return Outcome::Rejected(Reject::Governance);
    }
    if effective_at(state, t) {
        return Outcome::Rejected(Reject::Duplicate);
    }
    state.quantum_day = Some(q.effective_record_time);
    Outcome::Accepted
}
