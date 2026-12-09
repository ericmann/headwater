// SPDX-License-Identifier: Apache-2.0

//! Quantum day records (PROTO 9): governance schedules the day classical keys stop counting.

use crate::hashes::quantum_day_hash;
use crate::state::State;
use hw_crypto::registry::governance_scheme;
use hw_types::alg::{self, AlgId};
use hw_types::records::{Approval, QuantumDay};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

/// Whether `alg` is retired at record time `t`: its retirement time is set and is `<= t`
/// (PROTO 9).
pub fn retired_at(state: &State, alg: AlgId, t: u64) -> bool {
    state.retirement.get(&alg).is_some_and(|r| *r <= t)
}

/// Whether a quantum day is effective at `t`: every classical algorithm the domain
/// accepts is retired at `t`. True from genesis when the domain accepts none (PROTO 9).
pub fn quantum_day_effective(state: &State, t: u64) -> bool {
    state
        .params
        .classical_algs()
        .into_iter()
        .all(|alg| retired_at(state, alg, t))
}

/// The retirement time the domain's classical algorithms all share, when they share one:
/// the single date of a whole-domain quantum day. `None` when any has none or they differ.
pub fn quantum_day_time(state: &State) -> Option<u64> {
    let classical = state.params.classical_algs();
    let first = state.retirement.get(classical.first()?)?;
    classical
        .iter()
        .all(|a| state.retirement.get(a) == Some(first))
        .then_some(*first)
}

/// A version-1 record names exactly the two classical algorithms of the 0.3 domain.
fn v1_affected_ok(affected: &[u8]) -> bool {
    let [a, b] = alg::V1_CHAIN_ALGS.map(AlgId::to_u8);
    affected.len() == 2
        && affected.contains(&a)
        && affected.contains(&b)
        && affected[0] != affected[1]
}

/// A version-2 record names a non-empty set of distinct classical algorithms the domain
/// accepts; the algorithms are returned.
fn v2_affected(state: &State, affected: &[u8]) -> Option<Vec<AlgId>> {
    let accepted = state.params.classical_algs();
    let algs: Option<Vec<AlgId>> = affected
        .iter()
        .map(|b| AlgId::from_u8(*b).filter(|a| accepted.contains(a)))
        .collect();
    let algs = algs?;
    let distinct: BTreeSet<AlgId> = algs.iter().copied().collect();
    (!algs.is_empty() && distinct.len() == algs.len()).then_some(algs)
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
    // A version-1 genesis keeps the checks of 0.3; a version-2 one the conditions of PROTO 9.
    let version_1 = state.params.version == 1;
    let algs = if version_1 {
        if !v1_affected_ok(&q.affected) {
            return Outcome::Rejected(Reject::Malformed);
        }
        alg::V1_CHAIN_ALGS.to_vec()
    } else {
        match v2_affected(state, &q.affected) {
            Some(a) => a,
            None => return Outcome::Rejected(Reject::BadArgs),
        }
    };
    let digest = quantum_day_hash(q);
    if !meets_threshold(state, &digest, &q.approvals) {
        return Outcome::Rejected(Reject::Governance);
    }
    let earliest = t.saturating_add(state.rules.min_notice_ms.saturating_mul(1000));
    if q.effective_record_time < earliest {
        return Outcome::Rejected(Reject::Governance);
    }
    let already = if version_1 {
        quantum_day_effective(state, t)
    } else {
        algs.iter().any(|a| retired_at(state, *a, t))
    };
    if already {
        return Outcome::Rejected(Reject::Duplicate);
    }
    for a in algs {
        state.retirement.insert(a, q.effective_record_time);
    }
    Outcome::Accepted
}
