// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::root_scheme;
use hw_crypto::traits::{Attestor, KeyPair, RootScheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_registration,
    new_submission, party_of,
};
use hw_ledger::hashes::contract_id;
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply, build_batch, state_digest, verify_and_replay};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{ContractId, DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Scope};
use hw_types::reject::{Outcome, Reject};

const T: u64 = 100;

struct Actor {
    id: PartyId,
    keys: KeyPair,
    scheme: &'static dyn RootScheme,
    signers: Vec<ChainSigner>,
}

fn new_state() -> State {
    let g = Genesis {
        domain_label: "interp".into(),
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

fn register(st: &mut State, seed: u8) -> Actor {
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let keys = scheme.keygen(&vec![seed; scheme.seed_len()]).unwrap();
    let reg = new_registration(scheme, &keys, "x");
    assert_eq!(
        apply(st, 1, &Envelope::PartyRegistration(reg)),
        Outcome::Accepted
    );
    Actor {
        id: party_of(scheme, &keys),
        keys,
        scheme,
        signers: Vec::new(),
    }
}

/// Add a lane to `a` and return its index in `a.signers`.
fn lane(st: &mut State, a: &mut Actor, scope: Scope) -> usize {
    let n = a.signers.len() as u8;
    let seed = [a.id.0[0].wrapping_add(n).wrapping_add(50); 32];
    let alg = AlgId::Ed25519;
    let d = new_delegation(
        a.scheme,
        &a.keys,
        DelegationParams {
            party: a.id,
            domain: st.domain,
            kind: DelegationKind::Chain {
                alg: alg.to_u8(),
                c1: first_commitment(alg, &seed),
            },
            scope,
            not_before: 0,
            not_after: 1_000_000,
            max_uses: 1000,
            supersedes: None,
            nonce: [n; 16],
        },
    );
    let id: DelegationId = id_of(&d);
    assert_eq!(apply(st, 2, &Envelope::Delegation(d)), Outcome::Accepted);
    a.signers.push(ChainSigner::new(alg, seed, a.id, id));
    a.signers.len() - 1
}

fn open_scope() -> Scope {
    Scope {
        templates: vec![],
        max_amount: None,
    }
}

fn iou(issuer: &Actor, owner: &Actor, amount: u64) -> Vec<u8> {
    IouArgs {
        issuer: issuer.id,
        owner: owner.id,
        amount,
    }
    .to_bytes()
}

fn create(args: Vec<u8>) -> Command {
    Command::Create {
        template: "Iou".into(),
        args,
    }
}

fn transfer(id: ContractId, to: &Actor) -> Command {
    Command::Exercise {
        contract_id: id,
        choice: "Transfer".into(),
        args: TransferArgs { new_owner: to.id }.to_bytes(),
    }
}

fn submission(st: &State, tag: u8, cmd: Command, who: &mut [(&mut Actor, usize)]) -> Envelope {
    let sid = SubmissionId([tag; 16]);
    let auths = who
        .iter_mut()
        .map(|(a, i)| a.signers[*i].authorize(&st.domain, &sid, 900_000, &cmd))
        .collect();
    Envelope::Submission(new_submission(st.domain, sid, 900_000, cmd, auths))
}

fn run(st: &mut State, tag: u8, cmd: Command, who: &mut [(&mut Actor, usize)]) -> Outcome {
    let env = submission(st, tag, cmd, who);
    apply(st, T, &env)
}

/// A creates `Iou { A, B, 100 }` on lane 0; returns its id.
fn world() -> (State, Actor, Actor, ContractId) {
    let mut st = new_state();
    let mut a = register(&mut st, 1);
    let mut b = register(&mut st, 2);
    lane(&mut st, &mut a, open_scope());
    lane(&mut st, &mut b, open_scope());
    let cmd = create(iou(&a, &b, 100));
    assert_eq!(run(&mut st, 1, cmd, &mut [(&mut a, 0)]), Outcome::Accepted);
    let id = *st.contracts.keys().next().unwrap();
    (st, a, b, id)
}

#[test]
fn rule_6_1_12_amount_above_scope_max() {
    let mut st = new_state();
    let mut a = register(&mut st, 1);
    let b = register(&mut st, 2);
    let l = lane(
        &mut st,
        &mut a,
        Scope {
            templates: vec!["Iou".into()],
            max_amount: Some(50),
        },
    );
    let over = create(iou(&a, &b, 51));
    assert_eq!(
        run(&mut st, 1, over, &mut [(&mut a, l)]),
        Outcome::Rejected(Reject::OutOfScope)
    );
    assert!(st.contracts.is_empty());
    let at = create(iou(&a, &b, 50));
    assert_eq!(run(&mut st, 2, at, &mut [(&mut a, l)]), Outcome::Accepted);
}

#[test]
fn rule_6_1_12_exercise_uses_target_contract_template_and_amount() {
    let (mut st, a, mut b, id) = world();
    drop(a);
    // The lane allows Iou but only up to 99; the contract holds 100.
    let capped = lane(
        &mut st,
        &mut b,
        Scope {
            templates: vec!["Iou".into()],
            max_amount: Some(99),
        },
    );
    let c = register(&mut st, 3);
    assert_eq!(
        run(&mut st, 2, transfer(id, &c), &mut [(&mut b, capped)]),
        Outcome::Rejected(Reject::OutOfScope)
    );
    // The lane allows only another template; the target contract is an Iou.
    let other = lane(
        &mut st,
        &mut b,
        Scope {
            templates: vec!["Other".into()],
            max_amount: None,
        },
    );
    assert_eq!(
        run(&mut st, 3, transfer(id, &c), &mut [(&mut b, other)]),
        Outcome::Rejected(Reject::OutOfScope)
    );
    // An unrestricted lane works.
    assert_eq!(
        run(&mut st, 4, transfer(id, &c), &mut [(&mut b, 0)]),
        Outcome::Accepted
    );
}

#[test]
fn interpretation_failure_keeps_links_consumed_and_store_unchanged() {
    let (mut st, mut a, mut b, id) = world();
    let c = register(&mut st, 3);
    let bad_cmds: Vec<(Command, Reject, bool)> = vec![
        // (command, expected code, issued by B rather than A)
        (transfer(id, &c), Reject::Authorization, false),
        (
            Command::Exercise {
                contract_id: ContractId([7; 32]),
                choice: "Transfer".into(),
                args: TransferArgs { new_owner: c.id }.to_bytes(),
            },
            Reject::ContractNotActive,
            true,
        ),
        (
            Command::Create {
                template: "Nope".into(),
                args: vec![],
            },
            Reject::UnknownTemplate,
            true,
        ),
        (
            Command::Exercise {
                contract_id: id,
                choice: "Dance".into(),
                args: vec![],
            },
            Reject::UnknownChoice,
            true,
        ),
        (create(vec![1, 2, 3]), Reject::BadArgs, true),
    ];
    for (i, (cmd, code, by_b)) in bad_cmds.into_iter().enumerate() {
        let before = st.contracts.clone();
        let who = if by_b { &mut b } else { &mut a };
        let lane_id = who.signers[0].delegation_id;
        let uses_before = st.lanes[&lane_id].state.uses;
        let out = run(&mut st, 10 + i as u8, cmd, &mut [(who, 0)]);
        assert_eq!(out, Outcome::Rejected(code), "case {i}");
        assert_eq!(st.contracts, before, "case {i}");
        assert_eq!(st.lanes[&lane_id].state.uses, uses_before + 1, "case {i}");
    }
}

#[test]
fn accepted_create_changes_state_digest() {
    let (mut st, mut a, b, _) = world();
    let before = state_digest(&st);
    let cmd = create(iou(&a, &b, 7));
    assert_eq!(run(&mut st, 5, cmd, &mut [(&mut a, 0)]), Outcome::Accepted);
    assert_ne!(state_digest(&st), before);
}

#[test]
fn ledger_contract_id_matches_interpreter() {
    let (st, _, _, id) = world();
    assert_eq!(id, contract_id(&SubmissionId([1; 16]), 0));
    assert_eq!(st.contracts[&id].created_at, T);
}

#[test]
fn replicas_agree_after_creates_and_transfers() {
    let mut ordering = new_state();
    let mut replica = new_state();
    let attestor = MlDsa65Attestor::from_seed(&[9; 32]);

    // Registrations and lanes are built against a scratch state so the batch can order them.
    let mut scratch = new_state();
    let mut a = register(&mut scratch, 1);
    let mut b = register(&mut scratch, 2);
    let mut c = register(&mut scratch, 3);
    let mut envs: Vec<(u64, Envelope)> = Vec::new();
    for (n, who) in [&a, &b, &c].iter().enumerate() {
        let reg = new_registration(who.scheme, &who.keys, "x");
        envs.push((10 + n as u64, Envelope::PartyRegistration(reg)));
    }
    let _ = (
        lane(&mut scratch, &mut a, open_scope()),
        lane(&mut scratch, &mut b, open_scope()),
        lane(&mut scratch, &mut c, open_scope()),
    );
    // Recreate the delegations as envelopes: same seeds and nonces give the same records.
    for who in [&a, &b, &c] {
        let sg = &who.signers[0];
        let d = new_delegation(
            who.scheme,
            &who.keys,
            DelegationParams {
                party: who.id,
                domain: ordering.domain,
                kind: DelegationKind::Chain {
                    alg: sg.alg.to_u8(),
                    c1: first_commitment(sg.alg, &sg.seed),
                },
                scope: open_scope(),
                not_before: 0,
                not_after: 1_000_000,
                max_uses: 1000,
                supersedes: None,
                nonce: [0; 16],
            },
        );
        envs.push((20 + envs.len() as u64, Envelope::Delegation(d)));
    }
    let first = build_batch(&mut ordering, None, envs, &attestor);
    assert!(first.entries.iter().all(|e| e.outcome == 0));

    // Creates and transfers, sequenced in one batch.
    let sid_state = ordering.clone();
    let cmd1 = create(iou(&a, &b, 100));
    let e1 = submission(&sid_state, 1, cmd1, &mut [(&mut a, 0)]);
    let cid = contract_id(&SubmissionId([1; 16]), 0);
    let e2 = submission(&sid_state, 2, transfer(cid, &c), &mut [(&mut b, 0)]);
    let second = build_batch(
        &mut ordering,
        Some(&first.header),
        vec![(100, e1), (101, e2)],
        &attestor,
    );
    assert!(
        second.entries.iter().all(|e| e.outcome == 0),
        "{:?}",
        second.entries.iter().map(|e| e.outcome).collect::<Vec<_>>()
    );
    assert_eq!(ordering.contracts.len(), 1);

    let pk = attestor.public_key();
    verify_and_replay(&mut replica, None, &first, &pk).unwrap();
    verify_and_replay(&mut replica, Some(&first.header), &second, &pk).unwrap();
    assert_eq!(state_digest(&replica), state_digest(&ordering));
    assert_eq!(replica, ordering);
}
