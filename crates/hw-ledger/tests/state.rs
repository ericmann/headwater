// SPDX-License-Identifier: Apache-2.0

use hw_crypto::hash::h;
use hw_ledger::hashes::{contract_id, delegation_id, domain_id};
use hw_ledger::state::{Lane, PartyRecord, genesis_state};
use hw_ledger::state_digest;
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::Genesis;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::{Delegation, DelegationKind, LaneState, LaneStatus, Scope};
use std::collections::BTreeSet;

fn genesis() -> Genesis {
    Genesis {
        domain_label: "test".into(),
        ordering_alg: 1,
        ordering_pk: vec![1, 2, 3],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5, 6],
        governance: vec![vec![7], vec![8], vec![9]],
        threshold: 2,
        created_at: 10,
    }
}

fn contract(n: u8) -> Contract {
    Contract {
        id: ContractId([n; 32]),
        template: "Iou".into(),
        args: vec![n],
        signatories: BTreeSet::from([PartyId([n; 32])]),
        observers: BTreeSet::new(),
        created_at: n as u64,
    }
}

fn delegation() -> Delegation {
    Delegation {
        party: PartyId([1; 32]),
        domain: domain_id(&genesis()),
        kind: DelegationKind::Chain {
            alg: 2,
            c1: [3; 32],
        },
        scope: Scope {
            templates: vec![],
            max_amount: None,
        },
        not_before: 1,
        not_after: 2,
        max_uses: 3,
        supersedes: None,
        nonce: [4; 16],
        root_sig: vec![5],
    }
}

#[test]
fn genesis_state_takes_domain_and_rules_from_genesis_and_config() {
    let g = genesis();
    let mut c = Config::default();
    c.limits.max_record_bytes = 1234;
    c.limits.max_authorizations = 7;
    c.quantum_day.min_notice_ms = 99;
    c.bench.allow_classical_static = true;
    let s = genesis_state(&g, &c);
    assert_eq!(s.domain, domain_id(&g));
    assert_eq!(s.rules.max_record_bytes, 1234);
    assert_eq!(s.rules.max_authorizations, 7);
    assert_eq!(s.rules.governance_threshold, g.threshold);
    assert_eq!(s.rules.min_notice_ms, 99);
    assert!(s.rules.allow_classical_static);
    assert_eq!(s.params.static_algs, vec![AlgId::MlDsa44]);
    assert_eq!(s.params.version, 1);
    assert_eq!(s.governance, g.governance);
    assert!(s.parties.is_empty() && s.lanes.is_empty() && s.contracts.is_empty());
    assert!(s.retirement.is_empty());
}

#[test]
fn domain_id_changes_with_any_genesis_field() {
    let base = genesis();
    let id = domain_id(&base);
    let variants: Vec<Genesis> = vec![
        Genesis {
            domain_label: "x".into(),
            ..base.clone()
        },
        Genesis {
            ordering_alg: 9,
            ..base.clone()
        },
        Genesis {
            ordering_pk: vec![0],
            ..base.clone()
        },
        Genesis {
            seal_classical_pk: [0; 32],
            ..base.clone()
        },
        Genesis {
            seal_kem_pk: vec![0],
            ..base.clone()
        },
        Genesis {
            governance: vec![],
            ..base.clone()
        },
        Genesis {
            threshold: 3,
            ..base.clone()
        },
        Genesis {
            created_at: 11,
            ..base.clone()
        },
    ];
    for v in variants {
        assert_ne!(domain_id(&v), id);
    }
    assert_eq!(domain_id(&base), id);
}

#[test]
fn empty_state_digest_is_hash_of_empty_list() {
    let s = genesis_state(&genesis(), &Config::default());
    assert_eq!(state_digest(&s), h("hw/state/v1", &0u32.to_be_bytes()));
}

#[test]
fn state_digest_ignores_lanes_and_parties() {
    let mut s = genesis_state(&genesis(), &Config::default());
    s.contracts.insert(ContractId([1; 32]), contract(1));
    let before = state_digest(&s);
    s.parties.insert(
        PartyId([9; 32]),
        PartyRecord {
            root_alg: 1,
            root_pk: vec![1],
        },
    );
    let d = delegation();
    s.lanes.insert(
        delegation_id(&d),
        Lane {
            delegation: d,
            state: LaneState {
                status: LaneStatus::Open,
                open_commit: [0; 32],
                uses: 0,
            },
            seen: BTreeSet::new(),
        },
    );
    assert_eq!(state_digest(&s), before);
    s.contracts.insert(ContractId([2; 32]), contract(2));
    assert_ne!(state_digest(&s), before);
}

#[test]
fn state_digest_is_order_independent_of_insertion() {
    let mut a = genesis_state(&genesis(), &Config::default());
    let mut b = a.clone();
    for n in [3u8, 1, 2] {
        a.contracts.insert(ContractId([n; 32]), contract(n));
    }
    for n in [1u8, 2, 3] {
        b.contracts.insert(ContractId([n; 32]), contract(n));
    }
    assert_eq!(state_digest(&a), state_digest(&b));
}

#[test]
fn delegation_id_ignores_root_sig() {
    let a = delegation();
    let mut b = a.clone();
    b.root_sig = vec![9, 9, 9];
    assert_eq!(delegation_id(&a), delegation_id(&b));
    let mut c = a.clone();
    c.nonce = [0; 16];
    assert_ne!(delegation_id(&a), delegation_id(&c));
}

#[test]
fn contract_id_depends_on_submission_and_index() {
    let s1 = SubmissionId([1; 16]);
    let s2 = SubmissionId([2; 16]);
    assert_ne!(contract_id(&s1, 0), contract_id(&s1, 1));
    assert_ne!(contract_id(&s1, 0), contract_id(&s2, 0));
    assert_eq!(contract_id(&s1, 0), contract_id(&s1, 0));
}
