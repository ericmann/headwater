// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::root_scheme;
use hw_crypto::traits::KeyPair;
use hw_ledger::build::{approve_quantum_day, new_quantum_day};
use hw_ledger::quantum_day::{quantum_day_effective, quantum_day_time};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply, state_digest};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::DomainId;
use hw_types::records::{Approval, Envelope, QuantumDay};
use hw_types::reject::{Outcome, Reject};

const NONCE: [u8; 16] = [3; 16];

fn classical() -> Vec<u8> {
    vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()]
}

fn keys(n: u8) -> Vec<KeyPair> {
    let s = root_scheme(AlgId::MlDsa65).unwrap();
    (0..n)
        .map(|i| s.keygen(&vec![i + 1; s.seed_len()]).unwrap())
        .collect()
}

fn setup(threshold: u32, members: u8) -> (State, Vec<KeyPair>) {
    let ks = keys(members);
    let g = Genesis {
        domain_label: "test".into(),
        ordering_alg: 5,
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: ks.iter().map(|k| k.pk.clone()).collect(),
        threshold,
        created_at: 0,
    };
    (genesis_state(&g, &Config::default()), ks)
}

fn notice(st: &State) -> u64 {
    st.rules.min_notice_ms * 1000
}

fn record(st: &State, ks: &[KeyPair], who: &[u32], eff: u64, affected: Vec<u8>) -> QuantumDay {
    let approvals = who
        .iter()
        .map(|m| {
            approve_quantum_day(
                *m,
                &ks[*m as usize],
                st.domain,
                eff,
                affected.clone(),
                NONCE,
            )
        })
        .collect();
    new_quantum_day(st.domain, eff, affected, NONCE, approvals)
}

fn run(st: &mut State, t: u64, q: QuantumDay) -> Outcome {
    apply(st, t, &Envelope::QuantumDay(q))
}

#[test]
fn rule_9_threshold_of_distinct_valid_members() {
    let (mut st, ks) = setup(2, 3);
    let eff = 10 + notice(&st) + 5;
    let q = record(&st, &ks, &[0, 2], eff, classical());
    assert_eq!(run(&mut st, 10, q), Outcome::Accepted);
    assert_eq!(quantum_day_time(&st), Some(eff));
}

#[test]
fn rule_9_one_member_alone_is_governance_failure() {
    let (mut st, ks) = setup(2, 3);
    let eff = 10 + notice(&st);
    let q = record(&st, &ks, &[1], eff, classical());
    assert_eq!(run(&mut st, 10, q), Outcome::Rejected(Reject::Governance));
    assert!(st.retirement.is_empty());
}

#[test]
fn rule_9_same_member_twice_counts_once() {
    let (mut st, ks) = setup(2, 3);
    let eff = 10 + notice(&st);
    let q = record(&st, &ks, &[1, 1], eff, classical());
    assert_eq!(run(&mut st, 10, q), Outcome::Rejected(Reject::Governance));
}

#[test]
fn rule_9_invalid_signature_is_not_counted() {
    let (mut st, ks) = setup(2, 3);
    let eff = 10 + notice(&st);
    let mut q = record(&st, &ks, &[0, 1], eff, classical());
    q.approvals[1].sig[0] ^= 1;
    assert_eq!(
        run(&mut st, 10, q.clone()),
        Outcome::Rejected(Reject::Governance)
    );
    // Member 2 signing with member 1's key is also not counted.
    let forged = approve_quantum_day(2, &ks[1], st.domain, eff, classical(), NONCE);
    q.approvals[1] = forged;
    assert_eq!(run(&mut st, 10, q), Outcome::Rejected(Reject::Governance));
}

#[test]
fn rule_9_unknown_member_index_is_not_counted_and_does_not_panic() {
    let (mut st, ks) = setup(2, 3);
    let eff = 10 + notice(&st);
    let mut q = record(&st, &ks, &[0], eff, classical());
    for m in [3u32, 1000, u32::MAX] {
        q.approvals.push(Approval {
            member: m,
            sig: vec![0; 3309],
        });
    }
    assert_eq!(run(&mut st, 10, q), Outcome::Rejected(Reject::Governance));
}

#[test]
fn rule_9_notice_period_enforced_inclusive() {
    let (mut st, ks) = setup(1, 1);
    let early = 10 + notice(&st) - 1;
    let q = record(&st, &ks, &[0], early, classical());
    assert_eq!(run(&mut st, 10, q), Outcome::Rejected(Reject::Governance));
    let exact = 10 + notice(&st);
    let q = record(&st, &ks, &[0], exact, classical());
    assert_eq!(run(&mut st, 10, q), Outcome::Accepted);
}

#[test]
fn rule_9_pending_day_can_move_earlier_and_later() {
    let (mut st, ks) = setup(1, 1);
    let base = 10 + notice(&st);
    let q = record(&st, &ks, &[0], base + 1000, classical());
    assert_eq!(run(&mut st, 10, q), Outcome::Accepted);
    let q = record(&st, &ks, &[0], base + 10, classical());
    assert_eq!(run(&mut st, 11, q), Outcome::Accepted);
    assert_eq!(quantum_day_time(&st), Some(base + 10));
    let q = record(&st, &ks, &[0], base + 5000, classical());
    assert_eq!(run(&mut st, 12, q), Outcome::Accepted);
    assert_eq!(quantum_day_time(&st), Some(base + 5000));
    assert!(!quantum_day_effective(&st, base + 4999));
    assert!(quantum_day_effective(&st, base + 5000));
}

#[test]
fn rule_9_effective_day_is_permanent_duplicate() {
    let (mut st, ks) = setup(1, 1);
    let eff = 10 + notice(&st);
    let q = record(&st, &ks, &[0], eff, classical());
    assert_eq!(run(&mut st, 10, q), Outcome::Accepted);
    let t = eff + 1;
    let q = record(&st, &ks, &[0], t + notice(&st) + 100, classical());
    assert_eq!(run(&mut st, t, q), Outcome::Rejected(Reject::Duplicate));
    assert_eq!(quantum_day_time(&st), Some(eff));
}

#[test]
fn rule_9_affected_must_be_the_two_classical_algorithms() {
    let (mut st, ks) = setup(1, 1);
    let eff = 10 + notice(&st);
    let dom = st.clone();
    let a = |v: Vec<u8>| record(&dom, &ks, &[0], eff, v);
    let bad = [
        vec![],
        vec![2],
        vec![2, 2],
        vec![2, 3, 1],
        vec![1, 2],
        vec![3, 4],
    ];
    for v in bad {
        let q = a(v);
        assert_eq!(run(&mut st, 10, q), Outcome::Rejected(Reject::Malformed));
    }
    let q = a(vec![3, 2]);
    assert_eq!(run(&mut st, 10, q), Outcome::Accepted);
}

#[test]
fn rule_9_wrong_domain() {
    let (mut st, ks) = setup(1, 1);
    let eff = 10 + notice(&st);
    let other = DomainId([9; 32]);
    let ap = approve_quantum_day(0, &ks[0], other, eff, classical(), NONCE);
    let q = new_quantum_day(other, eff, classical(), NONCE, vec![ap]);
    assert_eq!(run(&mut st, 10, q), Outcome::Rejected(Reject::WrongDomain));
}

#[test]
fn accepted_record_leaves_state_digest_unchanged() {
    let (mut st, ks) = setup(1, 1);
    let before = state_digest(&st);
    let eff = 10 + notice(&st);
    let q = record(&st, &ks, &[0], eff, classical());
    assert_eq!(run(&mut st, 10, q), Outcome::Accepted);
    assert_eq!(state_digest(&st), before);
}
