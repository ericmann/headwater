// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_contracts::proposal::{Action, MemberArg};
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_crypto::registry::root_scheme;
use hw_crypto::traits::KeyPair;
use hw_ledger::build::{
    DelegationParams, first_commitment, id_of, new_delegation, new_registration, new_revocation,
    party_of,
};
use hw_sim::{LaneKind, Model, ModelContract, contract_id};
use hw_types::alg::AlgId;
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{
    Authorization, Command, DelegationKind, Envelope, LaneStatus, QuantumDay, Scope, Submission,
};
use hw_types::reject::{Outcome, Reject};

const DOMAIN: DomainId = DomainId([7; 32]);

fn accepted() -> Outcome {
    Outcome::Accepted
}

fn rejected(r: Reject) -> Outcome {
    Outcome::Rejected(r)
}

struct Party {
    id: PartyId,
    keys: KeyPair,
}

fn scheme() -> &'static dyn hw_crypto::traits::RootScheme {
    root_scheme(AlgId::MlDsa65).unwrap()
}

fn party(seed: u8) -> Party {
    let s = scheme();
    let keys = s.keygen(&vec![seed; s.seed_len()]).unwrap();
    Party {
        id: party_of(s, &keys),
        keys,
    }
}

fn register(m: &mut Model, p: &Party, t: u64) {
    let reg = new_registration(scheme(), &p.keys, "p");
    m.observe(t, &Envelope::PartyRegistration(reg), accepted());
}

fn delegation(
    p: &Party,
    nonce: u8,
    supersedes: Option<DelegationId>,
) -> hw_types::records::Delegation {
    new_delegation(
        scheme(),
        &p.keys,
        DelegationParams {
            party: p.id,
            domain: DOMAIN,
            kind: DelegationKind::Chain {
                alg: AlgId::P256.to_u8(),
                c1: first_commitment(AlgId::P256, &[nonce; 32]),
            },
            scope: Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: 1_000_000,
            max_uses: 10,
            supersedes,
            nonce: [nonce; 16],
        },
    )
}

/// A chain lane that the model has accepted.
fn lane(m: &mut Model, p: &Party, nonce: u8, t: u64) -> DelegationId {
    let d = delegation(p, nonce, None);
    let id = id_of(&d);
    m.observe(t, &Envelope::Delegation(d), accepted());
    id
}

fn auth(p: &Party, lane: DelegationId, c_next: u8) -> Authorization {
    Authorization {
        party: p.id,
        delegation_id: lane,
        index: 1,
        pk: vec![1],
        c_next: [c_next; 32],
        sig: vec![2],
    }
}

fn submission(sid: u8, command: Command, auths: Vec<Authorization>) -> Envelope {
    Envelope::Submission(Submission {
        domain: DOMAIN,
        submission_id: SubmissionId([sid; 16]),
        max_sequencing_time: 1_000_000,
        command,
        authorizations: auths,
    })
}

fn iou_create(issuer: PartyId, owner: PartyId, amount: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer,
            owner,
            amount,
        }
        .to_bytes(),
    }
}

fn exercise(contract: ContractId, choice: &str, args: Vec<u8>) -> Command {
    Command::Exercise {
        contract_id: contract,
        choice: choice.into(),
        args,
    }
}

#[test]
fn accepted_delegation_opens_a_lane_and_supersedes() {
    let mut m = Model::new();
    let a = party(1);
    register(&mut m, &a, 10);
    assert!(m.is_registered(&a.id));

    // A rejected delegation adds nothing.
    let rejected_one = delegation(&a, 9, None);
    m.observe(
        11,
        &Envelope::Delegation(rejected_one),
        rejected(Reject::BadRootSignature),
    );
    assert!(m.lanes().is_empty());

    let first = delegation(&a, 1, None);
    let first_id = id_of(&first);
    let c1 = match &first.kind {
        DelegationKind::Chain { c1, .. } => *c1,
        DelegationKind::Static { .. } => unreachable!(),
    };
    m.observe(12, &Envelope::Delegation(first), accepted());
    let l = m.lane(&first_id).unwrap();
    assert_eq!(l.status, LaneStatus::Open);
    assert_eq!(l.uses, 0);
    assert_eq!(l.kind, LaneKind::Chain);
    assert_eq!(l.open_commit, Some(c1));
    assert_eq!(l.revoked_at, None);

    // A second one that supersedes the first revokes it at its own record time.
    let second = delegation(&a, 2, Some(first_id));
    let second_id = id_of(&second);
    m.observe(20, &Envelope::Delegation(second), accepted());
    assert_eq!(m.lane(&first_id).unwrap().status, LaneStatus::Revoked);
    assert_eq!(m.lane(&first_id).unwrap().revoked_at, Some(20));
    assert_eq!(m.lane(&second_id).unwrap().status, LaneStatus::Open);
    assert_eq!(m.lanes_of(&a.id).len(), 2);
}

#[test]
fn commitment_mismatch_leaves_the_lane_unchanged() {
    let mut m = Model::new();
    let a = party(1);
    register(&mut m, &a, 1);
    let l = lane(&mut m, &a, 1, 2);
    let before = m.lane(&l).unwrap().clone();
    for r in [
        Reject::WrongDomain,
        Reject::UnknownParty,
        Reject::UnknownDelegation,
        Reject::DuplicateParty,
        Reject::Replay,
        Reject::LaneClosed,
        Reject::Revoked,
        Reject::CommitmentMismatch,
    ] {
        m.observe(
            3,
            &submission(1, iou_create(a.id, a.id, 5), vec![auth(&a, l, 9)]),
            rejected(r),
        );
        assert_eq!(m.lane(&l), Some(&before), "{r:?} changed the lane");
    }
}

#[test]
fn rejection_after_the_link_step_still_consumes_the_link() {
    let mut m = Model::new();
    let a = party(1);
    register(&mut m, &a, 1);
    let l = lane(&mut m, &a, 1, 2);
    // Window and scope failures, an interpretation failure and an acceptance all spend it.
    let outcomes = [
        rejected(Reject::Expired),
        rejected(Reject::MaxUses),
        rejected(Reject::QuantumDay),
        rejected(Reject::Authorization),
        Outcome::Accepted,
    ];
    for (i, o) in outcomes.into_iter().enumerate() {
        let next = 10 + i as u8;
        m.observe(
            3 + i as u64,
            &submission(
                1 + i as u8,
                iou_create(a.id, a.id, 5),
                vec![auth(&a, l, next)],
            ),
            o,
        );
        let lane = m.lane(&l).unwrap();
        assert_eq!(lane.uses, i as u64 + 1, "after {o:?}");
        assert_eq!(lane.open_commit, Some([next; 32]), "after {o:?}");
        assert_eq!(lane.status, LaneStatus::Open);
    }
}

#[test]
fn bad_signature_closes_a_chain_lane() {
    let mut m = Model::new();
    let a = party(1);
    register(&mut m, &a, 1);
    let l = lane(&mut m, &a, 1, 2);
    m.observe(
        3,
        &submission(1, iou_create(a.id, a.id, 5), vec![auth(&a, l, 9)]),
        rejected(Reject::BadSignature),
    );
    let lane = m.lane(&l).unwrap();
    assert_eq!(lane.status, LaneStatus::Closed);
    // Rule 7 is never reached: the link is not consumed.
    assert_eq!(lane.uses, 0);
}

#[test]
fn revocation_revokes_from_its_record_time() {
    let mut m = Model::new();
    let a = party(1);
    register(&mut m, &a, 1);
    let l = lane(&mut m, &a, 1, 2);
    let rev = new_revocation(scheme(), &a.keys, a.id, l);
    // A rejected revocation changes nothing.
    m.observe(
        5,
        &Envelope::Revocation(rev.clone()),
        rejected(Reject::BadRootSignature),
    );
    assert_eq!(m.lane(&l).unwrap().status, LaneStatus::Open);
    m.observe(8, &Envelope::Revocation(rev), accepted());
    let lane = m.lane(&l).unwrap();
    assert_eq!(lane.status, LaneStatus::Revoked);
    assert_eq!(lane.revoked_at, Some(8));
}

#[test]
fn transfer_archives_and_recreates_under_a_new_id() {
    let mut m = Model::new();
    let (a, b, c) = (party(1), party(2), party(3));
    for p in [&a, &b, &c] {
        register(&mut m, p, 1);
    }
    let la = lane(&mut m, &a, 1, 2);
    let lb = lane(&mut m, &b, 2, 2);
    m.observe(
        3,
        &submission(1, iou_create(a.id, b.id, 100), vec![auth(&a, la, 5)]),
        accepted(),
    );
    let created = contract_id(&SubmissionId([1; 16]), 0);
    // The model's id is the ledger's id.
    assert_eq!(
        created,
        hw_ledger::hashes::contract_id(&SubmissionId([1; 16]), 0)
    );
    assert_eq!(m.ious_of(&b.id).len(), 1);
    assert_eq!(m.ious_of(&b.id)[0].id, created);

    let transfer = exercise(
        created,
        "Transfer",
        TransferArgs { new_owner: c.id }.to_bytes(),
    );
    m.observe(
        4,
        &submission(2, transfer, vec![auth(&b, lb, 6)]),
        accepted(),
    );
    assert!(m.contract(&created).is_none(), "the old Iou is archived");
    let moved = contract_id(&SubmissionId([2; 16]), 0);
    assert_ne!(moved, created);
    let iou = m.ious_of(&c.id);
    assert_eq!(iou.len(), 1);
    assert_eq!(
        (iou[0].id, iou[0].issuer, iou[0].amount),
        (moved, a.id, 100)
    );
    assert!(m.ious_of(&b.id).is_empty());
    // A transfer neither issues nor redeems.
    assert_eq!(m.supply(&a.id), 100);
}

#[test]
fn execute_issues_an_iou_from_the_treasury_party() {
    let mut m = Model::new();
    let (t, a, b, c) = (party(1), party(2), party(3), party(4));
    for p in [&t, &a, &b, &c] {
        register(&mut m, p, 1);
    }
    let lt = lane(&mut m, &t, 1, 2);
    let la = lane(&mut m, &a, 2, 2);
    let lb = lane(&mut m, &b, 3, 2);
    let lc = lane(&mut m, &c, 4, 2);

    let create = Command::Create {
        template: "Treasury".into(),
        args: TreasuryArgs {
            treasury_party: t.id,
            members: vec![a.id, b.id, c.id],
            threshold: 2,
            label: "ops".into(),
        }
        .to_bytes(),
    };
    m.observe(
        3,
        &submission(
            1,
            create,
            vec![
                auth(&t, lt, 5),
                auth(&a, la, 5),
                auth(&b, lb, 5),
                auth(&c, lc, 5),
            ],
        ),
        accepted(),
    );
    let treasury = contract_id(&SubmissionId([1; 16]), 0);
    assert_eq!(m.treasuries().len(), 1);
    // Four links were consumed by the one accepted submission.
    for l in [lt, la, lb, lc] {
        assert_eq!(m.lane(&l).unwrap().uses, 1);
    }

    let propose = exercise(
        treasury,
        "Propose",
        ProposeArgs {
            member: a.id,
            action: Action::IssueIou {
                owner: c.id,
                amount: 50,
            },
            expires_at: 1_000,
        }
        .to_bytes(),
    );
    m.observe(
        4,
        &submission(2, propose, vec![auth(&a, la, 6)]),
        accepted(),
    );
    assert_eq!(
        m.treasuries().len(),
        1,
        "Propose does not consume the Treasury"
    );
    let mut proposal = contract_id(&SubmissionId([2; 16]), 0);
    assert_eq!(m.proposals().len(), 1);

    for (n, (who, l)) in [(&a, la), (&b, lb)].into_iter().enumerate() {
        let approve = exercise(proposal, "Approve", MemberArg { member: who.id }.to_bytes());
        let sid = 3 + n as u8;
        m.observe(
            5 + n as u64,
            &submission(sid, approve, vec![auth(who, l, 7)]),
            accepted(),
        );
        assert!(
            m.contract(&proposal).is_none(),
            "Approve archives the proposal"
        );
        proposal = contract_id(&SubmissionId([sid; 16]), 0);
        match m.contract(&proposal) {
            Some(ModelContract::Proposal { approvals, .. }) => {
                assert_eq!(approvals.len(), n + 1)
            }
            other => panic!("{other:?}"),
        }
    }

    let execute = exercise(proposal, "Execute", MemberArg { member: b.id }.to_bytes());
    m.observe(
        10,
        &submission(9, execute, vec![auth(&b, lb, 8)]),
        accepted(),
    );
    assert!(m.proposals().is_empty());
    let iou = m.ious_of(&c.id);
    assert_eq!(iou.len(), 1);
    assert_eq!((iou[0].issuer, iou[0].amount), (t.id, 50));
    assert_eq!(iou[0].id, contract_id(&SubmissionId([9; 16]), 0));
    assert_eq!(m.supply(&t.id), 50);
    assert_eq!(m.treasuries().len(), 1);
}

#[test]
fn supply_is_issued_minus_redeemed() {
    let mut m = Model::new();
    let (a, b) = (party(1), party(2));
    register(&mut m, &a, 1);
    register(&mut m, &b, 1);
    let la = lane(&mut m, &a, 1, 2);
    let lb = lane(&mut m, &b, 2, 2);
    m.observe(
        3,
        &submission(1, iou_create(a.id, b.id, 70), vec![auth(&a, la, 3)]),
        accepted(),
    );
    m.observe(
        4,
        &submission(2, iou_create(a.id, a.id, 30), vec![auth(&a, la, 4)]),
        accepted(),
    );
    assert_eq!(
        (m.issued(&a.id), m.redeemed(&a.id), m.supply(&a.id)),
        (100, 0, 100)
    );
    let first = contract_id(&SubmissionId([1; 16]), 0);
    m.observe(
        5,
        &submission(3, exercise(first, "Redeem", vec![]), vec![auth(&b, lb, 5)]),
        accepted(),
    );
    assert_eq!(
        (m.issued(&a.id), m.redeemed(&a.id), m.supply(&a.id)),
        (100, 70, 30)
    );
    let held: u64 = m
        .ious()
        .iter()
        .filter(|i| i.issuer == a.id)
        .map(|i| i.amount)
        .sum();
    assert_eq!(held, m.supply(&a.id));
    assert_eq!(m.supply(&b.id), 0);
}

#[test]
fn quantum_day_becomes_effective_at_its_record_time() {
    let mut m = Model::new();
    assert!(!m.quantum_day_effective_at(u64::MAX));
    assert_eq!(m.quantum_day(), None);
    let day = |effective: u64| {
        Envelope::QuantumDay(QuantumDay {
            domain: DOMAIN,
            effective_record_time: effective,
            affected: vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()],
            nonce: [1; 16],
            approvals: vec![],
        })
    };
    // A rejected record schedules nothing.
    m.observe(10, &day(500), rejected(Reject::Governance));
    assert_eq!(m.quantum_day(), None);
    m.observe(10, &day(500), accepted());
    assert!(m.quantum_day_pending());
    assert!(!m.quantum_day_effective_at(499));
    assert!(m.quantum_day_effective_at(500));
    assert!(m.quantum_day_effective_at(501));
    // The pending date can move, in either direction.
    m.observe(20, &day(300), accepted());
    assert_eq!(m.quantum_day(), Some(300));
    m.observe(30, &day(900), accepted());
    assert_eq!(m.quantum_day(), Some(900));
    assert!(!m.quantum_day_effective_at(500));
    // From its time on it is no longer pending.
    m.observe(900, &day(1_200), rejected(Reject::Duplicate));
    assert!(!m.quantum_day_pending());
    assert!(m.quantum_day_effective_at(900));
}

#[test]
fn a_rejected_submission_changes_no_contract() {
    let mut m = Model::new();
    let (a, b) = (party(1), party(2));
    register(&mut m, &a, 1);
    register(&mut m, &b, 1);
    let la = lane(&mut m, &a, 1, 2);
    m.observe(
        3,
        &submission(1, iou_create(a.id, b.id, 10), vec![auth(&a, la, 3)]),
        accepted(),
    );
    let iou = contract_id(&SubmissionId([1; 16]), 0);
    let before: Vec<_> = m.contracts().iter().map(|(k, v)| (*k, v.clone())).collect();
    let issued = m.issued(&a.id);
    for (i, r) in [
        Reject::Authorization,
        Reject::ContractNotActive,
        Reject::ChoiceFailed,
        Reject::OutOfScope,
        Reject::BadArgs,
    ]
    .into_iter()
    .enumerate()
    {
        let sid = 20 + i as u8;
        m.observe(
            5,
            &submission(sid, iou_create(a.id, a.id, 99), vec![auth(&a, la, 4)]),
            rejected(r),
        );
        let transfer = exercise(iou, "Transfer", TransferArgs { new_owner: a.id }.to_bytes());
        m.observe(
            6,
            &submission(sid + 50, transfer, vec![auth(&b, la, 4)]),
            rejected(r),
        );
    }
    let after: Vec<_> = m.contracts().iter().map(|(k, v)| (*k, v.clone())).collect();
    assert_eq!(before, after);
    assert_eq!(m.issued(&a.id), issued);
    // The links were still spent.
    assert!(m.lane(&la).unwrap().uses > 1);
}
