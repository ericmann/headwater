// SPDX-License-Identifier: Apache-2.0

//! The simulation must catch a deliberately broken ledger. Each applier below wraps the
//! canonical one and is installed on the sequencer and on every participant, so the replicas
//! agree with one another and only the invariants and the oracle can see the fault.

mod common;

use common::{first_failure, run_seeds};
use hw_contracts::iou::IouArgs;
use hw_crypto::registry::root_scheme;
use hw_ledger::build::{
    DelegationParams, approve_domain_link, approve_quantum_day, assign_command, new_delegation,
    new_domain_link, new_quantum_day, unassign_command,
};
use hw_ledger::hashes::{genesis_id, reassignment_id};
use hw_ledger::state::State;
use hw_ledger::{Applier, Canonical};
use hw_participant::{LaneKind, LaneRequest};
use hw_sim::invariants::{check_i9, check_i12};
use hw_sim::runner::Violation;
use hw_sim::{Model, Params, World, check_batch, check_replay, run, v2_algorithms};
use hw_types::alg::AlgId;
use hw_types::batch::{Batch, Evidence};
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::ids::{DelegationId, DomainId, PartyId, ReassignmentId};
use hw_types::records::{Command, DelegationKind, Envelope, Inbound, Scope};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

/// (1) Accepts a spent key: a submission the canonical ledger refuses with
/// `E_COMMITMENT_MISMATCH` is reported `Accepted` when it reveals a key whose index the lane
/// has already consumed. Nothing is applied for it.
struct AcceptsSpentKey;

impl Applier for AcceptsSpentKey {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        let canonical = Canonical.apply(state, t, e);
        if canonical == Outcome::Rejected(Reject::CommitmentMismatch)
            && let Envelope::Submission(s) = e
        {
            let spent = s.authorizations.iter().any(|a| {
                state.lanes.get(&a.delegation_id).is_some_and(|lane| {
                    matches!(lane.delegation.kind, DelegationKind::Chain { .. })
                        && a.index <= lane.state.uses
                })
            });
            if spent {
                return Outcome::Accepted;
            }
        }
        canonical
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// (2) Skips a revocation: a revocation the canonical ledger would accept is reported
/// `Accepted` and not applied, so the lane stays open.
struct SkipsRevocation;

impl Applier for SkipsRevocation {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        if matches!(e, Envelope::Revocation(_)) {
            let mut scratch = state.clone();
            if Canonical.apply(&mut scratch, t, e) == Outcome::Accepted {
                return Outcome::Accepted;
            }
        }
        Canonical.apply(state, t, e)
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// (3) Mis-reports a digest: one bit of the contract-store digest is flipped.
struct MisreportsDigest;

impl Applier for MisreportsDigest {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        Canonical.apply(state, t, e)
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        let mut d = Canonical.state_digest(state);
        d[31] ^= 0x80;
        d
    }
}

#[test]
fn a_ledger_that_accepts_a_spent_key_is_caught() {
    let results = run_seeds(Arc::new(AcceptsSpentKey), true);
    let (seed, invariant) = first_failure(&results).expect("the sabotage was not caught");
    println!("first failing seed {seed}: {invariant}");
    assert!(
        matches!(invariant.as_str(), "I2" | "I7"),
        "seed {seed} reported {invariant}"
    );
}

#[test]
fn a_ledger_that_skips_a_revocation_is_caught() {
    let results = run_seeds(Arc::new(SkipsRevocation), true);
    let (seed, invariant) = first_failure(&results).expect("the sabotage was not caught");
    println!("first failing seed {seed}: {invariant}");
    assert_eq!(invariant, "I7", "seed {seed}");
}

#[test]
fn a_ledger_that_misreports_the_digest_is_caught() {
    let results = run_seeds(Arc::new(MisreportsDigest), true);
    let (seed, invariant) = first_failure(&results).expect("the sabotage was not caught");
    println!("first failing seed {seed}: {invariant}");
    assert_eq!(invariant, "I1", "seed {seed}");
}

#[test]
fn the_canonical_ledger_passes_the_same_seeds() {
    let results = run_seeds(Arc::new(Canonical), false);
    assert_eq!(results.len(), common::SEEDS.len());
    for r in &results {
        assert!(
            r.violations.is_empty(),
            "seed {}: {:?}",
            r.seed,
            r.violations
        );
    }
}

// ---- three domains: the invariants that look across them (SPEC 6.6) ----------------------

/// The reassignment an `Assign` presents to this domain.
fn presented(state: &State, e: &Envelope) -> Option<ReassignmentId> {
    let Envelope::Submission(s) = e else {
        return None;
    };
    let Command::Assign { contract, evidence } = &s.command else {
        return None;
    };
    Some(reassignment_id(
        &evidence.header.domain,
        &state.domain,
        &contract.id,
        evidence.entry.record_time,
    ))
}

/// Skips PROTO 15.2 step 3: forgets what it decided before applying an `Assign`.
struct SkipsAssignStep3;

impl Applier for SkipsAssignStep3 {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        let Some(id) = presented(state, e) else {
            return Canonical.apply(state, t, e);
        };
        let before = state.inbound.remove(&id);
        let outcome = Canonical.apply(state, t, e);
        if let Some(decision) = before {
            state.inbound.entry(id).or_insert(decision);
        }
        outcome
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// Skips PROTO 15.2 step 6: applies an `Assign` with the quantum day and the link's
/// policy put aside.
struct SkipsAssignStep6;

impl Applier for SkipsAssignStep6 {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        if presented(state, e).is_none() {
            return Canonical.apply(state, t, e);
        }
        let day = std::mem::take(&mut state.retirement);
        let policies: Vec<(DomainId, Inbound)> =
            state.links.iter().map(|(d, l)| (*d, l.inbound)).collect();
        for link in state.links.values_mut() {
            link.inbound = Inbound::Any;
        }
        let outcome = Canonical.apply(state, t, e);
        state.retirement = day;
        for (domain, inbound) in policies {
            if let Some(link) = state.links.get_mut(&domain) {
                link.inbound = inbound;
            }
        }
        outcome
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// Reclaims on any rejection: any proven `Assign` that was not accepted brings the
/// contract home.
struct ReclaimsOnAnyRejection;

impl Applier for ReclaimsOnAnyRejection {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        let canonical = Canonical.apply(state, t, e);
        if canonical != Outcome::Rejected(Reject::BadEvidence) {
            return canonical;
        }
        let Envelope::Submission(s) = e else {
            return canonical;
        };
        let Command::Reclaim { evidence } = &s.command else {
            return canonical;
        };
        let Envelope::Submission(assign) = &evidence.entry.envelope else {
            return canonical;
        };
        let Command::Assign {
            contract,
            evidence: unassign,
        } = &assign.command
        else {
            return canonical;
        };
        let id = reassignment_id(
            &unassign.header.domain,
            &evidence.header.domain,
            &contract.id,
            unassign.entry.record_time,
        );
        match state.outbound.remove(&id) {
            Some(c) if evidence.entry.outcome != 0 => {
                state.contracts.insert(c.id, c);
                Outcome::Accepted
            }
            Some(c) => {
                state.outbound.insert(id, c);
                canonical
            }
            None => canonical,
        }
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// A three-domain run of `seed` under `applier`: what the runner itself reports first.
fn network_run(seed: u64, steps: u64, applier: Arc<dyn Applier>) -> Option<String> {
    let dir = tempfile::tempdir().unwrap();
    let params = Params {
        steps,
        parties: 3,
        fault_rate_ppm: 40_000,
        domains: 3,
        genesis_version: 1,
    };
    let r = run(seed, &params, &Config::default(), applier, dir.path());
    r.violations.first().map(|v| v.invariant.clone())
}

/// A targeted workload: one party, registered and given lanes on three linked domains,
/// holding an `Iou` it issued to itself on the first.
struct Script {
    world: World,
    ids: Vec<DomainId>,
    party: PartyId,
    chain: Vec<DelegationId>,
    pq: Vec<DelegationId>,
    iou: Contract,
    _dir: tempfile::TempDir,
}

impl Script {
    fn settle(&mut self) {
        self.world.advance_ms(10);
        for d in 0..3 {
            self.world.tick_in(d).unwrap();
        }
        self.world.sync_all().unwrap();
    }

    fn new(applier: Arc<dyn Applier>) -> Script {
        let dir = tempfile::tempdir().unwrap();
        let mut world =
            World::with_domains(9, Config::default(), 1, 3, applier, dir.path()).unwrap();
        let ids: Vec<DomainId> = (0..3).map(|d| genesis_id(world.genesis_of(d))).collect();
        let party = world.node_in(0, 0).create_party("A").unwrap();
        let registration = world.node_in(0, 0).registration_bytes(&party).unwrap();
        for d in 1..3 {
            world
                .node_in(0, d)
                .relay_registration(&registration)
                .unwrap();
        }
        let mut script = Script {
            world,
            ids,
            party,
            chain: Vec::new(),
            pq: Vec::new(),
            iou: Contract {
                id: Default::default(),
                template: String::new(),
                args: Vec::new(),
                signatories: Default::default(),
                observers: Default::default(),
                created_at: 0,
            },
            _dir: dir,
        };
        script.settle();
        for d in 0..3 {
            for kind in [LaneKind::Chain, LaneKind::Static] {
                let request = LaneRequest {
                    count: 1,
                    kind: Some(kind),
                    ..LaneRequest::default()
                };
                let lane = script
                    .world
                    .node_in(0, d)
                    .create_lanes(party, request)
                    .unwrap()[0];
                match kind {
                    LaneKind::Chain => script.chain.push(lane),
                    LaneKind::Static => script.pq.push(lane),
                }
            }
            for peer in (0..3).filter(|p| *p != d) {
                let mut link = new_domain_link(
                    script.ids[d],
                    script.world.genesis_of(peer).v1().unwrap().clone(),
                    Inbound::Any,
                    true,
                    [(d * 3 + peer) as u8; 16],
                );
                for (i, keys) in (0..2).zip(script.world.governance_of(d)) {
                    approve_domain_link(&mut link, i, keys);
                }
                script.send(d, Envelope::DomainLink(link));
            }
        }
        script.settle();
        let create = Command::Create {
            template: "Iou".into(),
            args: IouArgs {
                issuer: party,
                owner: party,
                amount: 5,
            }
            .to_bytes(),
        };
        let lane = script.chain[0];
        script.command(0, lane, create);
        script.iou = script
            .world
            .node_in(0, 0)
            .contracts(None, None)
            .first()
            .unwrap()
            .clone();
        script
    }

    fn send(&mut self, d: usize, envelope: Envelope) {
        self.world
            .sequencer_of(d)
            .lock()
            .unwrap()
            .submit_bytes(&to_bytes(&envelope), false)
            .unwrap();
    }

    /// Submit on `lane` of domain `d`, order it and return its evidence.
    fn command(&mut self, d: usize, lane: DelegationId, command: Command) -> Evidence {
        let party = self.party;
        let id = self
            .world
            .node_in(0, d)
            .submit_command(party, command, Vec::new(), None, Some(lane))
            .unwrap();
        self.settle();
        self.world.node_in(0, d).evidence(&id).unwrap()
    }

    fn unassign(&mut self, from: usize, to: usize) -> Evidence {
        let lane = self.chain[from];
        let command = unassign_command(&self.iou, self.ids[to]);
        self.command(from, lane, command)
    }

    fn states(&mut self) -> Vec<State> {
        (0..3)
            .map(|d| self.world.node_in(0, d).state().clone())
            .collect()
    }
}

#[test]
fn a_ledger_that_skips_assign_step_3_trips_i9() {
    // The contract goes from the first domain to the second and on to the third; then
    // the first assign is presented to the second again.
    for (applier, caught) in [
        (Arc::new(Canonical) as Arc<dyn Applier>, false),
        (Arc::new(SkipsAssignStep3), true),
    ] {
        let mut s = Script::new(applier);
        let first = s.unassign(0, 1);
        let assign = assign_command(s.iou.clone(), first);
        let lane = s.chain[1];
        s.command(1, lane, assign.clone());
        let second = s.unassign(1, 2);
        let onward = assign_command(s.iou.clone(), second);
        let lane = s.chain[2];
        s.command(2, lane, onward);
        let lane = s.chain[1];
        s.command(1, lane, assign);
        let states = s.states();
        let found = check_i9(&states.iter().collect::<Vec<_>>());
        assert_eq!(found.map(|v| v.invariant), caught.then(|| "I9".to_string()));
    }
    // And the runner itself sees the broken ledger (as a doubled amount first).
    let seen = network_run(1, 150, Arc::new(SkipsAssignStep3));
    assert!(
        matches!(seen.as_deref(), Some("I9" | "I11")),
        "the runner reported {seen:?}"
    );
}

#[test]
fn a_ledger_that_skips_assign_step_6_trips_i12() {
    for (applier, caught) in [
        (Arc::new(Canonical) as Arc<dyn Applier>, false),
        (Arc::new(SkipsAssignStep6), true),
    ] {
        let mut s = Script::new(applier);
        let unassign = s.unassign(0, 1);
        // The target's quantum day takes effect between the unassign and the assign.
        let now = s.world.node_in(0, 1).now_micros();
        let effective = now + Config::default().quantum_day.min_notice_ms * 1000 + 100_000;
        let affected = vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()];
        let approvals = (0..2)
            .zip(s.world.governance_of(1))
            .map(|(i, keys)| {
                approve_quantum_day(i, keys, s.ids[1], effective, affected.clone(), [9; 16])
            })
            .collect();
        let day = new_quantum_day(s.ids[1], effective, affected, [9; 16], approvals);
        s.send(1, Envelope::QuantumDay(day));
        s.settle();
        s.world
            .advance_ms(Config::default().quantum_day.min_notice_ms + 200);
        // A post-quantum assign of the classically authorized unassign.
        let assign = assign_command(s.iou.clone(), unassign);
        let lane = s.pq[1];
        let party = s.party;
        s.world
            .node_in(0, 1)
            .submit_command(party, assign, Vec::new(), None, Some(lane))
            .unwrap();
        s.settle();
        let mut model = Model::new();
        let state = s.world.node_in(0, 1).state().clone();
        let mut found = None;
        for batch in s.world.batches_of(1) {
            for e in &batch.entries {
                model.observe(e.record_time, &e.envelope, e.outcome().unwrap());
            }
            found = found.or(check_i12(
                &model,
                &state,
                batch.header.height,
                &batch.entries,
            ));
        }
        assert_eq!(
            found.map(|v| v.invariant),
            caught.then(|| "I12".to_string())
        );
    }
}

#[test]
fn a_ledger_that_reclaims_on_any_rejection_trips_i10() {
    let seen = network_run(34, 150, Arc::new(ReclaimsOnAnyRejection));
    assert_eq!(seen.as_deref(), Some("I10"));
    assert_eq!(network_run(34, 150, Arc::new(Canonical)), None);
}

// ---- the algorithm set (0.4 SPEC 6.4) ----------------------------------------------------

/// Skips the `E_ALGORITHM` check: a delegation of an unlisted algorithm is reported
/// `Accepted`.
struct SkipsAlgorithmCheck;

impl Applier for SkipsAlgorithmCheck {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        let canonical = Canonical.apply(state, t, e);
        if matches!(e, Envelope::Delegation(_)) && canonical == Outcome::Rejected(Reject::Algorithm)
        {
            return Outcome::Accepted;
        }
        canonical
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// Treats a sunset of one algorithm as retiring every classical algorithm.
struct RetiresAllOnASunset;

impl Applier for RetiresAllOnASunset {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        let outcome = Canonical.apply(state, t, e);
        if let Envelope::QuantumDay(q) = e
            && outcome == Outcome::Accepted
        {
            for alg in state.params.classical_algs() {
                state.retirement.insert(alg, q.effective_record_time);
            }
        }
        outcome
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// Ignores retirement: everything but a quantum-day record is applied as if no algorithm
/// had a retirement time.
struct IgnoresRetirement;

impl Applier for IgnoresRetirement {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        if matches!(e, Envelope::QuantumDay(_)) {
            return Canonical.apply(state, t, e);
        }
        let times = std::mem::take(&mut state.retirement);
        let outcome = Canonical.apply(state, t, e);
        state.retirement = times;
        outcome
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// Changes the past: once any replica has taken a retirement, a replay that has not yet
/// reached it refuses what was accepted under the algorithm. A replica that already holds
/// the retirement is left to the canonical ledger, so a live run looks as it should.
#[derive(Default)]
struct RetiresTheLogBehindIt {
    seen: Mutex<BTreeSet<u8>>,
}

impl Applier for RetiresTheLogBehindIt {
    fn apply(&self, state: &mut State, t: u64, e: &Envelope) -> Outcome {
        let mut seen = self.seen.lock().unwrap();
        if let Envelope::Submission(s) = e {
            let past = s.authorizations.iter().any(|a| {
                state.lanes.get(&a.delegation_id).is_some_and(|lane| {
                    let alg = match lane.delegation.kind {
                        DelegationKind::Chain { alg, .. } => alg,
                        DelegationKind::Static { alg, .. } => alg,
                    };
                    seen.contains(&alg) && !state.retirement.keys().any(|k| k.to_u8() == alg)
                })
            });
            if past {
                return Outcome::Rejected(Reject::Algorithm);
            }
        }
        let outcome = Canonical.apply(state, t, e);
        if let Envelope::QuantumDay(q) = e
            && outcome == Outcome::Accepted
        {
            seen.extend(q.affected.iter().copied());
        }
        outcome
    }

    fn state_digest(&self, state: &State) -> [u8; 32] {
        Canonical.state_digest(state)
    }
}

/// A targeted workload on one version-2 domain that accepts at least two `Chain`
/// algorithms: one registered party. Returns the world, the party and those rows.
fn v2_script(applier: Arc<dyn Applier>) -> (World, PartyId, Vec<AlgId>, tempfile::TempDir) {
    let seed = (1..)
        .find(|s| v2_algorithms(*s, 1)[0].chains.len() >= 2)
        .unwrap();
    let chosen = v2_algorithms(seed, 1).remove(0);
    let dir = tempfile::tempdir().unwrap();
    let mut world =
        World::with_version(seed, Config::default(), 1, 1, 2, applier, dir.path()).unwrap();
    let party = world
        .node(0)
        .create_party_with("A", Some(chosen.shared_root))
        .unwrap();
    settle_one(&mut world);
    (world, party, chosen.chains, dir)
}

fn settle_one(world: &mut World) {
    world.advance_ms(10);
    world.tick().unwrap();
    world.sync_all().unwrap();
}

/// The first violation `check` finds over the batches of a one-domain world, with the
/// model having observed each batch before it.
fn first_found(
    world: &World,
    check: impl Fn(&Model, &Batch) -> Option<Violation>,
) -> Option<String> {
    let genesis = world.genesis();
    let mut model = Model::for_genesis(genesis.version(), &genesis.canonical_bytes()).unwrap();
    world.batches().iter().find_map(|batch| {
        for e in &batch.entries {
            model.observe(e.record_time, &e.envelope, e.outcome().unwrap());
        }
        check(&model, batch).map(|v| v.invariant)
    })
}

/// A sunset of `alg` alone, so that no quantum day comes of it, effective after the
/// notice period. Returns the notice in milliseconds.
fn sunset(world: &mut World, alg: AlgId) -> u64 {
    let notice = Config::default().quantum_day.min_notice_ms;
    let domain = world.node(0).state().domain;
    let effective = world.node(0).now_micros() + notice * 1000 + 100_000;
    let affected = vec![alg.to_u8()];
    let approvals = (0..2)
        .zip(world.governance())
        .map(|(i, keys)| approve_quantum_day(i, keys, domain, effective, affected.clone(), [9; 16]))
        .collect();
    let day = new_quantum_day(domain, effective, affected, [9; 16], approvals);
    world
        .sequencer()
        .lock()
        .unwrap()
        .submit_bytes(&to_bytes(&Envelope::QuantumDay(day)), false)
        .unwrap();
    settle_one(world);
    notice
}

/// Submit an `Iou` the party issues to itself on `lane`; the next tick orders it.
fn create_iou(world: &mut World, party: PartyId, lane: DelegationId) {
    let create = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: party,
            owner: party,
            amount: 5,
        }
        .to_bytes(),
    };
    world
        .node(0)
        .submit_command(party, create, Vec::new(), None, Some(lane))
        .unwrap();
}

#[test]
fn a_ledger_that_skips_e_algorithm_trips_i13() {
    for (applier, caught) in [
        (Arc::new(Canonical) as Arc<dyn Applier>, false),
        (Arc::new(SkipsAlgorithmCheck), true),
    ] {
        let (mut world, party, _, _dir) = v2_script(applier);
        // A `Chain` lane of a root row, which no genesis lists for lanes.
        let root = world.node(0).keystore().root(&party).unwrap();
        let scheme = root_scheme(AlgId::from_u8(root.alg).unwrap()).unwrap();
        let keys = scheme.keygen(&root.seed).unwrap();
        let domain = world.node(0).state().domain;
        let delegation = new_delegation(
            scheme,
            &keys,
            DelegationParams {
                party,
                domain,
                kind: DelegationKind::Chain {
                    alg: AlgId::MlDsa65.to_u8(),
                    c1: [3; 32],
                },
                scope: Scope {
                    templates: vec![],
                    max_amount: None,
                },
                not_before: 0,
                not_after: u64::MAX,
                max_uses: 1,
                supersedes: None,
                nonce: [4; 16],
            },
        );
        world
            .node(0)
            .submit_envelope(&Envelope::Delegation(delegation))
            .unwrap();
        settle_one(&mut world);
        let params = world.genesis().params().unwrap();
        let found = first_found(&world, |model, batch| check_batch(&params, model, batch));
        assert_eq!(found, caught.then(|| "I13".to_string()));
    }
}

#[test]
fn a_ledger_that_retires_all_on_a_sunset_trips_i7() {
    // Version-2 runs of the fixed list, in order, until one sees the broken ledger.
    let params = Params {
        steps: common::TEST_STEPS * 2,
        parties: 3,
        fault_rate_ppm: 0,
        domains: 1,
        genesis_version: 2,
    };
    let mut seen = None;
    for seed in common::V2_SEEDS {
        let dir = tempfile::tempdir().unwrap();
        let r = run(
            seed,
            &params,
            &Config::default(),
            Arc::new(RetiresAllOnASunset),
            dir.path(),
        );
        if let Some(v) = r.violations.first() {
            seen = Some((seed, v.invariant.clone()));
            break;
        }
    }
    let (seed, invariant) = seen.expect("the sabotage was not caught");
    println!("first failing seed {seed}: {invariant}");
    assert_eq!(invariant, "I7", "seed {seed}");
    // The canonical ledger passes that run.
    let dir = tempfile::tempdir().unwrap();
    let clean = run(
        seed,
        &params,
        &Config::default(),
        Arc::new(Canonical),
        dir.path(),
    );
    assert!(clean.violations.is_empty(), "{:?}", clean.violations);
}

#[test]
fn a_ledger_that_ignores_retirement_trips_i14() {
    for (applier, caught) in [
        (Arc::new(Canonical) as Arc<dyn Applier>, false),
        (Arc::new(IgnoresRetirement), true),
    ] {
        let (mut world, party, chains, _dir) = v2_script(applier);
        let request = LaneRequest {
            count: 1,
            kind: Some(LaneKind::Chain),
            alg: Some(chains[0]),
            ..LaneRequest::default()
        };
        let lane = world.node(0).create_lanes(party, request).unwrap()[0];
        settle_one(&mut world);
        let notice = sunset(&mut world, chains[0]);
        world.advance_ms(notice + 200);
        create_iou(&mut world, party, lane);
        settle_one(&mut world);
        let params = world.genesis().params().unwrap();
        let found = first_found(&world, |model, batch| check_batch(&params, model, batch));
        assert_eq!(found, caught.then(|| "I14".to_string()));
    }
}

#[test]
fn a_ledger_that_changes_an_outcome_accepted_before_a_retirement_trips_i14_on_replay() {
    for (applier, caught) in [
        (Arc::new(Canonical) as Arc<dyn Applier>, false),
        (Arc::new(RetiresTheLogBehindIt::default()), true),
    ] {
        let (mut world, party, chains, _dir) = v2_script(applier.clone());
        let request = LaneRequest {
            count: 1,
            kind: Some(LaneKind::Chain),
            alg: Some(chains[0]),
            ..LaneRequest::default()
        };
        let lane = world.node(0).create_lanes(party, request).unwrap()[0];
        settle_one(&mut world);
        // Accepted before the retirement is even recorded.
        create_iou(&mut world, party, lane);
        settle_one(&mut world);
        sunset(&mut world, chains[0]);
        let batches = world.batches();
        assert!(
            batches
                .iter()
                .flat_map(|b| &b.entries)
                .all(|e| e.outcome() == Some(Outcome::Accepted)),
            "the live run is clean"
        );
        let found = check_replay(world.genesis(), world.config(), &*applier, &batches);
        assert_eq!(
            found.map(|v| v.invariant),
            caught.then(|| "I14".to_string())
        );
    }
}
