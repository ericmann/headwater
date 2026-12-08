// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_contracts::proposal::{Action, MemberArg, PROPOSAL, ProposalArgs, RenewArg};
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

const TREASURY_PARTY: u8 = 9;
const RECIPIENT: u8 = 7;
const EXPIRES: u64 = 100;

fn p(n: u8) -> PartyId {
    PartyId([n; 32])
}

fn auth(ids: &[u8]) -> BTreeSet<PartyId> {
    ids.iter().map(|n| p(*n)).collect()
}

fn registry() -> Registry {
    let mut r = Registry::builtin();
    r.register(&PROPOSAL);
    r
}

fn proposal_args(approvals: &[u8]) -> ProposalArgs {
    ProposalArgs {
        treasury: ContractId([5; 32]),
        treasury_party: p(TREASURY_PARTY),
        members: vec![p(1), p(2), p(3)],
        threshold: 2,
        proposer: p(1),
        action: Action::IssueIou {
            owner: p(RECIPIENT),
            amount: 50,
        },
        expires_at: EXPIRES,
        approvals: approvals.iter().map(|n| p(*n)).collect(),
    }
}

fn store_with(approvals: &[u8]) -> (Store, ContractId) {
    let args = proposal_args(approvals).to_bytes();
    let id = ContractId([8; 32]);
    let c = Contract {
        id,
        template: "Proposal".into(),
        signatories: auth(&[TREASURY_PARTY, 1, 2, 3]),
        observers: BTreeSet::new(),
        args,
        created_at: 1,
    };
    (BTreeMap::from([(id, c)]), id)
}

fn exercise(id: ContractId, choice: &str, member: u8) -> Command {
    Command::Exercise {
        contract_id: id,
        choice: choice.into(),
        args: MemberArg { member: p(member) }.to_bytes(),
    }
}

fn run(store: &Store, time: u64, cmd: &Command, authority: &[u8]) -> Result<Effects, Reject> {
    interpret(
        &registry(),
        store,
        &TestHash,
        &SubmissionId([3; 16]),
        time,
        cmd,
        &auth(authority),
    )
}

#[test]
fn approve_adds_member_and_recreates_proposal() {
    let (store, id) = store_with(&[1]);
    let fx = run(&store, 10, &exercise(id, "Approve", 2), &[2]).unwrap();
    assert_eq!(fx.archived, vec![id]);
    assert_eq!(fx.created.len(), 1);
    let new = &fx.created[0];
    assert_eq!(new.template, "Proposal");
    assert_eq!(new.args, proposal_args(&[1, 2]).to_bytes());
    assert_eq!(new.signatories, auth(&[TREASURY_PARTY, 1, 2, 3]));
    assert!(new.observers.is_empty());
}

#[test]
fn approve_twice_by_same_member_fails() {
    let (store, id) = store_with(&[2]);
    assert_eq!(
        run(&store, 10, &exercise(id, "Approve", 2), &[2]).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
}

#[test]
fn approve_by_non_member_fails() {
    let (store, id) = store_with(&[]);
    assert_eq!(
        run(&store, 10, &exercise(id, "Approve", 4), &[4]).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
}

#[test]
fn approve_requires_that_members_authority() {
    let (store, id) = store_with(&[]);
    assert_eq!(
        run(&store, 10, &exercise(id, "Approve", 2), &[1]).map(|_| ()),
        Err(Reject::Authorization)
    );
}

#[test]
fn execute_below_threshold_fails() {
    let (store, id) = store_with(&[1]);
    assert_eq!(
        run(&store, 10, &exercise(id, "Execute", 1), &[1]).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
}

#[test]
fn execute_at_threshold_issues_iou_from_treasury_party() {
    let (store, id) = store_with(&[1, 2]);
    let fx = run(&store, 10, &exercise(id, "Execute", 3), &[3]).unwrap();
    assert_eq!(fx.created.len(), 1);
    let iou = &fx.created[0];
    assert_eq!(iou.template, "Iou");
    assert_eq!(
        iou.args,
        IouArgs {
            issuer: p(TREASURY_PARTY),
            owner: p(RECIPIENT),
            amount: 50
        }
        .to_bytes()
    );
    assert_eq!(iou.signatories, auth(&[TREASURY_PARTY]));
    assert_eq!(iou.observers, auth(&[RECIPIENT]));
}

#[test]
fn execute_at_or_after_expiry_fails() {
    let (store, id) = store_with(&[1, 2]);
    for t in [EXPIRES, EXPIRES + 1] {
        assert_eq!(
            run(&store, t, &exercise(id, "Execute", 1), &[1]).map(|_| ()),
            Err(Reject::ChoiceFailed)
        );
    }
    assert!(run(&store, EXPIRES - 1, &exercise(id, "Execute", 1), &[1]).is_ok());
}

#[test]
fn approve_after_expiry_is_still_accepted() {
    let (store, id) = store_with(&[1]);
    assert!(run(&store, EXPIRES + 50, &exercise(id, "Approve", 2), &[2]).is_ok());
}

#[test]
fn expire_before_expiry_fails() {
    let (store, id) = store_with(&[1]);
    assert_eq!(
        run(&store, EXPIRES - 1, &exercise(id, "Expire", 1), &[1]).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
}

#[test]
fn expire_at_expiry_archives_and_creates_nothing() {
    let (store, id) = store_with(&[1]);
    let fx = run(&store, EXPIRES, &exercise(id, "Expire", 1), &[1]).unwrap();
    assert_eq!(fx.archived, vec![id]);
    assert!(fx.created.is_empty());
    let (store, id) = store_with(&[1, 2]);
    assert!(run(&store, EXPIRES + 5, &exercise(id, "Expire", 2), &[2]).is_ok());
    assert_eq!(
        run(&store, EXPIRES, &exercise(id, "Expire", 4), &[4]).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
}

#[test]
fn issued_iou_needs_no_treasury_party_authorization_in_the_submission() {
    let (store, id) = store_with(&[1, 2]);
    // The submission carries only the executing member's authority.
    let fx = run(&store, 10, &exercise(id, "Execute", 2), &[2]).unwrap();
    assert_eq!(fx.created[0].signatories, auth(&[TREASURY_PARTY]));
}

#[test]
fn execute_archives_the_proposal() {
    let (store, id) = store_with(&[1, 2]);
    let fx = run(&store, 10, &exercise(id, "Execute", 1), &[1]).unwrap();
    assert_eq!(fx.archived, vec![id]);
}

fn renew(id: ContractId, member: u8, expires_at: u64) -> Command {
    Command::Exercise {
        contract_id: id,
        choice: "Renew".into(),
        args: RenewArg {
            member: p(member),
            expires_at,
        }
        .to_bytes(),
    }
}

#[test]
fn rule_10_renew_requires_the_proposal_to_have_lapsed() {
    let (store, id) = store_with(&[1]);
    assert_eq!(
        run(&store, EXPIRES - 1, &renew(id, 1, EXPIRES + 100), &[1]).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
    assert!(run(&store, EXPIRES, &renew(id, 1, EXPIRES + 100), &[1]).is_ok());
}

#[test]
fn rule_10_renew_requires_a_later_expiry() {
    let (store, id) = store_with(&[1]);
    let now = EXPIRES + 5;
    for not_later in [EXPIRES, now - 1, now] {
        assert_eq!(
            run(&store, now, &renew(id, 1, not_later), &[1]).map(|_| ()),
            Err(Reject::ChoiceFailed),
            "{not_later}"
        );
    }
    assert!(run(&store, now, &renew(id, 1, now + 1), &[1]).is_ok());
}

#[test]
fn renew_recreates_with_empty_approvals_and_the_new_expiry() {
    let (store, id) = store_with(&[1, 2]);
    let fx = run(&store, EXPIRES, &renew(id, 3, EXPIRES + 100), &[3]).unwrap();
    assert_eq!(fx.archived, vec![id]);
    assert_eq!(fx.created.len(), 1);
    let mut want = proposal_args(&[]);
    want.expires_at = EXPIRES + 100;
    assert_eq!(fx.created[0].args, want.to_bytes());
    assert_eq!(fx.created[0].template, "Proposal");
    assert_eq!(fx.created[0].signatories, auth(&[TREASURY_PARTY, 1, 2, 3]));
}

#[test]
fn renew_by_a_non_member_fails() {
    let (store, id) = store_with(&[1]);
    assert_eq!(
        run(&store, EXPIRES, &renew(id, 4, EXPIRES + 100), &[4]).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
    // And a member's renew needs that member's own authority.
    assert_eq!(
        run(&store, EXPIRES, &renew(id, 2, EXPIRES + 100), &[1]).map(|_| ()),
        Err(Reject::Authorization)
    );
}

#[test]
fn approvals_before_a_renew_no_longer_count() {
    let (store, id) = store_with(&[1, 2]);
    let fx = run(&store, EXPIRES, &renew(id, 1, EXPIRES + 100), &[1]).unwrap();
    let renewed = fx.created[0].clone();
    let new_id = renewed.id;
    let store: Store = BTreeMap::from([(new_id, renewed)]);
    assert_eq!(
        run(&store, EXPIRES + 1, &exercise(new_id, "Execute", 1), &[1]).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
    // The same members may approve again.
    assert!(run(&store, EXPIRES + 1, &exercise(new_id, "Approve", 1), &[1]).is_ok());
}
