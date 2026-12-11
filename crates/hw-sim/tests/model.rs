// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_contracts::proposal::{Action, MemberArg};
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_crypto::registry::root_scheme;
use hw_crypto::traits::KeyPair;
use hw_ledger::build::{
    DelegationParams, first_commitment, id_of, new_delegation, new_domain_link, new_registration,
    new_revocation, party_of,
};
use hw_sim::{
    AssignClaim, Decision, Expect, LaneKind, LinkClaim, Model, ModelContract, ReclaimClaim,
    UnassignClaim, contract_id, expect_assign, expect_delegation, expect_link, expect_reclaim,
    expect_retirement, expect_unassign,
};
use hw_types::alg::AlgId;
use hw_types::batch::{BatchHeader, Entry, Evidence};
use hw_types::canon::to_bytes;
use hw_types::genesis::{Genesis, Genesis2};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{
    Authorization, Command, DelegationKind, Envelope, Inbound, LaneStatus, QuantumDay, Scope,
    Submission,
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

// ---- links and reassignment (PROTO 14 and 15) -----------------------------------------

const AMOUNT: u64 = 40;

fn peer_genesis(label: &str) -> Genesis {
    Genesis {
        domain_label: label.into(),
        ordering_alg: 5,
        ordering_pk: label.as_bytes().to_vec(),
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![6]],
        threshold: 1,
        created_at: 7,
    }
}

fn peer() -> DomainId {
    hw_ledger::hashes::domain_id(&peer_genesis("there"))
}

fn link_record(nonce: u8, inbound: Inbound, active: bool) -> Envelope {
    Envelope::DomainLink(new_domain_link(
        DOMAIN,
        peer_genesis("there"),
        inbound,
        active,
        [nonce; 16],
    ))
}

/// A model of `DOMAIN` with two registered parties, a lane of each, a link to the peer
/// and one `Iou` from the first to the second.
struct Net {
    m: Model,
    issuer: Party,
    owner: Party,
    owner_lane: DelegationId,
    iou: ContractId,
}

fn net() -> Net {
    let mut m = Model::new();
    let (issuer, owner) = (party(1), party(2));
    register(&mut m, &issuer, 1);
    register(&mut m, &owner, 2);
    let issuer_lane = lane(&mut m, &issuer, 1, 3);
    let owner_lane = lane(&mut m, &owner, 2, 4);
    m.observe(5, &link_record(1, Inbound::Any, true), accepted());
    let create = submission(
        1,
        iou_create(issuer.id, owner.id, AMOUNT),
        vec![auth(&issuer, issuer_lane, 9)],
    );
    m.observe(6, &create, accepted());
    Net {
        m,
        issuer,
        owner,
        owner_lane,
        iou: contract_id(&SubmissionId([1; 16]), 0),
    }
}

/// Evidence as far as the model reads it: the entry and the header's domain.
fn evidence(domain: DomainId, record_time: u64, envelope: Envelope, outcome: Outcome) -> Evidence {
    Evidence {
        entry: Entry {
            record_time,
            envelope,
            outcome: outcome.to_u8(),
        },
        index: 0,
        path: Vec::new(),
        header: BatchHeader {
            domain,
            height: 1,
            prev_hash: [0; 32],
            first_time: record_time,
            last_time: record_time,
            entry_root: [0; 32],
            state_digest: [0; 32],
            count: 1,
        },
        attestation: Vec::new(),
    }
}

impl Net {
    fn unassign(&mut self, sid: u8, at: u64) -> Command {
        let record = self.m.contract_record(&self.iou).unwrap();
        let command = hw_ledger::build::unassign_command(&record, peer());
        let envelope = submission(
            sid,
            command.clone(),
            vec![auth(&self.owner, self.owner_lane, sid)],
        );
        self.m.observe(at, &envelope, accepted());
        command
    }
}

#[test]
fn model_moves_a_contract_on_unassign_and_assign() {
    let mut n = net();
    let record = n.m.contract_record(&n.iou).unwrap();
    // The model's own digest is the ledger's.
    assert_eq!(
        hw_sim::model::contract_digest(&record),
        hw_ledger::hashes::contract_digest(&record)
    );
    assert_eq!(record.created_at, 6);
    n.unassign(2, 10);
    let rid = hw_ledger::hashes::reassignment_id(&DOMAIN, &peer(), &n.iou, 10);
    assert_eq!(
        hw_sim::model::reassignment_id(&DOMAIN, &peer(), &n.iou, 10),
        rid
    );
    assert!(n.m.contract(&n.iou).is_none());
    assert_eq!(n.m.outbound()[&rid].id, n.iou);
    assert_eq!(n.m.supply(&n.issuer.id), 0);
    // The other side: an Assign from the peer activates it with its created_at.
    let source = evidence(
        peer(),
        77,
        submission(
            3,
            Command::Create {
                template: "Iou".into(),
                args: vec![],
            },
            vec![],
        ),
        accepted(),
    );
    let assign = Command::Assign {
        contract: record.clone(),
        evidence: Box::new(source),
    };
    let envelope = submission(4, assign, vec![auth(&n.owner, n.owner_lane, 4)]);
    n.m.observe(20, &envelope, accepted());
    let back = hw_sim::model::reassignment_id(&peer(), &DOMAIN, &n.iou, 77);
    assert_eq!(n.m.inbound()[&back], Decision::Assigned);
    assert_eq!(n.m.contract_record(&n.iou), Some(record));
    assert_eq!(n.m.supply(&n.issuer.id), AMOUNT);
}

#[test]
fn model_records_refused_and_reactivates_on_reclaim() {
    let mut n = net();
    let record = n.m.contract_record(&n.iou).unwrap();
    let command = n.unassign(2, 10);
    // The peer refuses it: the model of the peer records Refused.
    let unassign = evidence(
        DOMAIN,
        10,
        submission(2, command, vec![auth(&n.owner, n.owner_lane, 2)]),
        accepted(),
    );
    let assign = Command::Assign {
        contract: record.clone(),
        evidence: Box::new(unassign),
    };
    let on_peer = Envelope::Submission(Submission {
        domain: peer(),
        submission_id: SubmissionId([5; 16]),
        max_sequencing_time: u64::MAX,
        command: assign,
        authorizations: vec![auth(&n.owner, n.owner_lane, 5)],
    });
    let mut there = Model::new();
    there.observe(900, &on_peer, rejected(Reject::QuantumDay));
    let rid = hw_sim::model::reassignment_id(&DOMAIN, &peer(), &n.iou, 10);
    assert_eq!(there.inbound()[&rid], Decision::Refused);
    // Any other rejection decides nothing.
    let mut undecided = Model::new();
    undecided.observe(900, &on_peer, rejected(Reject::UnknownParty));
    assert!(undecided.inbound().is_empty());

    let refusal = evidence(peer(), 900, on_peer, rejected(Reject::QuantumDay));
    let reclaim = Command::Reclaim {
        evidence: Box::new(refusal),
    };
    let envelope = submission(6, reclaim, vec![auth(&n.owner, n.owner_lane, 6)]);
    n.m.observe(30, &envelope, accepted());
    assert!(n.m.outbound().is_empty());
    assert_eq!(n.m.contract_record(&n.iou), Some(record));
    assert_eq!(n.m.supply(&n.issuer.id), AMOUNT);
}

#[test]
fn model_keeps_unlinked_ordering_keys() {
    let mut n = net();
    n.m.observe(10, &link_record(2, Inbound::PqOnly, false), accepted());
    let link = n.m.link(&peer()).unwrap();
    assert!(!link.active);
    assert_eq!(link.inbound, Inbound::PqOnly);
    assert_eq!(link.ordering_pk, b"there".to_vec());
    assert_eq!(link.nonces.len(), 2);
    // A rejected record changes nothing.
    n.m.observe(
        11,
        &link_record(3, Inbound::Any, true),
        rejected(Reject::Governance),
    );
    assert!(!n.m.link(&peer()).unwrap().active);
}

#[test]
fn oracle_predicts_each_link_rule() {
    let n = net();
    let good = LinkClaim {
        peer: peer(),
        nonce: [2; 16],
        wrong_domain: false,
        self_peer: false,
        bad_ordering_alg: false,
        below_threshold: false,
    };
    assert_eq!(expect_link(&n.m, &good), Expect::Accepted);
    type Change = fn(&mut LinkClaim);
    let cases: [(Change, Reject); 5] = [
        (|c| c.wrong_domain = true, Reject::WrongDomain),
        (|c| c.self_peer = true, Reject::BadArgs),
        (|c| c.bad_ordering_alg = true, Reject::BadArgs),
        (|c| c.below_threshold = true, Reject::Governance),
        (|c| c.nonce = [1; 16], Reject::Duplicate),
    ];
    for (change, code) in cases {
        let mut claim = good.clone();
        change(&mut claim);
        assert_eq!(expect_link(&n.m, &claim), Expect::Rejected(code));
    }
}

fn assign_claim(n: &Net) -> AssignClaim {
    AssignClaim {
        source: peer(),
        reassignment: ReassignmentId([3; 32]),
        contract: ContractId([8; 32]),
        stakeholders: vec![n.issuer.id, n.owner.id],
        actor: n.owner.id,
        bad_evidence: false,
        post_quantum: false,
        on_retired_lane: false,
    }
}

#[test]
fn oracle_predicts_each_assign_step() {
    let n = net();
    assert_eq!(expect_assign(&n.m, &assign_claim(&n), 50), Expect::Accepted);
    let stranger = party(9).id;
    type Change = Box<dyn Fn(&mut Net, &mut AssignClaim)>;
    let cases: Vec<(Change, Reject)> = vec![
        // Step 1.
        (
            Box::new(|_, c| c.source = DomainId([1; 32])),
            Reject::UnknownDomain,
        ),
        // Step 2.
        (Box::new(|_, c| c.bad_evidence = true), Reject::BadEvidence),
        // Step 4.
        (
            Box::new(move |_, c| c.stakeholders.push(stranger)),
            Reject::UnknownParty,
        ),
        // Step 5.
        (
            Box::new(move |_, c| c.actor = stranger),
            Reject::Authorization,
        ),
        // Step 6.
        (
            Box::new(|n, _| {
                n.m.observe(11, &link_record(2, Inbound::PqOnly, true), accepted())
            }),
            Reject::QuantumDay,
        ),
        // Step 7.
        (Box::new(|n, c| c.contract = n.iou), Reject::Duplicate),
    ];
    for (change, code) in cases {
        let mut n = net();
        let mut claim = assign_claim(&n);
        change(&mut n, &mut claim);
        assert_eq!(expect_assign(&n.m, &claim, 50), Expect::Rejected(code));
    }
    // Step 3: a decided reassignment is a replay.
    let mut n = net();
    let mut claim = assign_claim(&n);
    let record = n.m.contract_record(&n.iou).unwrap();
    let source = evidence(
        peer(),
        77,
        submission(
            3,
            Command::Create {
                template: "Iou".into(),
                args: vec![],
            },
            vec![],
        ),
        accepted(),
    );
    let assign = Command::Assign {
        contract: record,
        evidence: Box::new(source),
    };
    n.m.observe(
        20,
        &submission(4, assign, vec![]),
        rejected(Reject::QuantumDay),
    );
    claim.reassignment = hw_sim::model::reassignment_id(&peer(), &DOMAIN, &n.iou, 77);
    assert_eq!(
        expect_assign(&n.m, &claim, 50),
        Expect::Rejected(Reject::Replay)
    );
    // Step 6 also applies once a quantum day is effective, and a post-quantum move
    // passes it.
    let mut claim = assign_claim(&n);
    let day = QuantumDay {
        domain: DOMAIN,
        effective_record_time: 40,
        affected: vec![2, 3],
        nonce: [1; 16],
        approvals: vec![],
    };
    n.m.observe(21, &Envelope::QuantumDay(day), accepted());
    assert_eq!(
        expect_assign(&n.m, &claim, 50),
        Expect::Rejected(Reject::QuantumDay)
    );
    assert_eq!(expect_assign(&n.m, &claim, 39), Expect::Accepted);
    claim.post_quantum = true;
    assert_eq!(expect_assign(&n.m, &claim, 50), Expect::Accepted);
}

#[test]
fn oracle_predicts_each_reclaim_step() {
    let mut n = net();
    n.unassign(2, 10);
    let good = ReclaimClaim {
        peer: peer(),
        reassignment: hw_sim::model::reassignment_id(&DOMAIN, &peer(), &n.iou, 10),
        actor: n.owner.id,
        bad_evidence: false,
        refused: true,
    };
    assert_eq!(expect_reclaim(&n.m, &good), Expect::Accepted);
    type Change = fn(&mut ReclaimClaim);
    let cases: [(Change, Reject); 5] = [
        (|c| c.peer = DomainId([1; 32]), Reject::UnknownDomain),
        (|c| c.bad_evidence = true, Reject::BadEvidence),
        (|c| c.refused = false, Reject::BadEvidence),
        (
            |c| c.reassignment = ReassignmentId([0; 32]),
            Reject::ContractNotActive,
        ),
        (|c| c.actor = PartyId([0; 32]), Reject::Authorization),
    ];
    for (change, code) in cases {
        let mut claim = good.clone();
        change(&mut claim);
        assert_eq!(expect_reclaim(&n.m, &claim), Expect::Rejected(code));
    }
    // The unassign the oracle predicts: in order, steps 1 to 4.
    let n = net();
    let claim = UnassignClaim {
        contract: n.iou,
        target: peer(),
        actor: n.owner.id,
        target_is_here: false,
        wrong_digest: false,
    };
    assert_eq!(expect_unassign(&n.m, &claim), Expect::Accepted);
    for (change, code) in [
        (
            (|c: &mut UnassignClaim| c.contract = ContractId([0; 32])) as fn(&mut UnassignClaim),
            Reject::ContractNotActive,
        ),
        (|c| c.wrong_digest = true, Reject::BadArgs),
        (|c| c.target = DomainId([1; 32]), Reject::UnknownDomain),
        (|c| c.actor = PartyId([0; 32]), Reject::Authorization),
    ] {
        let mut changed = claim.clone();
        change(&mut changed);
        assert_eq!(expect_unassign(&n.m, &changed), Expect::Rejected(code));
    }
}

// ---- per-algorithm retirement and the algorithm kinds (PROTO 4.2, 9) ----------------------

fn ids(rows: &[AlgId]) -> Vec<u8> {
    rows.iter().map(|a| a.to_u8()).collect()
}

/// The model of a version-2 domain accepting `chains`, from its genesis bytes.
fn v2_model(chains: &[AlgId]) -> Model {
    let genesis = Genesis2 {
        domain_label: "v2".into(),
        ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
        ordering_pk: vec![1; 4],
        seal_alg: AlgId::HybridSeal.to_u8(),
        seal_classical_pk: vec![2; 4],
        seal_kem_pk: vec![3; 4],
        governance_alg: AlgId::GovernanceMlDsa65.to_u8(),
        governance: vec![],
        threshold: 2,
        root_algs: ids(&[AlgId::MlDsa65]),
        chain_algs: ids(chains),
        static_algs: ids(&[AlgId::MlDsa44]),
        created_at: 1,
    };
    Model::for_genesis(2, &to_bytes(&genesis)).unwrap()
}

fn record(m: &mut Model, t: u64, affected: &[AlgId], effective: u64) {
    let q = QuantumDay {
        domain: DOMAIN,
        effective_record_time: effective,
        affected: ids(affected),
        nonce: [t as u8; 16],
        approvals: vec![],
    };
    m.observe(t, &Envelope::QuantumDay(q), accepted());
}

#[test]
fn model_retires_one_algorithm_and_keeps_another() {
    let (p256, p384) = (AlgId::P256, AlgId::P384);
    let mut m = v2_model(&[p256, p384]);
    assert!(!m.retirement_scheduled());
    record(&mut m, 10, &[p256], 100);
    assert_eq!(m.retirement_time(p256.to_u8()), Some(100));
    assert_eq!(m.retirement_time(p384.to_u8()), None);
    assert!(!m.retired_at(p256.to_u8(), 99) && m.retired_at(p256.to_u8(), 100));
    assert!(!m.retired_at(p384.to_u8(), u64::MAX));
    // A sunset is not a quantum day.
    assert!(!m.quantum_day_effective_at(u64::MAX));
    assert_eq!(m.quantum_day(), None);
    // A pending time moves, and the day comes once every classical algorithm is retired.
    record(&mut m, 11, &[p256], 80);
    assert!(m.retired_at(p256.to_u8(), 80));
    record(&mut m, 12, &[p384], 200);
    assert_eq!(m.quantum_day(), Some(200));
    assert!(!m.quantum_day_effective_at(199) && m.quantum_day_effective_at(200));
    // A domain with no classical algorithm is past its quantum day from the start.
    assert!(v2_model(&[]).quantum_day_effective_at(0));
    assert!(!v2_model(&[]).has_classical_algs());
}

#[test]
fn oracle_predicts_e_algorithm_for_an_unlisted_alg() {
    let m = v2_model(&[AlgId::P384]);
    let rejected = Expect::Rejected(Reject::Algorithm);
    let chain = |alg: u8| expect_delegation(&m, LaneKind::Chain, alg, 5);
    let fixed = |alg: u8| expect_delegation(&m, LaneKind::Static, alg, 5);
    assert_eq!(chain(AlgId::P384.to_u8()), Expect::Accepted);
    assert_eq!(chain(AlgId::P256.to_u8()), rejected);
    assert_eq!(chain(AlgId::Ed25519.to_u8()), rejected);
    assert_eq!(chain(AlgId::MlDsa44.to_u8()), rejected);
    assert_eq!(chain(u8::MAX), rejected);
    assert_eq!(fixed(AlgId::MlDsa44.to_u8()), Expect::Accepted);
    assert_eq!(fixed(AlgId::StaticMlDsa87.to_u8()), rejected);
    assert_eq!(fixed(AlgId::P384.to_u8()), rejected);
    assert_eq!(fixed(u8::MAX), rejected);
}

#[test]
fn oracle_predicts_each_retirement_condition() {
    let (p256, p384, ed) = (AlgId::P256, AlgId::P384, AlgId::Ed25519);
    let mut m = v2_model(&[p256, p384]);
    let ask = |m: &Model, affected: &[AlgId], effective: u64, at: u64| {
        expect_retirement(m, &ids(affected), effective, at, 100)
    };
    let bad = Expect::Rejected(Reject::BadArgs);
    assert_eq!(ask(&m, &[p256], 200, 10), Expect::Accepted);
    assert_eq!(ask(&m, &[], 200, 10), bad);
    assert_eq!(ask(&m, &[p256, p256], 200, 10), bad);
    assert_eq!(ask(&m, &[ed], 200, 10), bad);
    assert_eq!(ask(&m, &[AlgId::MlDsa44], 200, 10), bad);
    assert_eq!(
        ask(&m, &[p256], 109, 10),
        Expect::Rejected(Reject::Governance)
    );
    assert_eq!(ask(&m, &[p256], 110, 10), Expect::Accepted);
    record(&mut m, 10, &[p256], 200);
    // Pending: it may move either way.
    assert_eq!(ask(&m, &[p256], 150, 20), Expect::Accepted);
    assert_eq!(ask(&m, &[p256], 900, 20), Expect::Accepted);
    // Retired: a duplicate, and one retired algorithm rejects the whole record.
    assert_eq!(
        ask(&m, &[p256], 900, 200),
        Expect::Rejected(Reject::Duplicate)
    );
    assert_eq!(
        ask(&m, &[p384, p256], 900, 200),
        Expect::Rejected(Reject::Duplicate)
    );
    assert_eq!(ask(&m, &[p384], 900, 200), Expect::Accepted);
    // A retired `Chain` algorithm takes no new delegation; the other still does.
    let chain = |alg: AlgId, at: u64| expect_delegation(&m, LaneKind::Chain, alg.to_u8(), at);
    assert_eq!(chain(p256, 199), Expect::Accepted);
    assert_eq!(chain(p256, 200), Expect::Rejected(Reject::QuantumDay));
    assert_eq!(chain(p384, 200), Expect::Accepted);

    // A version-1 domain keeps 0.3's checks: both algorithms or nothing.
    let mut v1 = Model::new();
    let both = [p256, ed];
    assert_eq!(
        ask(&v1, &[p256], 200, 10),
        Expect::Rejected(Reject::Malformed)
    );
    assert_eq!(ask(&v1, &both, 200, 10), Expect::Accepted);
    record(&mut v1, 10, &both, 200);
    assert_eq!(ask(&v1, &both, 400, 20), Expect::Accepted);
    assert_eq!(
        ask(&v1, &both, 400, 200),
        Expect::Rejected(Reject::Duplicate)
    );
}
