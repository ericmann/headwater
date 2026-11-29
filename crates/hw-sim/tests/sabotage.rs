// SPDX-License-Identifier: Apache-2.0

//! The simulation must catch a deliberately broken ledger. Each applier below wraps the
//! canonical one and is installed on the sequencer and on every participant, so the replicas
//! agree with one another and only the invariants and the oracle can see the fault.

mod common;

use common::{first_failure, run_seeds};
use hw_ledger::state::State;
use hw_ledger::{Applier, Canonical};
use hw_types::records::{DelegationKind, Envelope};
use hw_types::reject::{Outcome, Reject};
use std::sync::Arc;

/// (1) Accepts a spent key: a submission the canonical ledger refuses with
/// `E_COMMITMENT_MISMATCH` is reported `Accepted` when it reveals a key whose index the lane
/// has already consumed. Nothing is applied for it.
struct AcceptsSpentKey;

impl Applier for AcceptsSpentKey {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        let canonical = Canonical.apply(state, t, e);
        if canonical == Outcome::Rejected(Reject::CommitmentMismatch)
            && let Envelope::Submission(s) = e
        {
            let spent = s.authorizations.iter().any(|a| {
                state.lanes.get(&a.delegation_id).is_some_and(|lane| {
                    matches!(lane.delegation.kind, DelegationKind::Chain { .. })
                        && a.index <= lane.state.uses
                })
            });
            if spent {
                return Outcome::Accepted;
            }
        }
        canonical
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// (2) Skips a revocation: a revocation the canonical ledger would accept is reported
/// `Accepted` and not applied, so the lane stays open.
struct SkipsRevocation;

impl Applier for SkipsRevocation {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        if matches!(e, Envelope::Revocation(_)) {
            let mut scratch = state.clone();
            if Canonical.apply(&mut scratch, t, e) == Outcome::Accepted {
                return Outcome::Accepted;
            }
        }
        Canonical.apply(state, t, e)
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// (3) Mis-reports a digest: one bit of the contract-store digest is flipped.
struct MisreportsDigest;

impl Applier for MisreportsDigest {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        Canonical.apply(state, t, e)
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        let mut d = Canonical.state_digest(state);
        d[31] ^= 0x80;
        d
    }
}

#[test]
fn a_ledger_that_accepts_a_spent_key_is_caught() {
    let results = run_seeds(Arc::new(AcceptsSpentKey), true);
    let (seed, invariant) = first_failure(&results).expect("the sabotage was not caught");
    println!("first failing seed {seed}: {invariant}");
    assert!(
        matches!(invariant.as_str(), "I2" | "I7"),
        "seed {seed} reported {invariant}"
    );
}

#[test]
fn a_ledger_that_skips_a_revocation_is_caught() {
    let results = run_seeds(Arc::new(SkipsRevocation), true);
    let (seed, invariant) = first_failure(&results).expect("the sabotage was not caught");
    println!("first failing seed {seed}: {invariant}");
    assert_eq!(invariant, "I7", "seed {seed}");
}

#[test]
fn a_ledger_that_misreports_the_digest_is_caught() {
    let results = run_seeds(Arc::new(MisreportsDigest), true);
    let (seed, invariant) = first_failure(&results).expect("the sabotage was not caught");
    println!("first failing seed {seed}: {invariant}");
    assert_eq!(invariant, "I1", "seed {seed}");
}

#[test]
fn the_canonical_ledger_passes_the_same_seeds() {
    let results = run_seeds(Arc::new(Canonical), false);
    assert_eq!(results.len(), common::SEEDS.len());
    for r in &results {
        assert!(
            r.violations.is_empty(),
            "seed {}: {:?}",
            r.seed,
            r.violations
        );
    }
}
