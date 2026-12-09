// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_crypto::traits::{KeyPair, RootScheme};
use hw_ledger::build::{
    DelegationParams, first_commitment, id_of, new_delegation, new_registration, new_revocation,
    party_of,
};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{DelegationId, DomainId, PartyId};
use hw_types::records::{Delegation, DelegationKind, Envelope, LaneStatus, Revocation, Scope};
use hw_types::reject::{Outcome, Reject};

struct Party {
    scheme: &'static dyn RootScheme,
    keys: KeyPair,
    id: PartyId,
}

fn genesis() -> Genesis {
    Genesis {
        domain_label: "test".into(),
        ordering_alg: 5,
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    }
}

fn state_with(config: &Config) -> State {
    genesis_state(&genesis(), config)
}

fn register(st: &mut State, seed: u8) -> Party {
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let keys = scheme.keygen(&vec![seed; scheme.seed_len()]).unwrap();
    let reg = new_registration(scheme, &keys, "p");
    assert_eq!(
        apply(st, 1, &Envelope::PartyRegistration(reg)),
        Outcome::Accepted
    );
    let id = party_of(scheme, &keys);
    Party { scheme, keys, id }
}

fn chain_kind() -> DelegationKind {
    DelegationKind::Chain {
        alg: AlgId::Ed25519.to_u8(),
        c1: first_commitment(AlgId::Ed25519, &[9; 32]),
    }
}

fn params(p: &Party, st: &State, kind: DelegationKind) -> DelegationParams {
    DelegationParams {
        party: p.id,
        domain: st.domain,
        kind,
        scope: Scope {
            templates: vec![],
            max_amount: None,
        },
        not_before: 0,
        not_after: 1000,
        max_uses: 5,
        supersedes: None,
        nonce: [1; 16],
    }
}

fn deleg(p: &Party, prm: DelegationParams) -> Delegation {
    new_delegation(p.scheme, &p.keys, prm)
}

fn go(st: &mut State, p: &Party, kind: DelegationKind) -> Outcome {
    let d = deleg(p, params(p, st, kind));
    run(st, d)
}

fn run(st: &mut State, d: Delegation) -> Outcome {
    apply(st, 10, &Envelope::Delegation(d))
}

fn rejected(r: Reject) -> Outcome {
    Outcome::Rejected(r)
}

#[test]
fn rule_4_2_party_must_be_registered() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let mut prm = params(&p, &st, chain_kind());
    prm.party = PartyId([0; 32]);
    assert_eq!(run(&mut st, deleg(&p, prm)), rejected(Reject::UnknownParty));
}

#[test]
fn rule_4_2_domain_must_match() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let mut prm = params(&p, &st, chain_kind());
    prm.domain = DomainId([0; 32]);
    assert_eq!(run(&mut st, deleg(&p, prm)), rejected(Reject::WrongDomain));
}

#[test]
fn rule_4_2_root_signature_must_verify() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let mut d = deleg(&p, params(&p, &st, chain_kind()));
    d.max_uses += 1;
    assert_eq!(run(&mut st, d), rejected(Reject::BadRootSignature));
    let mut d = deleg(&p, params(&p, &st, chain_kind()));
    d.root_sig.clear();
    assert_eq!(run(&mut st, d), rejected(Reject::BadRootSignature));
    assert!(st.lanes.is_empty());
}

#[test]
fn rule_4_2_not_before_after_order() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let mut prm = params(&p, &st, chain_kind());
    prm.not_before = 11;
    prm.not_after = 10;
    assert_eq!(run(&mut st, deleg(&p, prm)), rejected(Reject::Malformed));
    let mut prm = params(&p, &st, chain_kind());
    prm.not_before = 10;
    prm.not_after = 10;
    assert_eq!(run(&mut st, deleg(&p, prm)), Outcome::Accepted);
}

#[test]
fn rule_4_2_max_uses_at_least_one() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let mut prm = params(&p, &st, chain_kind());
    prm.max_uses = 0;
    assert_eq!(run(&mut st, deleg(&p, prm)), rejected(Reject::Malformed));
    let mut prm = params(&p, &st, chain_kind());
    prm.max_uses = 1;
    assert_eq!(run(&mut st, deleg(&p, prm)), Outcome::Accepted);
}

#[test]
fn rule_4_2_duplicate_id_rejected() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let d = deleg(&p, params(&p, &st, chain_kind()));
    assert_eq!(run(&mut st, d.clone()), Outcome::Accepted);
    assert_eq!(run(&mut st, d), rejected(Reject::Duplicate));
    assert_eq!(st.lanes.len(), 1);
}

#[test]
fn rule_4_2_supersedes_revokes_same_party_lane() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let old = deleg(&p, params(&p, &st, chain_kind()));
    let old_id = id_of(&old);
    assert_eq!(run(&mut st, old), Outcome::Accepted);
    let mut prm = params(&p, &st, chain_kind());
    prm.nonce = [2; 16];
    prm.supersedes = Some(old_id);
    let new = deleg(&p, prm);
    let new_id = id_of(&new);
    assert_eq!(run(&mut st, new), Outcome::Accepted);
    assert_eq!(st.lanes[&old_id].state.status, LaneStatus::Revoked);
    assert_eq!(st.lanes[&new_id].state.status, LaneStatus::Open);
}

#[test]
fn rule_4_2_supersedes_of_other_party_lane_has_no_effect() {
    let mut st = state_with(&Config::default());
    let a = register(&mut st, 1);
    let b = register(&mut st, 2);
    let theirs = deleg(&a, params(&a, &st, chain_kind()));
    let theirs_id = id_of(&theirs);
    assert_eq!(run(&mut st, theirs), Outcome::Accepted);
    let mut prm = params(&b, &st, chain_kind());
    prm.supersedes = Some(theirs_id);
    assert_eq!(run(&mut st, deleg(&b, prm)), Outcome::Accepted);
    assert_eq!(st.lanes[&theirs_id].state.status, LaneStatus::Open);
    let mut prm = params(&b, &st, chain_kind());
    prm.nonce = [3; 16];
    prm.supersedes = Some(DelegationId([0xee; 32]));
    assert_eq!(run(&mut st, deleg(&b, prm)), Outcome::Accepted);
}

#[test]
fn rule_4_2_chain_lane_starts_open_with_c1() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let kind = chain_kind();
    let DelegationKind::Chain { c1, .. } = kind.clone() else {
        unreachable!()
    };
    let d = deleg(&p, params(&p, &st, kind));
    let id = id_of(&d);
    assert_eq!(run(&mut st, d), Outcome::Accepted);
    let lane = &st.lanes[&id];
    assert_eq!(lane.state.status, LaneStatus::Open);
    assert_eq!(lane.state.open_commit, c1);
    assert_eq!(lane.state.uses, 0);
    assert!(lane.seen.is_empty());
}

#[test]
fn chain_lane_algorithm_must_be_classical() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    for alg in [AlgId::MlDsa44.to_u8(), AlgId::MlDsa65.to_u8(), 200] {
        let kind = DelegationKind::Chain { alg, c1: [0; 32] };
        assert_eq!(go(&mut st, &p, kind), rejected(Reject::Algorithm));
    }
}

fn static_pk(alg: AlgId) -> Vec<u8> {
    let s = lane_scheme(alg).unwrap();
    s.keypair_from_bytes(&[5; 32]).unwrap().pk
}

#[test]
fn rule_4_2_static_requires_configured_algorithm() {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let alg = st.params.static_algs[0].to_u8();
    let a = AlgId::from_u8(alg).unwrap();
    let ok = DelegationKind::Static {
        alg,
        pk: static_pk(a),
    };
    assert_eq!(go(&mut st, &p, ok), Outcome::Accepted);
    let (id, lane) = st.lanes.iter().next().unwrap();
    assert_eq!(lane.state.open_commit, [0; 32]);
    assert_eq!(lane.state.status, LaneStatus::Open);
    let _ = id;
    // Wrong public key length.
    let mut prm = params(
        &p,
        &st,
        DelegationKind::Static {
            alg,
            pk: vec![1; 3],
        },
    );
    prm.nonce = [4; 16];
    assert_eq!(run(&mut st, deleg(&p, prm)), rejected(Reject::Malformed));
    // A root-only algorithm is never a static lane algorithm.
    let mut prm = params(
        &p,
        &st,
        DelegationKind::Static {
            alg: AlgId::MlDsa65.to_u8(),
            pk: static_pk(a),
        },
    );
    prm.nonce = [5; 16];
    assert_eq!(run(&mut st, deleg(&p, prm)), rejected(Reject::Algorithm));
}

#[test]
fn rule_4_2_classical_static_needs_allow_flag() {
    let kind = || DelegationKind::Static {
        alg: AlgId::Ed25519.to_u8(),
        pk: static_pk(AlgId::Ed25519),
    };
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    assert_eq!(go(&mut st, &p, kind()), rejected(Reject::Algorithm));
    let mut cfg = Config::default();
    cfg.bench.allow_classical_static = true;
    let mut st = state_with(&cfg);
    let p = register(&mut st, 1);
    assert_eq!(go(&mut st, &p, kind()), Outcome::Accepted);
}

fn lane_setup() -> (State, Party, DelegationId) {
    let mut st = state_with(&Config::default());
    let p = register(&mut st, 1);
    let d = deleg(&p, params(&p, &st, chain_kind()));
    let id = id_of(&d);
    assert_eq!(run(&mut st, d), Outcome::Accepted);
    (st, p, id)
}

fn revoke(st: &mut State, r: Revocation) -> Outcome {
    apply(st, 20, &Envelope::Revocation(r))
}

#[test]
fn rule_4_3_revocation_revokes_lane() {
    let (mut st, p, id) = lane_setup();
    let r = new_revocation(p.scheme, &p.keys, p.id, id);
    assert_eq!(revoke(&mut st, r.clone()), Outcome::Accepted);
    assert_eq!(st.lanes[&id].state.status, LaneStatus::Revoked);
    assert_eq!(revoke(&mut st, r), Outcome::Accepted);
    assert_eq!(st.lanes[&id].state.status, LaneStatus::Revoked);
}

#[test]
fn rule_4_3_unknown_delegation() {
    let (mut st, p, _) = lane_setup();
    let r = new_revocation(p.scheme, &p.keys, p.id, DelegationId([1; 32]));
    assert_eq!(revoke(&mut st, r), rejected(Reject::UnknownDelegation));
    let r = new_revocation(p.scheme, &p.keys, PartyId([3; 32]), DelegationId([1; 32]));
    assert_eq!(revoke(&mut st, r), rejected(Reject::UnknownParty));
}

#[test]
fn rule_4_3_bad_root_signature() {
    let (mut st, p, id) = lane_setup();
    let mut r = new_revocation(p.scheme, &p.keys, p.id, id);
    r.root_sig[0] ^= 1;
    assert_eq!(revoke(&mut st, r), rejected(Reject::BadRootSignature));
    assert_eq!(st.lanes[&id].state.status, LaneStatus::Open);
}

#[test]
fn rule_4_3_other_partys_lane() {
    let (mut st, _p, id) = lane_setup();
    let other = register(&mut st, 2);
    let r = new_revocation(other.scheme, &other.keys, other.id, id);
    assert_eq!(revoke(&mut st, r), rejected(Reject::UnknownDelegation));
    assert_eq!(st.lanes[&id].state.status, LaneStatus::Open);
}
