// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_crypto::traits::{KeyPair, RootScheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, StaticSigner, first_commitment, id_of, new_delegation,
    new_registration, new_submission, party_of,
};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply, state_digest};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Scope};
use hw_types::reject::{Outcome, Reject};

const EFFECTIVE: u64 = 1000;

struct Party {
    scheme: &'static dyn RootScheme,
    keys: KeyPair,
    id: PartyId,
}

/// Both classical algorithms of the version-1 domain retire at `t`: a quantum day.
fn set_day(st: &mut State, t: u64) {
    for alg in hw_types::alg::V1_CHAIN_ALGS {
        st.retirement.insert(alg, t);
    }
}

fn new_state() -> State {
    let g = Genesis {
        domain_label: "test".into(),
        ordering_alg: 5,
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    };
    genesis_state(&g, &Config::default())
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

fn delegation(st: &State, p: &Party, kind: DelegationKind, nonce: u8) -> Envelope {
    Envelope::Delegation(new_delegation(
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
            not_after: u64::MAX,
            max_uses: 100,
            supersedes: None,
            nonce: [nonce; 16],
        },
    ))
}

fn delegate_id(env: &Envelope) -> DelegationId {
    match env {
        Envelope::Delegation(d) => id_of(d),
        _ => unreachable!(),
    }
}

fn chain_lane(st: &mut State, p: &Party, alg: AlgId, seed: u8) -> ChainSigner {
    let env = delegation(
        st,
        p,
        DelegationKind::Chain {
            alg: alg.to_u8(),
            c1: first_commitment(alg, &[seed; 32]),
        },
        seed,
    );
    let id = delegate_id(&env);
    assert_eq!(apply(st, 2, &env), Outcome::Accepted);
    ChainSigner::new(alg, [seed; 32], p.id, id)
}

fn static_keys(alg: AlgId, seed: u8) -> KeyPair {
    let sc = lane_scheme(alg).unwrap();
    let mut cand = [seed; 32];
    loop {
        if let Some(k) = sc.keypair_from_bytes(&cand) {
            return k;
        }
        cand[0] = cand[0].wrapping_add(1);
    }
}

fn static_env(st: &State, p: &Party, alg: AlgId, seed: u8) -> (Envelope, StaticSigner) {
    let keys = static_keys(alg, seed);
    let env = delegation(
        st,
        p,
        DelegationKind::Static {
            alg: alg.to_u8(),
            pk: keys.pk.clone(),
        },
        seed,
    );
    let signer = StaticSigner {
        alg,
        keys,
        party: p.id,
        delegation_id: delegate_id(&env),
    };
    (env, signer)
}

fn create_cmd(p: &Party, amount: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: p.id,
            owner: p.id,
            amount,
        }
        .to_bytes(),
    }
}

fn chain_submit(st: &mut State, t: u64, p: &Party, signer: &mut ChainSigner, n: u8) -> Outcome {
    let sid = SubmissionId([n; 16]);
    let cmd = create_cmd(p, u64::from(n));
    let auth = signer.authorize(&st.domain, &sid, u64::MAX, &cmd);
    let s = new_submission(st.domain, sid, u64::MAX, cmd, vec![auth]);
    apply(st, t, &Envelope::Submission(s))
}

fn static_submit(st: &mut State, t: u64, p: &Party, signer: &StaticSigner, n: u8) -> Outcome {
    let sid = SubmissionId([n; 16]);
    let cmd = create_cmd(p, u64::from(n));
    let auth = signer.authorize(&st.domain, &sid, u64::MAX, &cmd);
    let s = new_submission(st.domain, sid, u64::MAX, cmd, vec![auth]);
    apply(st, t, &Envelope::Submission(s))
}

fn quantum() -> Outcome {
    Outcome::Rejected(Reject::QuantumDay)
}

#[test]
fn rule_6_1_11_classical_lane_rejected_at_and_after_effective_time() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut lane = chain_lane(&mut st, &p, AlgId::P256, 5);
    set_day(&mut st, EFFECTIVE);
    assert_eq!(
        chain_submit(&mut st, EFFECTIVE, &p, &mut lane, 1),
        quantum()
    );
    assert_eq!(
        chain_submit(&mut st, EFFECTIVE + 500, &p, &mut lane, 2),
        quantum()
    );
}

#[test]
fn rule_6_1_11_classical_lane_accepted_one_microsecond_before() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut lane = chain_lane(&mut st, &p, AlgId::P256, 5);
    set_day(&mut st, EFFECTIVE);
    assert_eq!(
        chain_submit(&mut st, EFFECTIVE - 1, &p, &mut lane, 1),
        Outcome::Accepted
    );
}

#[test]
fn rule_6_1_11_static_post_quantum_lane_unaffected() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let (env, signer) = static_env(&st, &p, AlgId::MlDsa44, 6);
    assert_eq!(apply(&mut st, 2, &env), Outcome::Accepted);
    set_day(&mut st, EFFECTIVE);
    assert_eq!(
        static_submit(&mut st, EFFECTIVE + 10, &p, &signer, 1),
        Outcome::Accepted
    );
}

#[test]
fn rule_6_1_11_keeps_link_consumed() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut lane = chain_lane(&mut st, &p, AlgId::P256, 5);
    let before = st.lanes[&lane.delegation_id].state.clone();
    set_day(&mut st, EFFECTIVE);
    assert_eq!(
        chain_submit(&mut st, EFFECTIVE, &p, &mut lane, 1),
        quantum()
    );
    let after = &st.lanes[&lane.delegation_id].state;
    assert_eq!(after.uses, before.uses + 1);
    assert_ne!(after.open_commit, before.open_commit);
}

#[test]
fn rule_6_1_11_applies_to_ed25519_lanes() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut lane = chain_lane(&mut st, &p, AlgId::Ed25519, 7);
    set_day(&mut st, EFFECTIVE);
    assert_eq!(
        chain_submit(&mut st, EFFECTIVE - 1, &p, &mut lane, 1),
        Outcome::Accepted
    );
    assert_eq!(
        chain_submit(&mut st, EFFECTIVE, &p, &mut lane, 2),
        quantum()
    );
}

#[test]
fn rule_4_2_chain_delegation_rejected_after_quantum_day() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    set_day(&mut st, EFFECTIVE);
    let mk = |st: &State, n: u8| {
        delegation(
            st,
            &p,
            DelegationKind::Chain {
                alg: AlgId::P256.to_u8(),
                c1: first_commitment(AlgId::P256, &[n; 32]),
            },
            n,
        )
    };
    let early = mk(&st, 1);
    let at = mk(&st, 2);
    let late = mk(&st, 3);
    assert_eq!(apply(&mut st, EFFECTIVE - 1, &early), Outcome::Accepted);
    assert_eq!(apply(&mut st, EFFECTIVE, &at), quantum());
    assert_eq!(apply(&mut st, EFFECTIVE + 1, &late), quantum());
    // The ban is checked after the root signature: a bad signature is still reported as such.
    let mut bad = mk(&st, 4);
    if let Envelope::Delegation(d) = &mut bad {
        d.root_sig.clear();
    }
    assert_eq!(
        apply(&mut st, EFFECTIVE, &bad),
        Outcome::Rejected(Reject::BadRootSignature)
    );
}

#[test]
fn rule_4_2_static_delegation_accepted_after_quantum_day() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    set_day(&mut st, EFFECTIVE);
    let (env, _) = static_env(&st, &p, AlgId::MlDsa44, 8);
    assert_eq!(apply(&mut st, EFFECTIVE + 1, &env), Outcome::Accepted);
}

#[test]
fn contract_store_is_byte_identical_across_cutover() {
    let mut st = new_state();
    let p = register(&mut st, 1);
    let mut lane = chain_lane(&mut st, &p, AlgId::P256, 5);
    assert_eq!(
        chain_submit(&mut st, EFFECTIVE - 10, &p, &mut lane, 1),
        Outcome::Accepted
    );
    let store = |st: &State| -> Vec<Vec<u8>> { st.contracts.values().map(to_bytes).collect() };
    let (d0, s0) = (state_digest(&st), store(&st));
    set_day(&mut st, EFFECTIVE);
    assert_eq!(
        chain_submit(&mut st, EFFECTIVE, &p, &mut lane, 2),
        quantum()
    );
    let (env, _) = static_env(&st, &p, AlgId::MlDsa44, 9);
    assert_eq!(apply(&mut st, EFFECTIVE + 1, &env), Outcome::Accepted);
    assert_eq!(state_digest(&st), d0);
    assert_eq!(store(&st), s0);
}
