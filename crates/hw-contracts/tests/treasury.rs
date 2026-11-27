// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_contracts::proposal::{Action, MemberArg, PROPOSAL, ProposalArgs};
use hw_contracts::treasury::{ProposeArgs, TREASURY, TreasuryArgs};
use hw_contracts::{Effects, Registry, interpret};
use hw_types::contract::Contract;
use hw_types::hash::HashFn;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::Command;
use hw_types::reject::Reject;
use std::collections::{BTreeMap, BTreeSet};

struct TestHash;

impl HashFn for TestHash {
    fn h(&self, tag: &str, data: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        for (i, b) in tag.bytes().chain(data.iter().copied()).enumerate() {
            out[i % 32] = out[i % 32]
                .wrapping_mul(31)
                .wrapping_add(b)
                .wrapping_add(i as u8);
        }
        out
    }
}

type Store = BTreeMap<ContractId, Contract>;

const TP: u8 = 9;

fn p(n: u8) -> PartyId {
    PartyId([n; 32])
}

fn auth(ids: &[u8]) -> BTreeSet<PartyId> {
    ids.iter().map(|n| p(*n)).collect()
}

fn registry() -> Registry {
    let mut r = Registry::builtin();
    r.register(&TREASURY);
    r.register(&PROPOSAL);
    r
}

fn targs(members: &[u8], threshold: u32) -> TreasuryArgs {
    TreasuryArgs {
        treasury_party: p(TP),
        members: members.iter().map(|n| p(*n)).collect(),
        threshold,
        label: "ops".into(),
    }
}

fn create(args: &TreasuryArgs) -> Command {
    Command::Create {
        template: "Treasury".into(),
        args: args.to_bytes(),
    }
}

fn run(store: &Store, sid: u8, cmd: &Command, authority: &[u8]) -> Result<Effects, Reject> {
    interpret(
        &registry(),
        store,
        &TestHash,
        &SubmissionId([sid; 16]),
        10,
        cmd,
        &auth(authority),
    )
}

fn apply(store: &mut Store, fx: &Effects) {
    for id in &fx.archived {
        store.remove(id);
    }
    for c in &fx.created {
        store.insert(c.id, c.clone());
    }
}

fn store_with_treasury() -> (Store, ContractId) {
    let fx = run(
        &Store::new(),
        1,
        &create(&targs(&[1, 2, 3], 2)),
        &[TP, 1, 2, 3],
    )
    .unwrap();
    let id = fx.created[0].id;
    let mut s = Store::new();
    apply(&mut s, &fx);
    (s, id)
}

fn propose(id: ContractId, member: u8) -> Command {
    Command::Exercise {
        contract_id: id,
        choice: "Propose".into(),
        args: ProposeArgs {
            member: p(member),
            action: Action::IssueIou {
                owner: p(7),
                amount: 50,
            },
            expires_at: 100,
        }
        .to_bytes(),
    }
}

fn member_choice(id: ContractId, choice: &str, member: u8) -> Command {
    Command::Exercise {
        contract_id: id,
        choice: choice.into(),
        args: MemberArg { member: p(member) }.to_bytes(),
    }
}

#[test]
fn create_requires_treasury_party_and_every_member() {
    let fx = run(
        &Store::new(),
        1,
        &create(&targs(&[1, 2, 3], 2)),
        &[TP, 1, 2, 3],
    )
    .unwrap();
    let c = &fx.created[0];
    assert_eq!(c.template, "Treasury");
    assert_eq!(c.signatories, auth(&[TP, 1, 2, 3]));
    assert!(c.observers.is_empty());
    assert_eq!(
        run(&Store::new(), 1, &create(&targs(&[1, 2, 3], 2)), &[1, 2, 3]).map(|_| ()),
        Err(Reject::Authorization)
    );
}

#[test]
fn create_missing_one_member_is_authorization_failure() {
    assert_eq!(
        run(
            &Store::new(),
            1,
            &create(&targs(&[1, 2, 3], 2)),
            &[TP, 1, 2]
        )
        .map(|_| ()),
        Err(Reject::Authorization)
    );
}

#[test]
fn threshold_zero_or_above_member_count_is_bad_args() {
    for t in [0, 4, u32::MAX] {
        assert_eq!(
            run(
                &Store::new(),
                1,
                &create(&targs(&[1, 2, 3], t)),
                &[TP, 1, 2, 3]
            )
            .map(|_| ()),
            Err(Reject::BadArgs)
        );
    }
    assert!(
        run(
            &Store::new(),
            1,
            &create(&targs(&[1, 2, 3], 3)),
            &[TP, 1, 2, 3]
        )
        .is_ok()
    );
    assert!(
        run(
            &Store::new(),
            1,
            &create(&targs(&[1, 2, 3], 1)),
            &[TP, 1, 2, 3]
        )
        .is_ok()
    );
}

#[test]
fn duplicate_member_is_bad_args() {
    assert_eq!(
        run(
            &Store::new(),
            1,
            &create(&targs(&[1, 2, 2], 2)),
            &[TP, 1, 2]
        )
        .map(|_| ()),
        Err(Reject::BadArgs)
    );
}

#[test]
fn member_proposes_and_proposal_has_all_signatories() {
    let (store, id) = store_with_treasury();
    let fx = run(&store, 2, &propose(id, 2), &[2]).unwrap();
    assert_eq!(fx.created.len(), 1);
    let pr = &fx.created[0];
    assert_eq!(pr.template, "Proposal");
    assert_eq!(pr.signatories, auth(&[TP, 1, 2, 3]));
    assert!(pr.observers.is_empty());
    assert_eq!(
        pr.args,
        ProposalArgs {
            treasury: id,
            treasury_party: p(TP),
            members: vec![p(1), p(2), p(3)],
            threshold: 2,
            proposer: p(2),
            action: Action::IssueIou {
                owner: p(7),
                amount: 50
            },
            expires_at: 100,
            approvals: vec![],
        }
        .to_bytes()
    );
}

#[test]
fn non_member_cannot_propose() {
    let (store, id) = store_with_treasury();
    assert_eq!(
        run(&store, 2, &propose(id, 4), &[4]).map(|_| ()),
        Err(Reject::Authorization)
    );
    assert_eq!(
        run(&store, 2, &propose(id, 4), &[1, 2, 3]).map(|_| ()),
        Err(Reject::Authorization)
    );
}

#[test]
fn propose_leaves_treasury_active() {
    let (store, id) = store_with_treasury();
    let fx = run(&store, 2, &propose(id, 1), &[1]).unwrap();
    assert!(fx.archived.is_empty());
}

#[test]
fn full_flow_propose_approve_approve_execute_issues_iou() {
    let (mut store, tid) = store_with_treasury();
    let fx = run(&store, 2, &propose(tid, 1), &[1]).unwrap();
    apply(&mut store, &fx);
    let mut pid = fx.created[0].id;
    for (sid, m) in [(3u8, 1u8), (4, 2)] {
        let fx = run(&store, sid, &member_choice(pid, "Approve", m), &[m]).unwrap();
        apply(&mut store, &fx);
        pid = fx.created[0].id;
    }
    let fx = run(&store, 5, &member_choice(pid, "Execute", 3), &[3]).unwrap();
    assert_eq!(fx.created.len(), 1);
    assert_eq!(fx.created[0].template, "Iou");
    assert_eq!(
        fx.created[0].args,
        IouArgs {
            issuer: p(TP),
            owner: p(7),
            amount: 50
        }
        .to_bytes()
    );
    apply(&mut store, &fx);
    assert!(store.contains_key(&tid));
}
