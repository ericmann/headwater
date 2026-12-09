// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::root_scheme;
use hw_crypto::traits::{KeyPair, RootScheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, StaticSigner, first_commitment, id_of, new_delegation,
    new_registration, new_revocation, new_submission, party_of,
};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, LaneStatus, Scope, Submission};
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

fn new_state() -> State {
    genesis_state(&genesis(), &Config::default())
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

fn delegate(st: &mut State, p: &Party, kind: DelegationKind, nonce: u8) -> DelegationId {
    let d = new_delegation(
        p.scheme,
        &p.keys,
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
            max_uses: 100,
            supersedes: None,
            nonce: [nonce; 16],
        },
    );
    let id = id_of(&d);
    assert_eq!(apply(st, 2, &Envelope::Delegation(d)), Outcome::Accepted);
    id
}

fn chain_lane(st: &mut State, p: &Party, alg: AlgId, seed: u8) -> ChainSigner {
    let id = delegate(
        st,
        p,
        DelegationKind::Chain {
            alg: alg.to_u8(),
            c1: first_commitment(alg, &[seed; 32]),
        },
        seed,
    );
    ChainSigner::new(alg, [seed; 32], p.id, id)
}

fn static_lane(st: &mut State, p: &Party, seed: u8) -> StaticSigner {
    let alg = AlgId::Ed25519;
    let sc = hw_crypto::registry::lane_scheme(alg).unwrap();
    let mut cand = [seed; 32];
    let keys = loop {
        if let Some(k) = sc.keypair_from_bytes(&cand) {
            break k;
        }
        cand[0] = cand[0].wrapping_add(1);
    };
    st.rules.allow_classical_static = true;
    let id = delegate(
        st,
        p,
        DelegationKind::Static {
            alg: alg.to_u8(),
            pk: keys.pk.clone(),
        },
        seed,
    );
    StaticSigner {
        alg,
        keys,
        party: p.id,
        delegation_id: id,
    }
}

fn cmd(p: &Party) -> Command {
    let mut args = Vec::new();
    args.extend_from_slice(&p.id.0);
    args.extend_from_slice(&p.id.0);
    args.extend_from_slice(&5u64.to_be_bytes());
    Command::Create {
        template: "Iou".into(),
        args,
    }
}

fn sid(n: u8) -> SubmissionId {
    SubmissionId([n; 16])
}

fn chain_sub(st: &State, p: &Party, c: &mut ChainSigner, n: u8) -> Submission {
    let command = cmd(p);
    let a = c.authorize(&st.domain, &sid(n), 500, &command);
    new_submission(st.domain, sid(n), 500, command, vec![a])
}

fn run(st: &mut State, s: Submission) -> Outcome {
    apply(st, 10, &Envelope::Submission(s))
}

fn status(st: &State, id: &DelegationId) -> LaneStatus {
    st.lanes[id].state.status
}

#[test]
fn rule_6_1_01_wrong_domain() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let mut s = chain_sub(&st, &p, &mut c, 1);
    s.domain.0[0] ^= 1;
    let before = st.clone();
    assert_eq!(run(&mut st, s), Outcome::Rejected(Reject::WrongDomain));
    assert_eq!(st, before);
}

#[test]
fn rule_6_1_02_unknown_party() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let mut s = chain_sub(&st, &p, &mut c, 1);
    s.authorizations[0].party.0[0] ^= 1;
    assert_eq!(run(&mut st, s), Outcome::Rejected(Reject::UnknownParty));
}

#[test]
fn rule_6_1_02_unknown_delegation() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let mut s = chain_sub(&st, &p, &mut c, 1);
    s.authorizations[0].delegation_id.0[0] ^= 1;
    assert_eq!(
        run(&mut st, s),
        Outcome::Rejected(Reject::UnknownDelegation)
    );
}

#[test]
fn rule_6_1_02_delegation_of_other_party() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let q = register(&mut st, 2);
    let mut cq = chain_lane(&mut st, &q, AlgId::P256, 4);
    let command = cmd(&p);
    let a = cq.authorize(&st.domain, &sid(1), 500, &command);
    let mut a = a;
    a.party = p.id;
    let s = new_submission(st.domain, sid(1), 500, command, vec![a]);
    assert_eq!(
        run(&mut st, s),
        Outcome::Rejected(Reject::UnknownDelegation)
    );
}

#[test]
fn rule_6_1_02_duplicate_party() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c1 = chain_lane(&mut st, &p, AlgId::P256, 3);
    let mut c2 = chain_lane(&mut st, &p, AlgId::Ed25519, 4);
    let command = cmd(&p);
    let a1 = c1.authorize(&st.domain, &sid(1), 500, &command);
    let a2 = c2.authorize(&st.domain, &sid(1), 500, &command);
    let s = new_submission(st.domain, sid(1), 500, command, vec![a1, a2]);
    let before = st.clone();
    assert_eq!(run(&mut st, s), Outcome::Rejected(Reject::DuplicateParty));
    assert_eq!(st, before);
}

#[test]
fn rule_6_1_03_static_replay() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let sl = static_lane(&mut st, &p, 5);
    let command = cmd(&p);
    let a = sl.authorize(&st.domain, &sid(1), 500, &command);
    let s = new_submission(st.domain, sid(1), 500, command.clone(), vec![a.clone()]);
    assert_eq!(run(&mut st, s.clone()), Outcome::Accepted);
    let before = st.clone();
    assert_eq!(run(&mut st, s), Outcome::Rejected(Reject::Replay));
    assert_eq!(st, before);
}

#[test]
fn rule_6_1_04_closed_lane() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let id = c.delegation_id;
    st.lanes.get_mut(&id).unwrap().state.status = LaneStatus::Closed;
    let s = chain_sub(&st, &p, &mut c, 1);
    assert_eq!(run(&mut st, s), Outcome::Rejected(Reject::LaneClosed));
}

#[test]
fn rule_6_1_04_revoked_lane() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let r = new_revocation(p.scheme, &p.keys, p.id, c.delegation_id);
    assert_eq!(
        apply(&mut st, 3, &Envelope::Revocation(r)),
        Outcome::Accepted
    );
    let s = chain_sub(&st, &p, &mut c, 1);
    let before = st.lanes[&c.delegation_id].clone();
    assert_eq!(run(&mut st, s), Outcome::Rejected(Reject::Revoked));
    assert_eq!(st.lanes[&c.delegation_id], before);
}

#[test]
fn rule_6_1_05_commitment_mismatch_leaves_lane_unchanged() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    c.next_index = 2; // skip key 1
    let s = chain_sub(&st, &p, &mut c, 1);
    let before = st.lanes[&c.delegation_id].clone();
    assert_eq!(
        run(&mut st, s),
        Outcome::Rejected(Reject::CommitmentMismatch)
    );
    assert_eq!(st.lanes[&c.delegation_id], before);
}

#[test]
fn rule_6_1_06_bad_signature_closes_chain_lane() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let mut s = chain_sub(&st, &p, &mut c, 1);
    s.authorizations[0].sig[0] ^= 1;
    assert_eq!(run(&mut st, s), Outcome::Rejected(Reject::BadSignature));
    assert_eq!(status(&st, &c.delegation_id), LaneStatus::Closed);
    assert_eq!(st.lanes[&c.delegation_id].state.uses, 0);
}

#[test]
fn rule_6_1_06_bad_signature_does_not_close_static_lane() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let sl = static_lane(&mut st, &p, 5);
    let command = cmd(&p);
    let mut a = sl.authorize(&st.domain, &sid(1), 500, &command);
    a.sig[0] ^= 1;
    let s = new_submission(st.domain, sid(1), 500, command, vec![a]);
    assert_eq!(run(&mut st, s), Outcome::Rejected(Reject::BadSignature));
    assert_eq!(status(&st, &sl.delegation_id), LaneStatus::Open);
    assert!(st.lanes[&sl.delegation_id].seen.is_empty());
}

#[test]
fn rule_6_1_07_link_consumed_and_commitment_advances() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let s = chain_sub(&st, &p, &mut c, 1);
    let next = s.authorizations[0].c_next;
    assert_eq!(run(&mut st, s), Outcome::Accepted);
    let l = &st.lanes[&c.delegation_id].state;
    assert_eq!(l.uses, 1);
    assert_eq!(l.open_commit, next);
}

#[test]
fn structural_failure_changes_nothing() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let q = register(&mut st, 2);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let command = cmd(&p);
    let a = c.authorize(&st.domain, &sid(1), 500, &command);
    let mut bad = a.clone();
    bad.party = q.id;
    let s = new_submission(st.domain, sid(1), 500, command, vec![a, bad]);
    let before = st.clone();
    assert_eq!(
        run(&mut st, s),
        Outcome::Rejected(Reject::UnknownDelegation)
    );
    assert_eq!(st, before);
}

#[test]
fn first_failure_code_wins_and_other_links_stay_consumed() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let q = register(&mut st, 2);
    let mut cp = chain_lane(&mut st, &p, AlgId::P256, 3);
    let mut cq = chain_lane(&mut st, &q, AlgId::Ed25519, 4);
    let command = cmd(&p);
    let ap = cp.authorize(&st.domain, &sid(1), 500, &command);
    let mut aq = cq.authorize(&st.domain, &sid(1), 500, &command);
    aq.sig[0] ^= 1;
    let s = new_submission(st.domain, sid(1), 500, command, vec![ap, aq]);
    assert_eq!(run(&mut st, s), Outcome::Rejected(Reject::BadSignature));
    assert_eq!(st.lanes[&cp.delegation_id].state.uses, 1);
    assert_eq!(status(&st, &cq.delegation_id), LaneStatus::Closed);
}

#[test]
fn authorization_count_limits_are_malformed() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let command = cmd(&p);
    let a = c.authorize(&st.domain, &sid(1), 500, &command);
    let none = new_submission(st.domain, sid(1), 500, command.clone(), vec![]);
    assert_eq!(run(&mut st, none), Outcome::Rejected(Reject::Malformed));
    let n = st.rules.max_authorizations as usize + 1;
    let many = new_submission(st.domain, sid(1), 500, command, vec![a; n]);
    assert_eq!(run(&mut st, many), Outcome::Rejected(Reject::Malformed));
}

#[test]
fn authorization_count_at_the_limit_is_not_malformed() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut c = chain_lane(&mut st, &p, AlgId::P256, 3);
    let command = cmd(&p);
    let a = c.authorize(&st.domain, &sid(1), 500, &command);
    // Exactly the limit passes the count check; it is then rejected for repeating a
    // party, not for its size.
    let n = st.rules.max_authorizations as usize;
    let at_limit = new_submission(st.domain, sid(1), 500, command, vec![a; n]);
    assert_eq!(
        run(&mut st, at_limit),
        Outcome::Rejected(Reject::DuplicateParty)
    );
}

#[test]
fn chain_of_ten_submissions_accepts_in_order() {
    for alg in [AlgId::P256, AlgId::Ed25519] {
        let mut st = new_state();
        let p = register(&mut st, 1);
        let mut c = chain_lane(&mut st, &p, alg, 3);
        for n in 1..=10u8 {
            let s = chain_sub(&st, &p, &mut c, n);
            assert_eq!(run(&mut st, s), Outcome::Accepted);
        }
        assert_eq!(st.lanes[&c.delegation_id].state.uses, 10);
    }
}

#[test]
fn static_lane_accepts_repeated_use_with_fresh_submission_ids() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let sl = static_lane(&mut st, &p, 5);
    for n in 1..=5u8 {
        let command = cmd(&p);
        let a = sl.authorize(&st.domain, &sid(n), 500, &command);
        let s = new_submission(st.domain, sid(n), 500, command, vec![a]);
        assert_eq!(run(&mut st, s), Outcome::Accepted);
    }
    assert_eq!(st.lanes[&sl.delegation_id].state.uses, 5);
}
