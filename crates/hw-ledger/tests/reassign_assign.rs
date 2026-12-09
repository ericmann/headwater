// SPDX-License-Identifier: Apache-2.0

//! PROTO 15.2: `Assign` on the target. One test per step, asserting the code and that
//! nothing but the consumed links changed (step 6 also records its refusal), one per
//! adjacent pair of steps for the order, and the properties of PROTO 15.4.

mod common;

use common::{Lane, Net, Party, YEAR, any, party};
use hw_ledger::InboundDecision;
use hw_ledger::build::{assign_command, new_submission, unassign_command};
use hw_ledger::hashes::reassignment_id;
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, ReassignmentId, SubmissionId};
use hw_types::records::{Command, Envelope, Inbound};
use hw_types::reject::{Outcome, Reject};

const SOURCE: usize = 0;
const TARGET: usize = 1;
const OTHER: usize = 2;

struct Rig {
    net: Net,
    issuer: Party,
    stranger: Party,
    /// Lanes of the owner on each domain, classical and post-quantum.
    chain: Vec<Lane>,
    pq: Vec<Lane>,
    issuer_lane: Lane,
    stranger_lane: Lane,
    iou: Contract,
}

/// Three linked domains, every party registered on all of them, an `Iou` on the source.
fn rig() -> Rig {
    let mut net = Net::new(3);
    let (issuer, owner, stranger) = (party(1), party(2), party(3));
    for d in 0..3 {
        for p in [&issuer, &owner, &stranger] {
            net.register(d, p);
        }
    }
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        net.link_both(a, b);
    }
    let chain = (0..3).map(|d| net.chain_lane(d, &owner, any())).collect();
    let pq = (0..3).map(|d| net.static_lane(d, &owner, any())).collect();
    let mut issuer_lane = net.chain_lane(SOURCE, &issuer, any());
    let stranger_lane = net.chain_lane(TARGET, &stranger, any());
    let iou = net.iou(SOURCE, &mut issuer_lane, issuer.id, owner.id, 100);
    Rig {
        net,
        issuer,
        stranger,
        chain,
        pq,
        issuer_lane,
        stranger_lane,
        iou,
    }
}

impl Rig {
    /// Unassign from the source towards `to` on the owner's classical lane.
    fn leave(&mut self, to: usize) -> Evidence {
        self.net
            .unassign(SOURCE, &mut self.chain[SOURCE], &self.iou, to)
    }

    /// The same on the owner's post-quantum lane.
    fn leave_pq(&mut self, to: usize) -> Evidence {
        self.net
            .unassign(SOURCE, &mut self.pq[SOURCE], &self.iou, to)
    }

    fn arrive(&mut self, evidence: &Evidence) -> Outcome {
        let command = assign_command(self.iou.clone(), evidence.clone());
        self.net
            .submit(TARGET, &mut [&mut self.chain[TARGET]], command)
            .0
    }

    fn rid(&self, evidence: &Evidence) -> ReassignmentId {
        reassignment_id(
            &evidence.header.domain,
            &self.net.id(TARGET),
            &self.iou.id,
            evidence.entry.record_time,
        )
    }

    /// An `Assign` that must be refused with `code` and change nothing.
    fn refused(&mut self, contract: Contract, evidence: Evidence, code: Reject) {
        let before = self.net.snapshot(TARGET);
        let command = assign_command(contract, evidence);
        let (outcome, _) = self
            .net
            .submit(TARGET, &mut [&mut self.chain[TARGET]], command);
        assert_eq!(outcome, Outcome::Rejected(code));
        assert_eq!(self.net.snapshot(TARGET), before);
    }

    fn refused_by_stranger(&mut self, evidence: Evidence, code: Reject) {
        let before = self.net.snapshot(TARGET);
        let command = assign_command(self.iou.clone(), evidence);
        let (outcome, _) = self
            .net
            .submit(TARGET, &mut [&mut self.stranger_lane], command);
        assert_eq!(outcome, Outcome::Rejected(code));
        assert_eq!(self.net.snapshot(TARGET), before);
    }

    fn forget_on_target(&mut self, party: &Party) {
        self.net.domains[TARGET].state.parties.remove(&party.id);
    }
}

#[test]
fn assign_step_1_unknown_peer() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    let source = r.net.id(SOURCE);
    r.net.domains[TARGET].state.links.remove(&source);
    r.refused(r.iou.clone(), evidence, Reject::UnknownDomain);
}

#[test]
fn assign_step_1_inactive_link() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.net.link(TARGET, SOURCE, Inbound::Any, false);
    r.refused(r.iou.clone(), evidence, Reject::UnknownDomain);
}

#[test]
fn assign_step_2_bad_attestation() {
    let mut r = rig();
    let mut evidence = r.leave(TARGET);
    evidence.attestation[0] ^= 1;
    r.refused(r.iou.clone(), evidence, Reject::BadEvidence);
}

#[test]
fn assign_step_2_bad_merkle_path() {
    let mut r = rig();
    let mut evidence = r.leave(TARGET);
    evidence.path.push([7; 32]);
    r.refused(r.iou.clone(), evidence, Reject::BadEvidence);
}

#[test]
fn assign_step_2_outcome_not_accepted() {
    let mut r = rig();
    // The issuer is not a reassigner, so the source rejects its unassign.
    let command = unassign_command(&r.iou, r.net.id(TARGET));
    let (outcome, evidence) = r.net.submit(SOURCE, &mut [&mut r.issuer_lane], command);
    assert_eq!(outcome, Outcome::Rejected(Reject::Authorization));
    r.refused(r.iou.clone(), evidence, Reject::BadEvidence);
}

#[test]
fn assign_step_2_not_an_unassign() {
    let mut r = rig();
    let create = Command::Create {
        template: "Iou".into(),
        args: r.iou.args.clone(),
    };
    let (outcome, evidence) = r.net.submit(SOURCE, &mut [&mut r.issuer_lane], create);
    assert_eq!(outcome, Outcome::Accepted);
    r.refused(r.iou.clone(), evidence, Reject::BadEvidence);
    // Nor is a record that is no submission at all.
    let reg = hw_ledger::build::new_registration(common::root(), &party(9).keys, "p");
    let (_, evidence) = r.net.apply(SOURCE, Envelope::PartyRegistration(reg));
    r.refused(r.iou.clone(), evidence, Reject::BadEvidence);
}

#[test]
fn assign_step_2_target_mismatch() {
    let mut r = rig();
    let evidence = r.leave(OTHER);
    r.refused(r.iou.clone(), evidence, Reject::BadEvidence);
}

#[test]
fn assign_step_2_contract_id_mismatch() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    let mut other = r.iou.clone();
    other.id = ContractId([9; 32]);
    r.refused(other, evidence, Reject::BadEvidence);
}

#[test]
fn assign_step_2_digest_mismatch() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    let mut richer = r.iou.clone();
    richer.created_at += 1;
    r.refused(richer, evidence, Reject::BadEvidence);
}

#[test]
fn assign_step_3_replay() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    assert_eq!(r.arrive(&evidence), Outcome::Accepted);
    r.refused(r.iou.clone(), evidence, Reject::Replay);
}

#[test]
fn assign_step_4_unregistered_stakeholder() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.forget_on_target(&r.issuer.clone());
    r.refused(r.iou.clone(), evidence, Reject::UnknownParty);
}

#[test]
fn assign_step_5_no_stakeholder_authorizes() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    assert!(!r.iou.signatories.contains(&r.stranger.id));
    r.refused_by_stranger(evidence, Reject::Authorization);
}

#[test]
fn assign_step_6_refused() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.net.quantum_day(TARGET);
    let before = r.net.snapshot(TARGET);
    assert_eq!(r.arrive(&evidence), Outcome::Rejected(Reject::QuantumDay));
    let rid = r.rid(&evidence);
    let mut after = r.net.snapshot(TARGET);
    assert_eq!(after.inbound.remove(&rid), Some(InboundDecision::Refused));
    assert_eq!(after, before, "the refusal is the only change");
}

#[test]
fn assign_step_6_pq_only_link_refuses_a_classical_source() {
    // A classical source, delivered from a post-quantum lane: refused.
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.net.link(TARGET, SOURCE, Inbound::PqOnly, true);
    let command = assign_command(r.iou.clone(), evidence.clone());
    let (outcome, _) = r.net.submit(TARGET, &mut [&mut r.pq[TARGET]], command);
    assert_eq!(outcome, Outcome::Rejected(Reject::QuantumDay));
    let rid = r.rid(&evidence);
    assert_eq!(
        r.net.domains[TARGET].state.inbound[&rid],
        InboundDecision::Refused
    );
    // A post-quantum source delivered from a classical lane is refused too, and one
    // that is post-quantum at both ends is accepted.
    let mut r = rig();
    let evidence = r.leave_pq(TARGET);
    r.net.link(TARGET, SOURCE, Inbound::PqOnly, true);
    assert_eq!(r.arrive(&evidence), Outcome::Rejected(Reject::QuantumDay));
    let mut r = rig();
    let evidence = r.leave_pq(TARGET);
    r.net.link(TARGET, SOURCE, Inbound::PqOnly, true);
    let command = assign_command(r.iou.clone(), evidence);
    let (outcome, _) = r.net.submit(TARGET, &mut [&mut r.pq[TARGET]], command);
    assert_eq!(outcome, Outcome::Accepted);
}

#[test]
fn assign_step_7_duplicate_active_id() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.net.domains[TARGET]
        .state
        .contracts
        .insert(r.iou.id, r.iou.clone());
    r.refused(r.iou.clone(), evidence, Reject::Duplicate);
}

#[test]
fn assign_steps_1_and_2_yield_step_1() {
    let mut r = rig();
    let mut evidence = r.leave(TARGET);
    evidence.attestation[0] ^= 1;
    r.net.link(TARGET, SOURCE, Inbound::Any, false);
    r.refused(r.iou.clone(), evidence, Reject::UnknownDomain);
}

#[test]
fn assign_steps_2_and_3_yield_step_2() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    assert_eq!(r.arrive(&evidence), Outcome::Accepted);
    let mut tampered = evidence;
    tampered.attestation[0] ^= 1;
    r.refused(r.iou.clone(), tampered, Reject::BadEvidence);
}

#[test]
fn assign_steps_3_and_4_yield_step_3() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    assert_eq!(r.arrive(&evidence), Outcome::Accepted);
    r.forget_on_target(&r.issuer.clone());
    r.refused(r.iou.clone(), evidence, Reject::Replay);
}

#[test]
fn assign_steps_4_and_5_yield_step_4() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.forget_on_target(&r.issuer.clone());
    r.refused_by_stranger(evidence, Reject::UnknownParty);
}

#[test]
fn assign_steps_5_and_6_yield_step_5() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.net.link(TARGET, SOURCE, Inbound::PqOnly, true);
    // Nothing is recorded: the reassignment stays undecided.
    r.refused_by_stranger(evidence, Reject::Authorization);
}

#[test]
fn assign_steps_6_and_7_yield_step_6() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.net.link(TARGET, SOURCE, Inbound::PqOnly, true);
    r.net.domains[TARGET]
        .state
        .contracts
        .insert(r.iou.id, r.iou.clone());
    assert_eq!(r.arrive(&evidence), Outcome::Rejected(Reject::QuantumDay));
}

#[test]
fn assign_unknown_template_is_rejected() {
    let mut r = rig();
    // The source's operator attests an unassign of a template this build lacks.
    let mut strange = r.iou.clone();
    strange.template = "Elsewhere".into();
    let submission = new_submission(
        r.net.id(SOURCE),
        SubmissionId([5; 16]),
        u64::MAX,
        unassign_command(&strange, r.net.id(TARGET)),
        Vec::new(),
    );
    let evidence = r
        .net
        .forge(SOURCE, Envelope::Submission(submission), Outcome::Accepted);
    r.refused(strange, evidence, Reject::UnknownTemplate);
}

#[test]
fn assign_accepted_activates_the_contract_and_records_assigned() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    assert_eq!(r.arrive(&evidence), Outcome::Accepted);
    let state = &r.net.domains[TARGET].state;
    assert_eq!(state.contracts[&r.iou.id], r.iou, "created_at is kept");
    assert_eq!(state.inbound[&r.rid(&evidence)], InboundDecision::Assigned);
    assert!(state.outbound.is_empty());
}

#[test]
fn assign_rejected_at_steps_1_2_4_5_can_be_presented_again() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    // Step 1.
    r.net.link(TARGET, SOURCE, Inbound::Any, false);
    r.refused(r.iou.clone(), evidence.clone(), Reject::UnknownDomain);
    r.net.link(TARGET, SOURCE, Inbound::Any, true);
    // Step 2.
    let mut tampered = evidence.clone();
    tampered.attestation[0] ^= 1;
    r.refused(r.iou.clone(), tampered, Reject::BadEvidence);
    // Step 4.
    let issuer = r.issuer.clone();
    r.forget_on_target(&issuer);
    r.refused(r.iou.clone(), evidence.clone(), Reject::UnknownParty);
    r.net.register(TARGET, &issuer);
    // Step 5.
    r.refused_by_stranger(evidence.clone(), Reject::Authorization);
    assert_eq!(r.arrive(&evidence), Outcome::Accepted);
}

#[test]
fn rule_11_does_not_apply_to_an_assign() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    let mut late_stranger = r.net.chain_lane(TARGET, &r.stranger.clone(), any());
    r.net.quantum_day(TARGET);
    // A classical authorization on a post-quantum domain reaches step 5: rule 11 would
    // have answered E_QUANTUM_DAY first.
    let command = assign_command(r.iou.clone(), evidence.clone());
    let (outcome, _) = r.net.submit(TARGET, &mut [&mut late_stranger], command);
    assert_eq!(outcome, Outcome::Rejected(Reject::Authorization));
    assert!(r.net.domains[TARGET].state.inbound.is_empty());
    // And a post-quantum move is accepted.
    let mut r = rig();
    let evidence = r.leave_pq(TARGET);
    r.net.quantum_day(TARGET);
    let command = assign_command(r.iou.clone(), evidence);
    let (outcome, _) = r.net.submit(TARGET, &mut [&mut r.pq[TARGET]], command);
    assert_eq!(outcome, Outcome::Accepted);
}

#[test]
fn round_trip_returns_an_equal_contract_with_two_distinct_reassignment_ids() {
    let mut r = rig();
    let out = r.leave(TARGET);
    assert_eq!(r.arrive(&out), Outcome::Accepted);
    let there = r.net.domains[TARGET].state.contracts[&r.iou.id].clone();
    let back = r.net.unassign(TARGET, &mut r.chain[TARGET], &there, SOURCE);
    let command = assign_command(there, back);
    let (outcome, _) = r.net.submit(SOURCE, &mut [&mut r.chain[SOURCE]], command);
    assert_eq!(outcome, Outcome::Accepted);
    let source = &r.net.domains[SOURCE].state;
    assert_eq!(source.contracts[&r.iou.id], r.iou);
    let outbound: Vec<&ReassignmentId> = source.outbound.keys().collect();
    let inbound: Vec<&ReassignmentId> = source.inbound.keys().collect();
    assert_eq!((outbound.len(), inbound.len()), (1, 1));
    assert_ne!(outbound[0], inbound[0]);
    assert!(
        !r.net.domains[TARGET]
            .state
            .contracts
            .contains_key(&r.iou.id)
    );
}

/// The outcomes of one reassignment story, with the source's clock moved by `shift`.
fn story(shift: i64) -> Vec<Outcome> {
    let mut r = rig();
    r.net.domains[SOURCE].now = r.net.domains[SOURCE].now.saturating_add_signed(shift);
    let evidence = r.leave(TARGET);
    let mut out = vec![r.arrive(&evidence), r.arrive(&evidence)];
    r.net.quantum_day(TARGET);
    out.push(r.arrive(&evidence));
    let there = r.net.domains[TARGET].state.contracts[&r.iou.id].clone();
    let back = r.net.unassign(TARGET, &mut r.pq[TARGET], &there, SOURCE);
    let command = assign_command(there, back);
    out.push(r.net.submit(SOURCE, &mut [&mut r.pq[SOURCE]], command).0);
    out
}

#[test]
fn outcomes_are_unchanged_with_the_source_clock_shifted_by_a_year() {
    let year = i64::try_from(YEAR).unwrap();
    let base = story(0);
    assert_eq!(
        base,
        vec![
            Outcome::Accepted,
            Outcome::Rejected(Reject::Replay),
            Outcome::Rejected(Reject::Replay),
            Outcome::Accepted,
        ]
    );
    assert_eq!(story(year), base);
    assert_eq!(story(-year), base);
}

#[test]
fn assign_step_6_refuses_a_classical_static_lane() {
    // Such a lane exists only under `bench.allow_classical_static`. It reveals no key,
    // and is no more post-quantum for that.
    let mut r = rig();
    let evidence = r.leave_pq(TARGET);
    r.net.link(TARGET, SOURCE, Inbound::PqOnly, true);
    r.net.domains[TARGET].state.rules.allow_classical_static = true;
    let owner = party(2);
    let mut classical = r.net.static_lane_with(TARGET, &owner, any(), AlgId::P256);
    let command = assign_command(r.iou.clone(), evidence);
    let (outcome, _) = r.net.submit(TARGET, &mut [&mut classical], command);
    assert_eq!(outcome, Outcome::Rejected(Reject::QuantumDay));
}

#[test]
fn rule_15_2_06_fires_on_a_full_quantum_day() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.net.quantum_day(TARGET);
    assert_eq!(r.arrive(&evidence), Outcome::Rejected(Reject::QuantumDay));
    assert_eq!(
        r.net.domains[TARGET].state.inbound[&r.rid(&evidence)],
        InboundDecision::Refused
    );
}

#[test]
fn rule_15_2_06_does_not_fire_on_a_sunset_for_a_classical_source() {
    // The target retires p256 and keeps ed25519. A contract unassigned on a p256 lane at
    // the source is still taken, because the target's quantum day is not effective and
    // the link is not post-quantum only (PROTO 16).
    let mut r = rig();
    let mut survivor = r
        .net
        .chain_lane_with(TARGET, &r.issuer.clone(), any(), AlgId::Ed25519);
    let evidence = r.leave(TARGET);
    let Envelope::Submission(source) = &evidence.entry.envelope else {
        panic!("the unassign is a submission");
    };
    assert!(source.authorizations.iter().all(|a| !a.pk.is_empty()));
    r.net.retire(TARGET, AlgId::P256);
    let command = assign_command(r.iou.clone(), evidence.clone());
    let (outcome, _) = r.net.submit(TARGET, &mut [&mut survivor], command);
    assert_eq!(outcome, Outcome::Accepted);
    assert_eq!(
        r.net.domains[TARGET].state.inbound[&r.rid(&evidence)],
        InboundDecision::Assigned
    );
}

#[test]
fn rule_15_2_06_assign_on_a_retired_lane_is_refused_and_reclaimable() {
    let mut r = rig();
    let evidence = r.leave(TARGET);
    r.net.retire(TARGET, AlgId::P256);
    let command = assign_command(r.iou.clone(), evidence.clone());
    let (outcome, refusal) = r.net.submit(TARGET, &mut [&mut r.chain[TARGET]], command);
    assert_eq!(outcome, Outcome::Rejected(Reject::QuantumDay));
    assert_eq!(
        r.net.domains[TARGET].state.inbound[&r.rid(&evidence)],
        InboundDecision::Refused
    );
    // The target recorded Refused, so the source can reclaim on that evidence.
    let command = hw_ledger::build::reclaim_command(refusal);
    let (outcome, _) = r.net.submit(SOURCE, &mut [&mut r.chain[SOURCE]], command);
    assert_eq!(outcome, Outcome::Accepted);
    assert!(
        r.net.domains[SOURCE]
            .state
            .contracts
            .contains_key(&r.iou.id)
    );
}

#[test]
fn rule_15_2_06_assign_on_the_surviving_lane_is_accepted() {
    let mut r = rig();
    let mut survivor = r
        .net
        .chain_lane_with(TARGET, &r.issuer.clone(), any(), AlgId::Ed25519);
    let evidence = r.leave_pq(TARGET);
    r.net.retire(TARGET, AlgId::P256);
    // The issuer is a signatory of the contract and authorizes on the surviving lane.
    let command = assign_command(r.iou.clone(), evidence.clone());
    let (outcome, _) = r.net.submit(TARGET, &mut [&mut survivor], command);
    assert_eq!(outcome, Outcome::Accepted);
    assert_eq!(
        r.net.domains[TARGET].state.inbound[&r.rid(&evidence)],
        InboundDecision::Assigned
    );
}
