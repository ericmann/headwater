// SPDX-License-Identifier: Apache-2.0

//! PROTO 15.3: `Reclaim` on the source, and the safety argument of PROTO 15.4: a
//! contract returns home only on proof that the target refused it.

mod common;

use common::{Lane, Net, Party, any, party};
use hw_ledger::InboundDecision;
use hw_ledger::build::{assign_command, new_submission, reclaim_command, unassign_command};
use hw_types::batch::Evidence;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::ids::SubmissionId;
use hw_types::records::{Command, Envelope, Inbound, Scope};
use hw_types::reject::{Outcome, Reject};

const SOURCE: usize = 0;
const TARGET: usize = 1;
const AMOUNT: u64 = 100;

struct Rig {
    net: Net,
    issuer: Party,
    owner: Party,
    stranger: Party,
    chain: Vec<Lane>,
    pq: Vec<Lane>,
    stranger_lanes: Vec<Lane>,
    iou: Contract,
}

fn rig() -> Rig {
    let mut net = Net::new(2);
    let (issuer, owner, stranger) = (party(1), party(2), party(3));
    for d in 0..2 {
        for p in [&issuer, &owner, &stranger] {
            net.register(d, p);
        }
    }
    net.link_both(SOURCE, TARGET);
    let chain = (0..2).map(|d| net.chain_lane(d, &owner, any())).collect();
    let pq = (0..2).map(|d| net.static_lane(d, &owner, any())).collect();
    let stranger_lanes = (0..2)
        .map(|d| net.chain_lane(d, &stranger, any()))
        .collect();
    let mut issuer_lane = net.chain_lane(SOURCE, &issuer, any());
    let iou = net.iou(SOURCE, &mut issuer_lane, issuer.id, owner.id, AMOUNT);
    Rig {
        net,
        issuer,
        owner,
        stranger,
        chain,
        pq,
        stranger_lanes,
        iou,
    }
}

impl Rig {
    fn leave(&mut self) -> Evidence {
        self.net
            .unassign(SOURCE, &mut self.chain[SOURCE], &self.iou, TARGET)
    }

    /// Present the unassign on the target with the owner's classical lane.
    fn arrive(&mut self, unassign: Evidence) -> (Outcome, Evidence) {
        let command = assign_command(self.iou.clone(), unassign);
        self.net
            .submit(TARGET, &mut [&mut self.chain[TARGET]], command)
    }

    /// Leave, then be refused by a target that accepts only post-quantum moves.
    fn refusal(&mut self) -> Evidence {
        let unassign = self.leave();
        self.net.link(TARGET, SOURCE, Inbound::PqOnly, true);
        let (outcome, refusal) = self.arrive(unassign);
        assert_eq!(outcome, Outcome::Rejected(Reject::QuantumDay));
        refusal
    }

    fn reclaim(&mut self, evidence: Evidence) -> Outcome {
        self.net
            .submit(
                SOURCE,
                &mut [&mut self.chain[SOURCE]],
                reclaim_command(evidence),
            )
            .0
    }

    fn refused(&mut self, evidence: Evidence, code: Reject) {
        let before = self.net.snapshot(SOURCE);
        assert_eq!(self.reclaim(evidence), Outcome::Rejected(code));
        assert_eq!(self.net.snapshot(SOURCE), before);
    }

    fn refused_by_stranger(&mut self, evidence: Evidence, code: Reject) {
        let before = self.net.snapshot(SOURCE);
        let (outcome, _) = self.net.submit(
            SOURCE,
            &mut [&mut self.stranger_lanes[SOURCE]],
            reclaim_command(evidence),
        );
        assert_eq!(outcome, Outcome::Rejected(code));
        assert_eq!(self.net.snapshot(SOURCE), before);
    }

    fn forget_link_on_source(&mut self) {
        let target = self.net.id(TARGET);
        self.net.domains[SOURCE].state.links.remove(&target);
    }
}

fn tampered(mut evidence: Evidence) -> Evidence {
    evidence.attestation[0] ^= 1;
    evidence
}

#[test]
fn reclaim_step_1_unknown_peer() {
    let mut r = rig();
    let refusal = r.refusal();
    r.forget_link_on_source();
    r.refused(refusal, Reject::UnknownDomain);
}

#[test]
fn reclaim_step_1_accepts_an_inactive_link() {
    let mut r = rig();
    let refusal = r.refusal();
    r.net.link(SOURCE, TARGET, Inbound::Any, false);
    assert_eq!(r.reclaim(refusal), Outcome::Accepted);
}

#[test]
fn reclaim_step_2_bad_attestation() {
    let mut r = rig();
    let refusal = r.refusal();
    r.refused(tampered(refusal), Reject::BadEvidence);
}

#[test]
fn reclaim_step_2_not_an_assign() {
    let mut r = rig();
    r.leave();
    let mut late = r.net.chain_lane(TARGET, &r.owner.clone(), any());
    r.net.quantum_day(TARGET);
    // A create refused by rule 11 carries the same code and proves nothing.
    let create = Command::Create {
        template: "Iou".into(),
        args: r.iou.args.clone(),
    };
    let (outcome, evidence) = r.net.submit(TARGET, &mut [&mut late], create);
    assert_eq!(outcome, Outcome::Rejected(Reject::QuantumDay));
    r.refused(evidence, Reject::BadEvidence);
}

#[test]
fn reclaim_step_2_outcome_not_quantum_day() {
    let mut r = rig();
    let unassign = r.leave();
    let (outcome, assigned) = r.arrive(unassign);
    assert_eq!(outcome, Outcome::Accepted);
    r.refused(assigned, Reject::BadEvidence);
}

#[test]
fn reclaim_step_3_not_in_outbound() {
    let mut r = rig();
    let refusal = r.refusal();
    assert_eq!(r.reclaim(refusal.clone()), Outcome::Accepted);
    r.refused(refusal, Reject::ContractNotActive);
}

#[test]
fn reclaim_step_4_no_stakeholder_authorizes() {
    let mut r = rig();
    let refusal = r.refusal();
    assert!(!r.iou.observers.contains(&r.stranger.id));
    r.refused_by_stranger(refusal, Reject::Authorization);
}

#[test]
fn reclaim_steps_1_and_2_yield_step_1() {
    let mut r = rig();
    let refusal = r.refusal();
    r.forget_link_on_source();
    r.refused(tampered(refusal), Reject::UnknownDomain);
}

#[test]
fn reclaim_steps_2_and_3_yield_step_2() {
    let mut r = rig();
    let refusal = r.refusal();
    assert_eq!(r.reclaim(refusal.clone()), Outcome::Accepted);
    r.refused(tampered(refusal), Reject::BadEvidence);
}

#[test]
fn reclaim_steps_3_and_4_yield_step_3() {
    let mut r = rig();
    let refusal = r.refusal();
    assert_eq!(r.reclaim(refusal.clone()), Outcome::Accepted);
    r.refused_by_stranger(refusal, Reject::ContractNotActive);
}

#[test]
fn reclaim_restores_the_contract_unchanged_and_removes_outbound() {
    let mut r = rig();
    let refusal = r.refusal();
    assert!(
        !r.net.domains[SOURCE]
            .state
            .contracts
            .contains_key(&r.iou.id)
    );
    assert_eq!(r.reclaim(refusal), Outcome::Accepted);
    let state = &r.net.domains[SOURCE].state;
    assert_eq!(state.contracts[&r.iou.id], r.iou);
    assert!(state.outbound.is_empty());
}

#[test]
fn quantum_day_on_target_refuses_a_chain_assign_and_the_owner_reclaims() {
    let mut r = rig();
    let unassign = r.leave();
    r.net.quantum_day(TARGET);
    let (outcome, refusal) = r.arrive(unassign);
    assert_eq!(outcome, Outcome::Rejected(Reject::QuantumDay));
    assert_eq!(
        r.net.domains[TARGET]
            .state
            .inbound
            .values()
            .collect::<Vec<_>>(),
        vec![&InboundDecision::Refused]
    );
    assert_eq!(r.reclaim(refusal), Outcome::Accepted);
    // And the owner moves it again from a post-quantum lane at both ends.
    let again = r.net.unassign(SOURCE, &mut r.pq[SOURCE], &r.iou, TARGET);
    let command = assign_command(r.iou.clone(), again);
    let (outcome, _) = r.net.submit(TARGET, &mut [&mut r.pq[TARGET]], command);
    assert_eq!(outcome, Outcome::Accepted);
}

/// Each way an `Assign` can be rejected other than the refusal, with the rejected
/// entry's evidence.
fn other_rejections() -> Vec<(Rig, Reject, Evidence)> {
    let mut cases = Vec::new();

    let mut r = rig();
    let unassign = r.leave();
    r.net.link(TARGET, SOURCE, Inbound::Any, false);
    let (_, e) = r.arrive(unassign);
    cases.push((r, Reject::UnknownDomain, e));

    let mut r = rig();
    let unassign = tampered(r.leave());
    let (_, e) = r.arrive(unassign);
    cases.push((r, Reject::BadEvidence, e));

    let mut r = rig();
    r.leave();
    let mut strange = r.iou.clone();
    strange.template = "Elsewhere".into();
    let forged = new_submission(
        r.net.id(SOURCE),
        SubmissionId([5; 16]),
        u64::MAX,
        unassign_command(&strange, r.net.id(TARGET)),
        Vec::new(),
    );
    let forged = r
        .net
        .forge(SOURCE, Envelope::Submission(forged), Outcome::Accepted);
    let command = assign_command(strange, forged);
    let (_, e) = r.net.submit(TARGET, &mut [&mut r.chain[TARGET]], command);
    cases.push((r, Reject::UnknownTemplate, e));

    // The dangerous one: the contract is already active on the target.
    let mut r = rig();
    let unassign = r.leave();
    r.arrive(unassign.clone());
    let (_, e) = r.arrive(unassign);
    cases.push((r, Reject::Replay, e));

    let mut r = rig();
    let unassign = r.leave();
    r.net.domains[TARGET].state.parties.remove(&r.issuer.id);
    let (_, e) = r.arrive(unassign);
    cases.push((r, Reject::UnknownParty, e));

    let mut r = rig();
    let unassign = r.leave();
    let command = assign_command(r.iou.clone(), unassign);
    let (_, e) = r
        .net
        .submit(TARGET, &mut [&mut r.stranger_lanes[TARGET]], command);
    cases.push((r, Reject::Authorization, e));

    let mut r = rig();
    let unassign = r.leave();
    r.net.domains[TARGET]
        .state
        .contracts
        .insert(r.iou.id, r.iou.clone());
    let (_, e) = r.arrive(unassign);
    cases.push((r, Reject::Duplicate, e));

    // A link-step rejection: the authorization's signature does not verify.
    let mut r = rig();
    let unassign = r.leave();
    let command = assign_command(r.iou.clone(), unassign);
    let domain = r.net.id(TARGET);
    let sid = SubmissionId([6; 16]);
    let mut a = r.chain[TARGET].authorize(&domain, &sid, u64::MAX, &command);
    a.sig[0] ^= 1;
    let submission = new_submission(domain, sid, u64::MAX, command, vec![a]);
    let (_, e) = r.net.apply(TARGET, Envelope::Submission(submission));
    cases.push((r, Reject::BadSignature, e));

    cases
}

#[test]
fn reclaim_refuses_an_assign_rejected_by_any_other_code() {
    let cases = other_rejections();
    assert_eq!(cases.len(), 8);
    for (mut r, code, evidence) in cases {
        assert_eq!(
            evidence.entry.outcome(),
            Some(Outcome::Rejected(code)),
            "the case did not produce {code}"
        );
        assert!(!r.net.domains[SOURCE].state.outbound.is_empty());
        r.refused(evidence, Reject::BadEvidence);
    }
}

#[test]
fn no_quantum_day_outcome_on_an_assign_without_a_refusal() {
    // On a target past its quantum day, every rejected Assign either records a refusal
    // and says E_QUANTUM_DAY, or records nothing and says something else.
    let mut r = rig();
    let unassign = r.leave();
    let mut late_stranger = r.net.chain_lane(TARGET, &r.stranger.clone(), any());
    let mut narrow = r.net.chain_lane(
        TARGET,
        &r.owner.clone(),
        Scope {
            templates: vec!["Treasury".into()],
            max_amount: None,
        },
    );
    r.net.quantum_day(TARGET);
    let command = || assign_command(r.iou.clone(), unassign.clone());
    let (a, b, c) = (command(), command(), command());
    let first = r.net.submit(TARGET, &mut [&mut late_stranger], a).0;
    let second = r.net.submit(TARGET, &mut [&mut narrow], b).0;
    assert_eq!(first, Outcome::Rejected(Reject::Authorization));
    assert_eq!(second, Outcome::Rejected(Reject::OutOfScope));
    assert!(r.net.domains[TARGET].state.inbound.is_empty());
    let third = r.net.submit(TARGET, &mut [&mut r.chain[TARGET]], c).0;
    assert_eq!(third, Outcome::Rejected(Reject::QuantumDay));
    assert_eq!(r.net.domains[TARGET].state.inbound.len(), 1);
}

#[test]
fn lane_scope_limits_unassign_assign_and_reclaim_of_an_iou_of_100() {
    let scope = || Scope {
        templates: vec!["Iou".into()],
        max_amount: Some(50),
    };
    let out_of_scope = Outcome::Rejected(Reject::OutOfScope);
    let mut r = rig();
    let owner = r.owner.clone();
    let mut narrow_source = r.net.chain_lane(SOURCE, &owner, scope());
    let mut narrow_target = r.net.chain_lane(TARGET, &owner, scope());

    let command = unassign_command(&r.iou, r.net.id(TARGET));
    assert_eq!(
        r.net.submit(SOURCE, &mut [&mut narrow_source], command).0,
        out_of_scope
    );
    let unassign = r.leave();
    let command = assign_command(r.iou.clone(), unassign.clone());
    assert_eq!(
        r.net.submit(TARGET, &mut [&mut narrow_target], command).0,
        out_of_scope
    );
    r.net.link(TARGET, SOURCE, Inbound::PqOnly, true);
    let (_, refusal) = r.arrive(unassign);
    assert_eq!(
        r.net
            .submit(SOURCE, &mut [&mut narrow_source], reclaim_command(refusal))
            .0,
        out_of_scope
    );
    assert!(!r.net.domains[SOURCE].state.outbound.is_empty());
}

#[test]
fn reclaim_envelope_on_ml_dsa_44_lane_fits_max_record_bytes() {
    // The largest reassignment record: two nested evidence bundles, with every
    // authorization an ML-DSA-44 signature. (The outcome of the middle entry is one
    // byte whatever it is, so an accepted assign has the size of a refused one.)
    let mut r = rig();
    let unassign = r.net.unassign(SOURCE, &mut r.pq[SOURCE], &r.iou, TARGET);
    let command = assign_command(r.iou.clone(), unassign);
    let (_, assign) = r.net.submit(TARGET, &mut [&mut r.pq[TARGET]], command);
    let command = reclaim_command(assign);
    let domain = r.net.id(SOURCE);
    let sid = SubmissionId([8; 16]);
    let a = r.pq[SOURCE].authorize(&domain, &sid, u64::MAX, &command);
    let envelope = Envelope::Submission(new_submission(domain, sid, u64::MAX, command, vec![a]));
    let bytes = to_bytes(&envelope).len();
    println!("reclaim envelope on an ml-dsa-44 lane: {bytes} bytes");
    assert!(bytes <= Config::default().limits.max_record_bytes as usize);
}
