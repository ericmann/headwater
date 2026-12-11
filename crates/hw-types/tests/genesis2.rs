// SPDX-License-Identifier: Apache-2.0

use hw_types::alg::{self, AlgId, Role};
use hw_types::canon::{CanonError, from_bytes, to_bytes};
use hw_types::genesis::{DomainGenesis, DomainParams, Genesis, Genesis2, ParamsError};

const MAX: u32 = 1 << 20;

fn cnsa() -> Genesis2 {
    Genesis2 {
        domain_label: "main".into(),
        ordering_alg: 13,
        ordering_pk: vec![1; 8],
        seal_alg: 15,
        seal_classical_pk: vec![2; 49],
        seal_kem_pk: vec![3; 16],
        governance_alg: 14,
        governance: vec![vec![4; 8], vec![5; 8]],
        threshold: 2,
        root_algs: vec![9],
        chain_algs: vec![10],
        static_algs: vec![12],
        created_at: 7,
    }
}

/// The encoding of `cnsa()` with the three lists replaced, assembled by hand.
fn with_lists(roots: &[u8], chains: &[u8], statics: &[u8]) -> Vec<u8> {
    let mut g = cnsa();
    g.root_algs = vec![9];
    g.chain_algs = vec![10];
    g.static_algs = vec![12];
    let good = to_bytes(&g);
    // The lists end the record: root, chain and static lists, then created_at (8 bytes).
    let tail = (4 + 1) * 3 + 8;
    let mut out = good[..good.len() - tail].to_vec();
    for l in [roots, chains, statics] {
        out.extend_from_slice(&(l.len() as u32).to_be_bytes());
        out.extend_from_slice(l);
    }
    out.extend_from_slice(&g.created_at.to_be_bytes());
    out
}

#[test]
fn genesis2_round_trips() {
    let g = cnsa();
    let bytes = to_bytes(&g);
    assert_eq!(from_bytes::<Genesis2>(&bytes, MAX), Ok(g.clone()));
    let mut empty_chain = g;
    empty_chain.chain_algs = vec![];
    let bytes = to_bytes(&empty_chain);
    assert_eq!(from_bytes::<Genesis2>(&bytes, MAX), Ok(empty_chain));
}

#[test]
fn genesis2_with_an_unsorted_list_fails_to_decode() {
    assert_eq!(
        from_bytes::<Genesis2>(&with_lists(&[9], &[10], &[12]), MAX),
        Ok(cnsa())
    );
    for (r, c, s) in [
        (&[1u8, 0][..], &[10u8][..], &[12u8][..]),
        (&[9], &[3, 2], &[12]),
        (&[9], &[10], &[12, 4]),
    ] {
        assert_eq!(
            from_bytes::<Genesis2>(&with_lists(r, c, s), MAX),
            Err(CanonError::Unsorted)
        );
    }
}

#[test]
fn genesis2_with_a_duplicated_list_entry_fails_to_decode() {
    for (r, c, s) in [
        (&[1u8, 1][..], &[10u8][..], &[12u8][..]),
        (&[9], &[2, 2], &[12]),
        (&[9], &[10], &[4, 4]),
    ] {
        assert_eq!(
            from_bytes::<Genesis2>(&with_lists(r, c, s), MAX),
            Err(CanonError::Unsorted)
        );
    }
}

#[test]
fn v1_params_are_the_protocol_section_12_sets() {
    let g = Genesis {
        domain_label: "coop".into(),
        ordering_alg: 5,
        ordering_pk: vec![1; 8],
        seal_classical_pk: [2; 32],
        seal_kem_pk: vec![3; 16],
        governance: vec![vec![4; 8]],
        threshold: 1,
        created_at: 9,
    };
    let dg = DomainGenesis::V1(g.clone());
    assert_eq!((dg.version(), dg.label()), (1, "coop"));
    assert_eq!(dg.ordering_pk(), &[1u8; 8][..]);
    let p = dg.params().unwrap();
    assert_eq!(p, DomainParams::from(&g));
    assert_eq!(p.version, 1);
    assert_eq!(p.root_algs, alg::V1_ROOT_ALGS.to_vec());
    assert_eq!(p.chain_algs, alg::V1_CHAIN_ALGS.to_vec());
    assert_eq!(p.static_algs, alg::V1_STATIC_ALGS.to_vec());
    assert_eq!(p.ordering_alg, alg::V1_ORDERING);
    assert_eq!(p.governance_alg, alg::V1_GOVERNANCE);
    assert_eq!(p.seal_alg, alg::V1_SEAL);
    assert_eq!(p.seal_classical_pk, vec![2; 32]);
    assert!(p.accepts(Role::Root, AlgId::MlDsa65));
    assert!(!p.accepts(Role::Root, AlgId::MlDsa87));
    assert!(p.accepts(Role::ChainLane, AlgId::Ed25519));
    assert!(!p.accepts(Role::ChainLane, AlgId::P384));
    assert!(p.accepts(Role::StaticLane, AlgId::MlDsa44));
    assert!(!p.accepts(Role::StaticLane, AlgId::StaticMlDsa65));
    assert_eq!(p.classical_algs(), alg::V1_CHAIN_ALGS.to_vec());
}

#[test]
fn v2_params_read_the_lists_and_the_rows() {
    let p = DomainParams::try_from(&cnsa()).unwrap();
    assert_eq!(p.version, 2);
    assert_eq!(p.root_algs, vec![AlgId::MlDsa87]);
    assert_eq!(p.chain_algs, vec![AlgId::P384]);
    assert_eq!(p.static_algs, vec![AlgId::StaticMlDsa87]);
    assert_eq!(p.ordering_alg, AlgId::OrderingMlDsa87);
    assert_eq!(p.governance_alg, AlgId::GovernanceMlDsa87);
    assert_eq!(p.seal_alg, AlgId::HybridSealP384);
    assert!(p.accepts(Role::Ordering, AlgId::OrderingMlDsa87));
    assert!(!p.accepts(Role::Ordering, AlgId::OrderingMlDsa65));
    assert_eq!(p.classical_algs(), vec![AlgId::P384]);
    let dg = DomainGenesis::V2(cnsa());
    assert_eq!((dg.version(), dg.label()), (2, "main"));
}

#[test]
fn v2_params_reject_an_identifier_of_another_role() {
    type Edit = fn(&mut Genesis2);
    let edits: [(&str, Edit); 6] = [
        ("ordering_alg", |g| g.ordering_alg = 1),
        ("governance_alg", |g| g.governance_alg = 13),
        ("seal_alg", |g| g.seal_alg = 6),
        ("root_algs", |g| g.root_algs = vec![2]),
        ("chain_algs", |g| g.chain_algs = vec![9]),
        ("static_algs", |g| g.static_algs = vec![1]),
    ];
    for (field, edit) in edits {
        let mut g = cnsa();
        edit(&mut g);
        assert_eq!(
            DomainParams::try_from(&g),
            Err(ParamsError::WrongRole(field)),
            "{field}"
        );
    }
    let mut g = cnsa();
    g.chain_algs = vec![200];
    assert_eq!(
        DomainParams::try_from(&g),
        Err(ParamsError::UnknownAlg("chain_algs"))
    );
    // The baseline row is no row of any ledger role.
    let mut g = cnsa();
    g.ordering_alg = AlgId::FnDsa512.to_u8();
    assert!(DomainParams::try_from(&g).is_err());
}

#[test]
fn v2_params_reject_empty_root_or_static_lists() {
    let mut g = cnsa();
    g.root_algs = vec![];
    assert_eq!(
        DomainParams::try_from(&g),
        Err(ParamsError::Empty("root_algs"))
    );
    let mut g = cnsa();
    g.static_algs = vec![];
    assert_eq!(
        DomainParams::try_from(&g),
        Err(ParamsError::Empty("static_algs"))
    );
}

#[test]
fn v2_params_allow_an_empty_chain_list() {
    let mut g = cnsa();
    g.chain_algs = vec![];
    let p = DomainParams::try_from(&g).unwrap();
    assert!(p.chain_algs.is_empty() && p.classical_algs().is_empty());
}

#[test]
fn accepts_decides_ordering_governance_and_seal_by_the_genesis_row() {
    let p = DomainParams::try_from(&cnsa()).unwrap();
    assert!(p.accepts(Role::Governance, AlgId::GovernanceMlDsa87));
    assert!(!p.accepts(Role::Governance, AlgId::GovernanceMlDsa65));
    assert!(p.accepts(Role::Seal, AlgId::HybridSealP384));
    assert!(!p.accepts(Role::Seal, AlgId::HybridSeal));
    assert!(p.accepts(Role::Ordering, AlgId::OrderingMlDsa87));
    assert!(!p.accepts(Role::Ordering, AlgId::OrderingMlDsa65));
    assert!(!p.accepts(Role::Baseline, AlgId::FnDsa512));
}

#[test]
fn params_errors_name_the_field() {
    assert_eq!(
        ParamsError::UnknownAlg("chain_algs").to_string(),
        "chain_algs names no algorithm"
    );
    assert_eq!(
        ParamsError::WrongRole("seal_alg").to_string(),
        "seal_alg names an algorithm of another role"
    );
    assert_eq!(
        ParamsError::Empty("root_algs").to_string(),
        "root_algs is empty"
    );
}
