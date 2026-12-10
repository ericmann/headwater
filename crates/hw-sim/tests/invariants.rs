// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_ledger::build::new_submission;
use hw_ledger::hashes::reassignment_id;
use hw_ledger::state::genesis_state;
use hw_ledger::{Applier, Canonical, InboundDecision, State};
use hw_sim::invariants::{
    DecisionBook, IndexBook, check_i1, check_i3, check_i4, check_i5, check_i6, check_i6_with,
    check_i7, check_i9, check_i12, check_i13, check_i14, check_i14_replay, recompute_digest,
};
use hw_sim::{
    Expect, FaultRecord, Intent, LaneKind, Model, NodeView, Params, RunResult, Step, StepKind, run,
};
use hw_types::alg::AlgId;
use hw_types::batch::{Batch, BatchHeader, Entry, Evidence};
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::{DomainParams, Genesis, Genesis2};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{
    Authorization, Command, Delegation, DelegationKind, Envelope, QuantumDay, Scope, Submission,
};
use hw_types::reject::{Outcome, Reject};
use hw_types::tags;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn go(seed: u64, steps: u64) -> RunResult {
    let dir = tempfile::tempdir().unwrap();
    run(
        seed,
        &Params {
            steps,
            parties: 4,
            fault_rate_ppm: 0,
            domains: 1,
            genesis_version: 1,
        },
        &Config::default(),
        Arc::new(Canonical),
        dir.path(),
    )
}

fn model_of(batches: &[Batch]) -> Model {
    let mut m = Model::new();
    for b in batches {
        for e in &b.entries {
            m.observe(e.record_time, &e.envelope, e.outcome().unwrap());
        }
    }
    m
}

/// A run with `Iou` contracts and accepted submissions on chain lanes.
fn busy_run() -> (RunResult, Model) {
    let r = go(2, 60);
    assert!(r.violations.is_empty(), "{:?}", r.violations);
    let m = model_of(&r.batches);
    assert!(!m.ious().is_empty(), "the run issued no Iou");
    (r, m)
}

fn accepted_chain_entries(r: &RunResult, m: &Model) -> Vec<Entry> {
    let found: Vec<Entry> = r
        .batches
        .iter()
        .flat_map(|b| b.entries.iter())
        .filter(|e| {
            e.outcome() == Some(Outcome::Accepted)
                && matches!(&e.envelope, Envelope::Submission(s)
                    if s.authorizations.iter().any(|a|
                        m.lane(&a.delegation_id).is_some_and(|l| l.kind == LaneKind::Chain)))
        })
        .cloned()
        .collect();
    assert!(!found.is_empty());
    found
}

fn view(digest: [u8; 32], contracts: Vec<Contract>, halted: bool) -> NodeView {
    NodeView {
        index: 0,
        height: 1,
        digest,
        halted,
        contracts,
    }
}

fn iou_contract(id: u8, issuer: PartyId, owner: PartyId, amount: u64) -> Contract {
    Contract {
        id: ContractId([id; 32]),
        template: "Iou".into(),
        args: IouArgs {
            issuer,
            owner,
            amount,
        }
        .to_bytes(),
        signatories: BTreeSet::new(),
        observers: BTreeSet::new(),
        created_at: 0,
    }
}

#[test]
fn i1_flags_a_wrong_digest() {
    let c = iou_contract(1, PartyId([1; 32]), PartyId([2; 32]), 5);
    let good = recompute_digest(std::slice::from_ref(&c));
    let headers = [good];
    assert!(check_i1(&headers, &[view(good, vec![c.clone()], false)]).is_none());
    // The participant reports a digest that is not the header's.
    let v = check_i1(&headers, &[view([9; 32], vec![c.clone()], false)]).unwrap();
    assert_eq!(v.invariant, "I1");
    // It reports the right digest but its store does not hash to it.
    let v = check_i1(&headers, &[view(good, vec![], false)]).unwrap();
    assert_eq!(v.invariant, "I1");
}

#[test]
fn i1_flags_a_halted_participant() {
    let good = recompute_digest(&[]);
    let v = check_i1(&[good], &[view(good, vec![], true)]).unwrap();
    assert_eq!(v.invariant, "I1");
    assert!(v.detail.contains("halted"));
}

#[test]
fn i2_flags_a_key_accepted_twice() {
    let (r, m) = busy_run();
    let entries = accepted_chain_entries(&r, &m);
    let mut book = IndexBook::new();
    assert!(book.check(&m, 1, &entries[..1]).is_none());
    // The same accepted submission again: its key and index are repeated.
    let v = book.check(&m, 2, &entries[..1]).unwrap();
    assert_eq!(v.invariant, "I2");
    // A whole honest log passes.
    let mut book = IndexBook::new();
    for b in &r.batches {
        assert!(book.check(&m, b.header.height, &b.entries).is_none());
    }
}

#[test]
fn i3_flags_a_supply_mismatch() {
    let (r, m) = busy_run();
    let mut contracts: Vec<Contract> = m
        .ious()
        .iter()
        .enumerate()
        .map(|(i, v)| iou_contract(i as u8 + 1, v.issuer, v.owner, v.amount))
        .collect();
    let height = r.batches.len() as u64;
    let node = |contracts: Vec<Contract>| NodeView {
        index: 1,
        height,
        digest: [0; 32],
        halted: false,
        contracts,
    };
    assert!(check_i3(&m, &node(contracts.clone())).is_none());
    // One amount differs from the model's issued minus redeemed.
    let first = m.ious()[0].clone();
    contracts[0] = iou_contract(1, first.issuer, first.owner, first.amount + 1);
    assert_eq!(
        check_i3(&m, &node(contracts.clone())).unwrap().invariant,
        "I3"
    );
    // A missing contract is a mismatch too.
    contracts.remove(0);
    assert_eq!(check_i3(&m, &node(contracts)).unwrap().invariant, "I3");
}

#[test]
fn i4_flags_a_replay_difference() {
    let (r, _) = busy_run();
    let genesis = r.genesis.clone().unwrap();
    assert!(check_i4(&genesis, &r.config, &Canonical, &r.batches).is_none());
    let mut changed = r.batches.clone();
    let e = &mut changed[0].entries[0];
    e.outcome = if e.outcome == 0 { 1 } else { 0 };
    let v = check_i4(&genesis, &r.config, &Canonical, &changed).unwrap();
    assert_eq!(v.invariant, "I4");
    assert_eq!(v.height, Some(1));
}

#[test]
fn i5_flags_a_classical_acceptance_after_the_cutover() {
    let (r, mut m) = busy_run();
    let entries = accepted_chain_entries(&r, &m);
    assert!(check_i5(&m, 1, &entries).is_none());
    // The model learns of a quantum day that was already effective for these entries.
    m.observe(
        0,
        &Envelope::QuantumDay(QuantumDay {
            domain: DomainId([0; 32]),
            effective_record_time: 1,
            affected: vec![2, 3],
            nonce: [0; 16],
            approvals: vec![],
        }),
        Outcome::Accepted,
    );
    let v = check_i5(&m, 1, &entries).unwrap();
    assert_eq!(v.invariant, "I5");
}

#[test]
fn i6_flags_evidence_that_survives_a_flipped_bit() {
    let (r, _) = busy_run();
    let pk = r.genesis.clone().unwrap().ordering_pk().to_vec();
    let batch = &r.batches[0];
    for flip in [0u64, 1, 977, 123_456, u64::MAX] {
        assert!(check_i6(batch, 0, flip, &pk).is_none(), "flip {flip}");
    }
    // A verifier that ignores its input lets the flipped bundle through.
    let v = check_i6_with(batch, 0, 5, &|_| true).unwrap();
    assert_eq!(v.invariant, "I6");
    // A bundle that does not verify under the key at all.
    let wrong = vec![0u8; pk.len()];
    assert_eq!(check_i6(batch, 0, 5, &wrong).unwrap().invariant, "I6");
    // No such entry.
    assert_eq!(check_i6(batch, 9_999, 5, &pk).unwrap().invariant, "I6");
}

fn sid(n: u8) -> SubmissionId {
    SubmissionId([n; 16])
}

fn submission_entry(id: SubmissionId, outcome: Outcome) -> Entry {
    let command = Command::Create {
        template: "Iou".into(),
        args: vec![],
    };
    Entry {
        record_time: 1,
        envelope: Envelope::Submission(new_submission(DomainId([0; 32]), id, 0, command, vec![])),
        outcome: outcome.to_u8(),
    }
}

fn intent(step_no: u64, expect: Expect, ids: Vec<SubmissionId>) -> Intent {
    Intent {
        step_no,
        domain: 0,
        kind: StepKind::IssueIou,
        step: Step::IssueIou {
            issuer: PartyId([1; 32]),
            owner: PartyId([2; 32]),
            amount: 1,
        },
        expect,
        submissions: ids,
        refused_at_intake: None,
        not_submitted: None,
    }
}

fn fault(step_no: u64) -> FaultRecord {
    FaultRecord {
        step_no,
        kind: "drop".into(),
        detail: String::new(),
    }
}

#[test]
fn i7_flags_a_double_acceptance() {
    let once = [submission_entry(sid(1), Outcome::Accepted)];
    let i = intent(1, Expect::Accepted, vec![sid(1)]);
    assert!(check_i7(std::slice::from_ref(&i), &once, &[], &BTreeMap::new()).is_none());
    // Accepted twice under one id.
    let twice = [
        submission_entry(sid(1), Outcome::Accepted),
        submission_entry(sid(1), Outcome::Accepted),
    ];
    let v = check_i7(std::slice::from_ref(&i), &twice, &[], &BTreeMap::new()).unwrap();
    assert_eq!(v.invariant, "I7");
    // Accepted once under the original id and once under its resubmission.
    let chain = [
        submission_entry(sid(1), Outcome::Accepted),
        submission_entry(sid(2), Outcome::Accepted),
    ];
    let resubmitted = BTreeMap::from([(sid(1), sid(2))]);
    let v = check_i7(std::slice::from_ref(&i), &chain, &[], &resubmitted).unwrap();
    assert_eq!(v.invariant, "I7");
    // Rejected, then accepted after a resubmission: once.
    let ok = [
        submission_entry(sid(1), Outcome::Rejected(Reject::Expired)),
        submission_entry(sid(2), Outcome::Accepted),
    ];
    assert!(check_i7(std::slice::from_ref(&i), &ok, &[], &resubmitted).is_none());
}

#[test]
fn i7_flags_a_lost_command_without_a_fault() {
    let i = intent(7, Expect::Accepted, vec![sid(1)]);
    let v = check_i7(std::slice::from_ref(&i), &[], &[], &BTreeMap::new()).unwrap();
    assert_eq!(v.invariant, "I7");
    assert_eq!(v.step, Some(7));
    // With a fault recorded against that step it is allowed; against another step it is not.
    assert!(check_i7(std::slice::from_ref(&i), &[], &[fault(7)], &BTreeMap::new()).is_none());
    assert!(check_i7(std::slice::from_ref(&i), &[], &[fault(8)], &BTreeMap::new()).is_some());
    // Never submitted at all.
    let never = intent(3, Expect::Accepted, vec![]);
    assert!(check_i7(std::slice::from_ref(&never), &[], &[], &BTreeMap::new()).is_some());
}

#[test]
fn i7_flags_an_accepted_invalid_submission() {
    let want = Expect::Rejected(Reject::Authorization);
    let i = intent(1, want, vec![sid(1)]);
    let right = [submission_entry(
        sid(1),
        Outcome::Rejected(Reject::Authorization),
    )];
    assert!(check_i7(std::slice::from_ref(&i), &right, &[], &BTreeMap::new()).is_none());
    // Accepted.
    let accepted = [submission_entry(sid(1), Outcome::Accepted)];
    let v = check_i7(std::slice::from_ref(&i), &accepted, &[], &BTreeMap::new()).unwrap();
    assert_eq!(v.invariant, "I7");
    // Rejected with another code.
    let other = [submission_entry(sid(1), Outcome::Rejected(Reject::Expired))];
    assert!(check_i7(std::slice::from_ref(&i), &other, &[], &BTreeMap::new()).is_some());
    // Intake: bytes that were not refused.
    let mut m = intent(2, Expect::RefusedAtIntake, vec![]);
    m.step = Step::MalformedBytes { bytes: vec![255] };
    m.refused_at_intake = Some(false);
    assert!(check_i7(std::slice::from_ref(&m), &[], &[], &BTreeMap::new()).is_some());
    m.refused_at_intake = Some(true);
    assert!(check_i7(std::slice::from_ref(&m), &[], &[], &BTreeMap::new()).is_none());
}

#[test]
fn fault_free_seeds_hold_every_invariant() {
    let seeds: Vec<u64> = (0..8).collect();
    let results: Vec<RunResult> = std::thread::scope(|s| {
        let handles: Vec<_> = seeds
            .iter()
            .map(|seed| s.spawn(|| go(*seed, 250)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for r in results {
        assert!(
            r.violations.is_empty(),
            "seed {}: {:?}",
            r.seed,
            r.violations
        );
        assert_eq!(r.intents.len(), 250, "seed {}", r.seed);
    }
}

fn mismatch_entry(id: SubmissionId, parties: &[u8]) -> Entry {
    let auths = parties
        .iter()
        .map(|p| hw_types::records::Authorization {
            party: PartyId([*p; 32]),
            delegation_id: hw_types::ids::DelegationId([0; 32]),
            index: 0,
            pk: vec![],
            c_next: [0; 32],
            sig: vec![],
        })
        .collect();
    let command = Command::Create {
        template: "Iou".into(),
        args: vec![],
    };
    Entry {
        record_time: 1,
        envelope: Envelope::Submission(new_submission(DomainId([0; 32]), id, 0, command, auths)),
        outcome: Outcome::Rejected(Reject::CommitmentMismatch).to_u8(),
    }
}

#[test]
fn i7_flags_a_single_party_command_lost_to_commitment_mismatches() {
    let i = intent(7, Expect::Accepted, vec![sid(1)]);
    let entries = [mismatch_entry(sid(1), &[1])];
    let v = check_i7(
        std::slice::from_ref(&i),
        &entries,
        &[fault(8)],
        &BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(v.invariant, "I7");
    assert_eq!(v.step, Some(7));
}

#[test]
fn i7_excuses_a_multi_party_submission_desynced_by_a_fault() {
    let mut i = intent(7, Expect::Accepted, vec![sid(1)]);
    i.kind = StepKind::TreasuryCreate;
    let entries = [mismatch_entry(sid(1), &[1, 2])];
    assert!(
        check_i7(
            std::slice::from_ref(&i),
            &entries,
            &[fault(8)],
            &BTreeMap::new()
        )
        .is_none()
    );
}

// ---- the invariants across domains (SPEC 6.6), on states built by hand ------------------

const HERE: DomainId = DomainId([1; 32]);
const THERE: DomainId = DomainId([2; 32]);

fn empty(domain: DomainId) -> State {
    let genesis = Genesis {
        domain_label: "i".into(),
        ordering_alg: 5,
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![6]],
        threshold: 1,
        created_at: 0,
    };
    let mut state = genesis_state(&genesis, &Config::default());
    state.domain = domain;
    state
}

fn iou(id: u8, issuer: u8, amount: u64) -> Contract {
    let args = IouArgs {
        issuer: PartyId([issuer; 32]),
        owner: PartyId([issuer; 32]),
        amount,
    };
    Contract {
        id: ContractId([id; 32]),
        template: "Iou".into(),
        args: args.to_bytes(),
        signatories: Default::default(),
        observers: Default::default(),
        created_at: 0,
    }
}

/// An accepted `Unassign` of contract `id` from `HERE` towards `THERE`, and its
/// reassignment id.
fn unassigned(id: u8) -> (Entry, ReassignmentId) {
    let contract = iou(id, 1, 10);
    let entry = Entry {
        record_time: 7,
        envelope: Envelope::Submission(Submission {
            domain: HERE,
            submission_id: SubmissionId([id; 16]),
            max_sequencing_time: u64::MAX,
            command: Command::Unassign {
                contract_id: contract.id,
                target: THERE,
                contract_digest: [0; 32],
            },
            authorizations: Vec::new(),
        }),
        outcome: 0,
    };
    (entry, reassignment_id(&HERE, &THERE, &contract.id, 7))
}

/// A book that has seen contract 1 leave `HERE` for `THERE`.
fn book(here: &mut State, there: &State) -> (DecisionBook, ReassignmentId) {
    let (entry, id) = unassigned(1);
    let mut book = DecisionBook::new();
    book.observe(&[entry]);
    here.outbound.insert(id, iou(1, 1, 10));
    assert!(book.check_i10(&[here, there]).is_none());
    (book, id)
}

#[test]
fn i9_flags_a_contract_active_on_two_domains() {
    let (mut here, mut there) = (empty(HERE), empty(THERE));
    here.contracts.insert(ContractId([1; 32]), iou(1, 1, 10));
    there.contracts.insert(ContractId([2; 32]), iou(2, 1, 10));
    assert!(check_i9(&[&here, &there]).is_none());
    there.contracts.insert(ContractId([1; 32]), iou(1, 1, 10));
    assert_eq!(check_i9(&[&here, &there]).unwrap().invariant, "I9");
}

#[test]
fn i10_flags_a_changed_decision() {
    for changed in [Some(InboundDecision::Assigned), None] {
        let (mut here, mut there) = (empty(HERE), empty(THERE));
        let (mut book, id) = book(&mut here, &there);
        there.inbound.insert(id, InboundDecision::Refused);
        assert!(book.check_i10(&[&here, &there]).is_none());
        match changed {
            Some(d) => there.inbound.insert(id, d),
            None => there.inbound.remove(&id),
        };
        assert_eq!(book.check_i10(&[&here, &there]).unwrap().invariant, "I10");
    }
}

#[test]
fn i10_flags_reactivation_without_refused() {
    for decision in [None, Some(InboundDecision::Assigned)] {
        let (mut here, mut there) = (empty(HERE), empty(THERE));
        let (mut book, id) = book(&mut here, &there);
        if let Some(d) = decision {
            there.inbound.insert(id, d);
        }
        here.outbound.remove(&id);
        assert_eq!(book.check_i10(&[&here, &there]).unwrap().invariant, "I10");
    }
    // With the refusal on record it is a reclaim.
    let (mut here, mut there) = (empty(HERE), empty(THERE));
    let (mut book, id) = book(&mut here, &there);
    there.inbound.insert(id, InboundDecision::Refused);
    here.outbound.remove(&id);
    assert!(book.check_i10(&[&here, &there]).is_none());
}

#[test]
fn i11_flags_a_lost_amount() {
    let (mut here, mut there) = (empty(HERE), empty(THERE));
    let (book, id) = book(&mut here, &there);
    let supply = BTreeMap::from([(PartyId([1; 32]), 10)]);
    // In transit it still counts.
    assert!(book.check_i11(&[&here, &there], &supply).is_none());
    // Assigned, it counts on the target and not in the source's outbound.
    there.inbound.insert(id, InboundDecision::Assigned);
    assert_eq!(
        book.check_i11(&[&here, &there], &supply).unwrap().invariant,
        "I11"
    );
    there.contracts.insert(ContractId([1; 32]), iou(1, 1, 10));
    assert!(book.check_i11(&[&here, &there], &supply).is_none());
}

/// A model whose quantum day is effective from record time 5.
fn after_quantum_day() -> Model {
    let mut model = Model::new();
    let day = QuantumDay {
        domain: THERE,
        effective_record_time: 5,
        affected: vec![2, 3],
        nonce: [1; 16],
        approvals: vec![],
    };
    model.observe(1, &Envelope::QuantumDay(day), Outcome::Accepted);
    model
}

fn assign_entry(local_pk: Vec<u8>, source_pk: Vec<u8>, outcome: Outcome) -> Entry {
    let authorization = |pk: Vec<u8>| Authorization {
        party: PartyId([1; 32]),
        delegation_id: DelegationId([1; 32]),
        index: 0,
        pk,
        c_next: [0; 32],
        sig: vec![],
    };
    let (mut unassign, _) = unassigned(1);
    if let Envelope::Submission(s) = &mut unassign.envelope {
        s.authorizations = vec![authorization(source_pk)];
    }
    let evidence = Evidence {
        entry: unassign,
        index: 0,
        path: vec![],
        header: BatchHeader {
            domain: HERE,
            height: 1,
            prev_hash: [0; 32],
            first_time: 7,
            last_time: 7,
            entry_root: [0; 32],
            state_digest: [0; 32],
            count: 1,
        },
        attestation: vec![],
    };
    Entry {
        record_time: 20,
        envelope: Envelope::Submission(Submission {
            domain: THERE,
            submission_id: SubmissionId([9; 16]),
            max_sequencing_time: u64::MAX,
            command: Command::Assign {
                contract: iou(1, 1, 10),
                evidence: Box::new(evidence),
            },
            authorizations: vec![authorization(local_pk)],
        }),
        outcome: outcome.to_u8(),
    }
}

#[test]
fn i12_flags_a_classical_acceptance_after_quantum_day() {
    let model = after_quantum_day();
    let there = empty(THERE);
    let clean = assign_entry(vec![], vec![], Outcome::Accepted);
    assert!(check_i12(&model, &there, 1, &[clean]).is_none());
    // Classical here, or classical on the source.
    for (local, source) in [(vec![2], vec![]), (vec![], vec![2])] {
        let entry = assign_entry(local, source, Outcome::Accepted);
        assert_eq!(
            check_i12(&model, &there, 1, &[entry]).unwrap().invariant,
            "I12"
        );
    }
}

#[test]
fn i12_flags_a_quantum_day_rejection_without_refused() {
    let model = after_quantum_day();
    let mut there = empty(THERE);
    let entry = assign_entry(vec![2], vec![], Outcome::Rejected(Reject::QuantumDay));
    assert_eq!(
        check_i12(&model, &there, 1, std::slice::from_ref(&entry))
            .unwrap()
            .invariant,
        "I12"
    );
    let (_, id) = unassigned(1);
    there.inbound.insert(id, InboundDecision::Refused);
    assert!(check_i12(&model, &there, 1, &[entry]).is_none());
}

// ---- I13, I14 and I5 by retirement (0.4 SPEC 6.4) -----------------------------------------

/// A version-2 run on one domain, found among the first seeds: its domain accepts a
/// `Chain` algorithm, so that lanes of both kinds are delegated and used.
fn v2_run() -> RunResult {
    let seed = (1..)
        .find(|s| !hw_sim::v2_algorithms(*s, 1)[0].chains.is_empty())
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let r = run(
        seed,
        &Params {
            steps: 60,
            parties: 4,
            fault_rate_ppm: 0,
            domains: 1,
            genesis_version: 2,
        },
        &Config::default(),
        Arc::new(Canonical),
        dir.path(),
    );
    assert!(r.violations.is_empty(), "{:?}", r.violations);
    r
}

#[test]
fn i13_flags_an_unlisted_algorithm() {
    let r = v2_run();
    let genesis = r.genesis.clone().unwrap();
    let listed = genesis.params().unwrap();
    let mut model = Model::for_genesis(2, &genesis.canonical_bytes()).unwrap();
    for b in &r.batches {
        for e in &b.entries {
            model.observe(e.record_time, &e.envelope, e.outcome().unwrap());
        }
    }
    let found = |params: &DomainParams| {
        r.batches
            .iter()
            .find_map(|b| check_i13(params, &model, b))
            .map(|v| (v.invariant, v.detail))
    };
    assert_eq!(found(&listed), None);
    // Each of the four places: take the rows the run used off the genesis's list.
    type Take = fn(&mut DomainParams);
    let takes: [(Take, &str); 4] = [
        (|p| p.root_algs.clear(), "registered"),
        (|p| p.static_algs.clear(), "delegated"),
        (|p| p.chain_algs.clear(), "delegated"),
        (
            |p| {
                p.ordering_alg = match p.ordering_alg {
                    AlgId::OrderingMlDsa65 => AlgId::OrderingMlDsa87,
                    _ => AlgId::OrderingMlDsa65,
                }
            },
            "attested",
        ),
    ];
    for (take, what) in takes {
        let mut params = listed.clone();
        take(&mut params);
        let (invariant, detail) = found(&params).expect(what);
        assert_eq!(invariant, "I13");
        assert!(detail.contains(what), "{detail}");
    }
    // An entry authorized on a lane of an unlisted algorithm, delegated before.
    let mut params = listed.clone();
    params.chain_algs.clear();
    params.static_algs.clear();
    let used = r.batches.iter().filter(|b| {
        b.entries
            .iter()
            .all(|e| matches!(e.envelope, Envelope::Submission(_)))
    });
    let v = used
        .filter_map(|b| check_i13(&params, &model, b))
        .next()
        .expect("a batch of submissions");
    assert!(v.detail.contains("authorized"), "{v:?}");
}

/// A record the ledger is said to have accepted, retiring `affected` from `effective`.
fn retirement(affected: Vec<u8>, effective: u64) -> Envelope {
    Envelope::QuantumDay(QuantumDay {
        domain: DomainId([0; 32]),
        effective_record_time: effective,
        affected,
        nonce: [0; 16],
        approvals: vec![],
    })
}

#[test]
fn i14_flags_an_authorization_after_retirement() {
    let (r, mut m) = busy_run();
    let entries = accepted_chain_entries(&r, &m);
    assert!(check_i14(&m, 1, &entries).is_none());
    // A retirement still to come flags nothing; one already past flags the lane.
    m.observe(
        0,
        &retirement(vec![AlgId::P256.to_u8()], u64::MAX),
        Outcome::Accepted,
    );
    assert!(check_i14(&m, 1, &entries).is_none());
    m.observe(
        0,
        &retirement(vec![AlgId::P256.to_u8()], 1),
        Outcome::Accepted,
    );
    let v = check_i14(&m, 1, &entries).unwrap();
    assert_eq!(v.invariant, "I14");
}

/// A ledger that applies the retirement to the past too.
struct RetiresThePast;

impl Applier for RetiresThePast {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        state.retirement.insert(AlgId::P256, 0);
        state.retirement.insert(AlgId::Ed25519, 0);
        Canonical.apply(state, t, e)
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

#[test]
fn i14_flags_a_changed_outcome_on_replay() {
    let (r, _) = busy_run();
    let genesis = r.genesis.clone().unwrap();
    let mut batches = r.batches.clone();
    // The log ends with a record that retires the lanes' algorithm after every entry.
    let mut last = batches.last().unwrap().clone();
    let day = retirement(vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()], u64::MAX);
    last.entries = vec![Entry {
        record_time: last.header.last_time + 1,
        envelope: day,
        outcome: Outcome::Accepted.to_u8(),
    }];
    batches.push(last);
    assert!(check_i14_replay(&genesis, &r.config, &Canonical, &batches).is_none());
    let v = check_i14_replay(&genesis, &r.config, &RetiresThePast, &batches).unwrap();
    assert_eq!(v.invariant, "I14");
    // Without the retirement there is nothing for I14 to hold the replay to.
    batches.pop();
    assert!(check_i14_replay(&genesis, &r.config, &RetiresThePast, &batches).is_none());
}

/// The model of a version-2 domain accepting `chains`, with one accepted `Chain` lane of
/// each of `P256` and `P384`, and an accepted entry authorized on the lane of `alg`.
fn model_with_lanes(chains: &[AlgId]) -> (Model, impl Fn(AlgId, u64) -> Entry) {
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
        root_algs: vec![AlgId::MlDsa65.to_u8()],
        chain_algs: chains.iter().map(|a| a.to_u8()).collect(),
        static_algs: vec![AlgId::MlDsa44.to_u8()],
        created_at: 1,
    };
    let mut model = Model::for_genesis(2, &to_bytes(&genesis)).unwrap();
    let delegation = |alg: AlgId| Delegation {
        party: PartyId([1; 32]),
        domain: DomainId([0; 32]),
        kind: DelegationKind::Chain {
            alg: alg.to_u8(),
            c1: [alg.to_u8(); 32],
        },
        scope: Scope {
            templates: vec![],
            max_amount: None,
        },
        not_before: 0,
        not_after: u64::MAX,
        max_uses: 10,
        supersedes: None,
        nonce: [alg.to_u8(); 16],
        root_sig: vec![],
    };
    let mut lanes = BTreeMap::new();
    for alg in [AlgId::P256, AlgId::P384] {
        let d = delegation(alg);
        lanes.insert(
            alg,
            DelegationId(hw_crypto::hash::h(tags::DELEGATION, &d.signing_preimage())),
        );
        model.observe(1, &Envelope::Delegation(d), Outcome::Accepted);
    }
    let entry = move |alg: AlgId, record_time: u64| Entry {
        record_time,
        envelope: Envelope::Submission(new_submission(
            DomainId([0; 32]),
            SubmissionId([record_time as u8; 16]),
            u64::MAX,
            Command::Create {
                template: "Iou".into(),
                args: vec![],
            },
            vec![Authorization {
                party: PartyId([1; 32]),
                delegation_id: lanes[&alg],
                index: 1,
                pk: vec![1],
                c_next: [0; 32],
                sig: vec![],
            }],
        )),
        outcome: Outcome::Accepted.to_u8(),
    };
    (model, entry)
}

#[test]
fn i5_uses_retirement() {
    let both = [AlgId::P256, AlgId::P384];
    let (mut m, entry) = model_with_lanes(&both);
    let late = [entry(AlgId::P384, 100)];
    // A sunset of one algorithm is not a quantum day: the other's lane is fine.
    m.observe(
        2,
        &retirement(vec![AlgId::P256.to_u8()], 50),
        Outcome::Accepted,
    );
    assert!(check_i5(&m, 1, &late).is_none());
    assert_eq!(
        check_i14(&m, 1, &[entry(AlgId::P256, 100)])
            .unwrap()
            .invariant,
        "I14"
    );
    // Once every accepted classical algorithm is retired it is.
    m.observe(
        3,
        &retirement(vec![AlgId::P384.to_u8()], 80),
        Outcome::Accepted,
    );
    assert!(check_i5(&m, 1, &[entry(AlgId::P384, 79)]).is_none());
    assert_eq!(check_i5(&m, 1, &late).unwrap().invariant, "I5");
    // A domain that accepts no classical algorithm is past its quantum day from genesis.
    let (m, entry) = model_with_lanes(&[]);
    assert_eq!(
        check_i5(&m, 1, &[entry(AlgId::P256, 2)]).unwrap().invariant,
        "I5"
    );
}
