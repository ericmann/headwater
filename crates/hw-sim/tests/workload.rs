// SPDX-License-Identifier: Apache-2.0

mod common;

use hw_contracts::iou::IouArgs;
use hw_contracts::proposal::Action;
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_crypto::registry::root_scheme;
use hw_crypto::traits::KeyPair;
use hw_ledger::Canonical;
use hw_ledger::build::{
    DelegationParams, first_commitment, id_of, new_delegation, new_registration, party_of,
};
use hw_sim::{
    Directory, Expect, Generator, LaneKind, Model, Params, RunResult, SimRng, Step, StepKind,
    contract_id, expect, run,
};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{
    Authorization, Command, DelegationKind, Envelope, QuantumDay, Scope, Submission,
};
use hw_types::reject::Reject;
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

const DOMAIN: DomainId = DomainId([7; 32]);
/// The simulated time the scenarios are built at, in microseconds.
const NOW: u64 = 5_000_000_000;
const SECOND: u64 = 1_000_000;

fn ok() -> hw_types::reject::Outcome {
    hw_types::reject::Outcome::Accepted
}

struct Fixture {
    model: Model,
    dir: Directory,
    parties: Vec<PartyId>,
    keys: Vec<KeyPair>,
    sid: u8,
}

impl Fixture {
    fn new(parties: usize) -> Fixture {
        let scheme = root_scheme(AlgId::MlDsa65).unwrap();
        let mut f = Fixture {
            model: Model::new(),
            dir: Directory::new(3),
            parties: Vec::new(),
            keys: Vec::new(),
            sid: 0,
        };
        f.dir.set_now(NOW);
        for i in 0..parties {
            let keys = scheme
                .keygen(&vec![i as u8 + 1; scheme.seed_len()])
                .unwrap();
            let id = party_of(scheme, &keys);
            f.model.observe(
                1,
                &Envelope::PartyRegistration(new_registration(scheme, &keys, "p")),
                ok(),
            );
            f.dir.assign(id, i % 3);
            f.parties.push(id);
            f.keys.push(keys);
        }
        f
    }

    /// An accepted delegation for party `i`.
    fn lane(
        &mut self,
        i: usize,
        kind: LaneKind,
        nonce: u8,
        not_after: u64,
        supersedes: Option<DelegationId>,
    ) -> DelegationId {
        let scheme = root_scheme(AlgId::MlDsa65).unwrap();
        let d = new_delegation(
            scheme,
            &self.keys[i],
            DelegationParams {
                party: self.parties[i],
                domain: DOMAIN,
                kind: match kind {
                    LaneKind::Chain => DelegationKind::Chain {
                        alg: AlgId::P256.to_u8(),
                        c1: first_commitment(AlgId::P256, &[nonce; 32]),
                    },
                    LaneKind::Static => DelegationKind::Static {
                        alg: AlgId::MlDsa44.to_u8(),
                        pk: vec![nonce; 4],
                    },
                },
                scope: Scope {
                    templates: vec![],
                    max_amount: None,
                },
                not_before: 0,
                not_after,
                max_uses: 10_000,
                supersedes,
                nonce: [nonce; 16],
            },
        );
        let id = id_of(&d);
        self.model.observe(2, &Envelope::Delegation(d), ok());
        id
    }

    /// An accepted submission by party `i` on `lane`.
    fn submit(&mut self, i: usize, lane: DelegationId, command: Command) -> SubmissionId {
        self.sid += 1;
        let sid = SubmissionId([self.sid; 16]);
        let auths = vec![Authorization {
            party: self.parties[i],
            delegation_id: lane,
            index: 1,
            pk: vec![1],
            c_next: [self.sid; 32],
            sig: vec![2],
        }];
        self.model.observe(
            3,
            &Envelope::Submission(Submission {
                domain: DOMAIN,
                submission_id: sid,
                max_sequencing_time: NOW,
                command,
                authorizations: auths,
            }),
            ok(),
        );
        sid
    }

    fn iou(&mut self, issuer: usize, owner: usize, lane: DelegationId, amount: u64) -> ContractId {
        let args = IouArgs {
            issuer: self.parties[issuer],
            owner: self.parties[owner],
            amount,
        }
        .to_bytes();
        let sid = self.submit(
            issuer,
            lane,
            Command::Create {
                template: "Iou".into(),
                args,
            },
        );
        contract_id(&sid, 0)
    }
}

/// Four hosted parties, each with two open chain lanes (the first used once), plus a
/// pinned lane that expired, a revoked lane, an `Iou`, a treasury and a proposal.
fn rich() -> Fixture {
    let mut f = Fixture::new(4);
    let far = NOW + 3_600 * SECOND;
    let mut chains = Vec::new();
    for i in 0..4 {
        let first = f.lane(i, LaneKind::Chain, 10 + i as u8, far, None);
        let second = f.lane(i, LaneKind::Chain, 20 + i as u8, far, None);
        chains.push((first, second));
    }
    // A pinned lane whose window has passed, and a lane that was revoked.
    let pinned = f.lane(0, LaneKind::Chain, 30, NOW - SECOND, None);
    f.dir.mark_pinned(pinned);
    let old = f.lane(1, LaneKind::Chain, 31, far, None);
    f.lane(1, LaneKind::Chain, 32, far, Some(old));
    // A used link on every first lane, so a spent key exists.
    let iou = f.iou(0, 1, chains[0].0, 100);
    for (i, (first, _)) in chains.iter().enumerate().skip(1) {
        f.iou(i, 0, *first, 5);
    }
    let _ = iou;
    // A treasury with party 0 as the treasury party and 1 to 3 as members, one proposal.
    let create = Command::Create {
        template: "Treasury".into(),
        args: TreasuryArgs {
            treasury_party: f.parties[0],
            members: vec![f.parties[1], f.parties[2], f.parties[3]],
            threshold: 2,
            label: "t".into(),
        }
        .to_bytes(),
    };
    let sid = f.submit(0, chains[0].1, create);
    let treasury = contract_id(&sid, 0);
    let propose = Command::Exercise {
        contract_id: treasury,
        choice: "Propose".into(),
        args: ProposeArgs {
            member: f.parties[1],
            action: Action::IssueIou {
                owner: f.parties[2],
                amount: 9,
            },
            expires_at: NOW + 3_600 * SECOND,
        }
        .to_bytes(),
    };
    f.submit(1, chains[1].1, propose);
    f
}

/// The same, with a quantum day already effective and one Static lane per party.
fn after_cutover() -> Fixture {
    let mut f = rich();
    f.model.observe(
        4,
        &Envelope::QuantumDay(QuantumDay {
            domain: DOMAIN,
            effective_record_time: NOW - SECOND,
            affected: vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()],
            nonce: [1; 16],
            approvals: vec![],
        }),
        ok(),
    );
    for i in 0..4 {
        f.lane(
            i,
            LaneKind::Static,
            40 + i as u8,
            NOW + 3_600 * SECOND,
            None,
        );
    }
    f
}

fn run_steps(seed: u64, f: &Fixture, n: usize) -> Vec<Step> {
    let config = Config::default();
    let mut rng = SimRng::new(seed, 100);
    let mut g = Generator::new(&mut rng, &config);
    (0..n)
        .filter_map(|_| g.next_step(&mut rng, &f.model, &f.dir))
        .collect()
}

#[test]
fn generator_is_deterministic_for_a_seed() {
    let f = rich();
    for seed in 0..8 {
        assert_eq!(
            run_steps(seed, &f, 80),
            run_steps(seed, &f, 80),
            "seed {seed}"
        );
    }
    assert_ne!(run_steps(1, &f, 80), run_steps(2, &f, 80));
    // Whether a run plans a quantum day is decided when the generator is made.
    let config = Config::default();
    let plans: BTreeSet<bool> = (0..64)
        .map(|s| Generator::new(&mut SimRng::new(s, 100), &config).plans_a_quantum_day())
        .collect();
    assert_eq!(plans.len(), 2, "some runs plan one and some do not");
}

#[test]
fn only_possible_steps_are_generated() {
    // Nothing exists yet: only a registration and malformed bytes are possible.
    let empty = Fixture::new(0);
    for seed in 0..16 {
        for step in run_steps(seed, &empty, 40) {
            assert!(
                matches!(
                    step.kind(),
                    StepKind::RegisterParty | StepKind::MalformedBytes
                ),
                "{step:?}"
            );
        }
    }

    // Parties with lanes but no Iou, treasury or proposal.
    let mut f = Fixture::new(3);
    for i in 0..3 {
        f.lane(i, LaneKind::Chain, 10 + i as u8, NOW + 3_600 * SECOND, None);
    }
    for seed in 0..16 {
        for step in run_steps(seed, &f, 60) {
            assert!(
                !matches!(
                    step.kind(),
                    StepKind::Transfer
                        | StepKind::Redeem
                        | StepKind::Propose
                        | StepKind::Approve
                        | StepKind::Execute
                        | StepKind::WrongParty
                        | StepKind::ClassicalAfterCutover
                        | StepKind::ExpiredWindow
                        | StepKind::RevokedLane
                        | StepKind::SpentKey
                ),
                "{step:?}"
            );
        }
    }

    // In the rich state every step names things that exist and are usable.
    let f = rich();
    for seed in 0..16 {
        for step in run_steps(seed, &f, 80) {
            match &step {
                Step::Transfer {
                    actor, contract, ..
                }
                | Step::Redeem { actor, contract } => {
                    assert!(
                        f.model
                            .ious()
                            .iter()
                            .any(|i| i.id == *contract && i.owner == *actor)
                    );
                }
                Step::Approve { proposal, member } => {
                    assert!(f.model.proposals().iter().any(|(id, _)| id == proposal));
                    assert!(f.parties.contains(member));
                }
                Step::Propose { treasury, .. } => {
                    assert!(f.model.treasuries().iter().any(|(id, _)| id == treasury));
                }
                Step::RevokeLane { party, lane } => {
                    assert_eq!(f.model.lane(lane).unwrap().party, *party);
                }
                Step::TreasuryCreate {
                    treasury_party,
                    members,
                    threshold,
                } => {
                    assert!(!members.contains(treasury_party));
                    assert!((2..=3).contains(&members.len()));
                    assert!(*threshold >= 1 && *threshold as usize <= members.len());
                }
                _ => {}
            }
        }
    }
}

#[test]
fn every_step_kind_appears_across_the_test_seeds() {
    let mut seen: BTreeSet<StepKind> = BTreeSet::new();
    let states = [rich(), after_cutover()];
    // A quantum day is scheduled only after some steps, in the runs that plan one.
    let config = Config::default();
    for seed in 0..48 {
        for f in &states {
            let mut rng = SimRng::new(seed, 100);
            let mut g = Generator::new(&mut rng, &config);
            for _ in 0..160 {
                if let Some(step) = g.next_step(&mut rng, &f.model, &f.dir) {
                    seen.insert(step.kind());
                }
            }
        }
    }
    let missing: Vec<StepKind> = StepKind::LOCAL
        .into_iter()
        .filter(|k| !seen.contains(k))
        .collect();
    assert!(missing.is_empty(), "never generated: {missing:?}");
}

#[test]
fn quantum_day_is_scheduled_at_most_once_per_run() {
    let f = rich();
    let config = Config::default();
    let mut planned_runs = 0;
    for seed in 0..32 {
        let mut rng = SimRng::new(seed, 100);
        let mut g = Generator::new(&mut rng, &config);
        let plans = g.plans_a_quantum_day();
        planned_runs += usize::from(plans);
        let mut scheduled = 0;
        for _ in 0..400 {
            if let Some(Step::ScheduleQuantumDay {
                effective,
                issued_at,
                notice_micros,
            }) = g.next_step(&mut rng, &f.model, &f.dir)
            {
                scheduled += 1;
                assert!(
                    effective >= issued_at + notice_micros,
                    "the notice is honoured"
                );
            }
        }
        assert!(scheduled <= 1, "seed {seed} scheduled {scheduled}");
        assert_eq!(scheduled == 1, plans, "seed {seed}");
    }
    assert!(planned_runs > 0);
}

#[test]
fn oracle_expectations_follow_the_protocol() {
    let f = rich();
    let ious = f.model.ious();
    let iou = ious
        .iter()
        .find(|i| i.owner == f.parties[1])
        .unwrap()
        .clone();
    let proposal = f.model.proposals()[0].0;
    let treasury = f.model.treasuries()[0].0;
    let lane = *f.model.lanes_of(&f.parties[0])[0].0.as_bytes();
    let lane = DelegationId(lane);
    let missing = ContractId([0xEE; 32]);
    let p = &f.parties;

    let table: Vec<(Step, Expect)> = vec![
        (Step::RegisterParty { node: 0 }, Expect::Accepted),
        (
            Step::CreateLanes {
                party: p[0],
                kind: LaneKind::Chain,
                count: 1,
                pinned_ttl_ms: None,
            },
            Expect::Accepted,
        ),
        (
            Step::IssueIou {
                issuer: p[0],
                owner: p[1],
                amount: 5,
            },
            Expect::Accepted,
        ),
        // Iou.Transfer and Redeem: the owner is the controller.
        (
            Step::Transfer {
                actor: iou.owner,
                contract: iou.id,
                new_owner: p[2],
            },
            Expect::Accepted,
        ),
        (
            Step::Redeem {
                actor: iou.owner,
                contract: iou.id,
            },
            Expect::Accepted,
        ),
        (
            Step::Transfer {
                actor: p[3],
                contract: iou.id,
                new_owner: p[2],
            },
            Expect::Rejected(Reject::Authorization),
        ),
        (
            Step::Transfer {
                actor: p[1],
                contract: missing,
                new_owner: p[2],
            },
            Expect::Rejected(Reject::ContractNotActive),
        ),
        // Treasury create arguments.
        (
            Step::TreasuryCreate {
                treasury_party: p[0],
                members: vec![p[1], p[2]],
                threshold: 2,
            },
            Expect::Accepted,
        ),
        (
            Step::TreasuryCreate {
                treasury_party: p[0],
                members: vec![p[1], p[2]],
                threshold: 3,
            },
            Expect::Rejected(Reject::BadArgs),
        ),
        (
            Step::TreasuryCreate {
                treasury_party: p[0],
                members: vec![p[1], p[1]],
                threshold: 1,
            },
            Expect::Rejected(Reject::BadArgs),
        ),
        // Propose, Approve and Execute against the model's proposal (no approvals yet).
        (
            Step::Propose {
                member: p[1],
                treasury,
                owner: p[2],
                amount: 3,
                expires_at: NOW + SECOND,
            },
            Expect::Accepted,
        ),
        (
            Step::Approve {
                member: p[2],
                proposal,
            },
            Expect::Accepted,
        ),
        (
            Step::Execute {
                member: p[2],
                proposal,
                at: NOW,
            },
            Expect::Rejected(Reject::ChoiceFailed),
        ),
        (
            Step::Execute {
                member: p[2],
                proposal: missing,
                at: NOW,
            },
            Expect::Rejected(Reject::ContractNotActive),
        ),
        // Quantum day: notice and an earlier effective day.
        (
            Step::ScheduleQuantumDay {
                effective: NOW + 2 * SECOND,
                issued_at: NOW,
                notice_micros: SECOND,
            },
            Expect::Accepted,
        ),
        (
            Step::ScheduleQuantumDay {
                effective: NOW + SECOND / 2,
                issued_at: NOW,
                notice_micros: SECOND,
            },
            Expect::Rejected(Reject::Governance),
        ),
        // The deliberately invalid kinds.
        (
            Step::WrongParty {
                actor: p[3],
                contract: iou.id,
            },
            Expect::Rejected(Reject::Authorization),
        ),
        (
            Step::SpentKey {
                party: p[0],
                lane,
                index: 1,
            },
            Expect::Rejected(Reject::CommitmentMismatch),
        ),
        (
            Step::ExpiredWindow { party: p[0], lane },
            Expect::Rejected(Reject::Expired),
        ),
        (
            Step::RevokedLane { party: p[1], lane },
            Expect::Rejected(Reject::Revoked),
        ),
        (
            Step::ClassicalAfterCutover { party: p[0], lane },
            Expect::Rejected(Reject::QuantumDay),
        ),
        (
            Step::MalformedBytes {
                bytes: vec![0xFF, 1, 2],
            },
            Expect::RefusedAtIntake,
        ),
    ];
    for (step, want) in table {
        assert_eq!(expect(&f.model, &step), want, "{step:?}");
    }

    // Execute turns on its threshold and its deadline: approve twice, then execute.
    let mut g = rich();
    let proposal = g.model.proposals()[0].0;
    let mut current = proposal;
    let members = [g.parties[1], g.parties[2]];
    for (n, member) in members.into_iter().enumerate() {
        let lane = *g.model.lanes_of(&member)[0].0.as_bytes();
        let sid = g.submit(
            n + 1,
            DelegationId(lane),
            Command::Exercise {
                contract_id: current,
                choice: "Approve".into(),
                args: hw_contracts::proposal::MemberArg { member }.to_bytes(),
            },
        );
        current = contract_id(&sid, 0);
    }
    let enough = |at: u64| Step::Execute {
        member: g.parties[3],
        proposal: current,
        at,
    };
    assert_eq!(expect(&g.model, &enough(NOW)), Expect::Accepted);
    // At or past the deadline it is E_CHOICE_FAILED.
    assert_eq!(
        expect(&g.model, &enough(NOW + 3_600 * SECOND)),
        Expect::Rejected(Reject::ChoiceFailed)
    );
    assert_eq!(
        expect(&g.model, &enough(NOW + 4_000 * SECOND)),
        Expect::Rejected(Reject::ChoiceFailed)
    );
}

#[test]
fn invalid_kinds_are_never_expected_to_be_accepted() {
    let mut invalid_seen = BTreeSet::new();
    for f in [rich(), after_cutover()] {
        for seed in 0..24 {
            for step in run_steps(seed, &f, 120) {
                let want = expect(&f.model, &step);
                if step.kind().is_invalid() {
                    invalid_seen.insert(step.kind());
                    assert_ne!(want, Expect::Accepted, "{step:?}");
                } else if matches!(
                    step.kind(),
                    StepKind::IssueIou
                        | StepKind::Transfer
                        | StepKind::Redeem
                        | StepKind::RegisterParty
                        | StepKind::CreateLanes
                        | StepKind::RevokeLane
                        | StepKind::TreasuryCreate
                        | StepKind::Propose
                        | StepKind::Approve
                ) {
                    // A step the generator calls valid is expected to be accepted.
                    assert_eq!(want, Expect::Accepted, "{step:?}");
                }
            }
        }
    }
    assert_eq!(invalid_seen.len(), 6, "{invalid_seen:?}");
}

// ---- the network kinds, over whole runs of three domains --------------------------------

/// Steps per seed for the multi-domain runs: about a hundred per domain.
const NETWORK_STEPS: u64 = 300;

/// Fault-free three-domain runs of the first fixed seeds, made once for the tests below.
fn network_runs() -> &'static [RunResult] {
    static RUNS: OnceLock<Vec<RunResult>> = OnceLock::new();
    RUNS.get_or_init(|| {
        let params = Params {
            steps: NETWORK_STEPS,
            parties: 3,
            fault_rate_ppm: 0,
            domains: 3,
            genesis_version: 1,
        };
        let threads: Vec<_> = common::SEEDS
            .iter()
            .take(NETWORK_SEEDS)
            .map(|seed| {
                let params = params.clone();
                std::thread::spawn(move || {
                    let dir = tempfile::tempdir().unwrap();
                    run(
                        *seed,
                        &params,
                        &Config::default(),
                        Arc::new(Canonical),
                        dir.path(),
                    )
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    })
}

const NETWORK_SEEDS: usize = 8;

#[test]
fn multi_domain_workload_emits_every_new_kind_over_the_fixed_seeds() {
    let mut seen = BTreeSet::new();
    for r in network_runs() {
        assert!(
            r.violations.is_empty(),
            "seed {}: {:?}",
            r.seed,
            r.violations
        );
        seen.extend(r.intents.iter().map(|i| i.kind));
    }
    let missing: Vec<StepKind> = StepKind::NETWORK
        .into_iter()
        .filter(|k| !seen.contains(k))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn one_domain_workload_emits_no_domain_kind() {
    for seed in [1, 2, 3] {
        let dir = tempfile::tempdir().unwrap();
        let params = Params {
            steps: 120,
            parties: 3,
            fault_rate_ppm: 0,
            domains: 1,
            genesis_version: 1,
        };
        let r = run(
            seed,
            &params,
            &Config::default(),
            Arc::new(Canonical),
            dir.path(),
        );
        assert!(r.violations.is_empty(), "{:?}", r.violations);
        assert!(
            r.intents
                .iter()
                .all(|i| !StepKind::NETWORK.contains(&i.kind))
        );
    }
}

#[test]
fn relay_registers_the_same_party_id_on_another_domain() {
    let mut relayed = 0;
    for r in network_runs() {
        for intent in &r.intents {
            let Step::Relay { party, from } = &intent.step else {
                continue;
            };
            assert_ne!(*from, intent.domain);
            let registered = |d: usize| {
                r.logs[d]
                    .batches
                    .iter()
                    .flat_map(|b| &b.entries)
                    .any(|e| match &e.envelope {
                        Envelope::PartyRegistration(reg) => {
                            e.outcome == 0
                                && hw_ledger::hashes::party_id(reg.root_alg, &reg.root_pk) == *party
                        }
                        _ => false,
                    })
            };
            assert!(registered(*from) && registered(intent.domain));
            relayed += 1;
        }
    }
    assert!(relayed > 0);
}

#[test]
fn every_assign_step_code_is_reached_over_the_fixed_seeds() {
    let mut seen = BTreeSet::new();
    for r in network_runs() {
        for entry in r.batches.iter().flat_map(|b| &b.entries) {
            if let Envelope::Submission(s) = &entry.envelope
                && matches!(s.command, Command::Assign { .. })
            {
                seen.insert(entry.outcome().unwrap().to_string());
            }
        }
    }
    for code in [
        "Accepted",
        "E_UNKNOWN_DOMAIN",
        "E_BAD_EVIDENCE",
        "E_REPLAY",
        "E_UNKNOWN_PARTY",
        "E_AUTHORIZATION",
        "E_QUANTUM_DAY",
        "E_DUPLICATE",
    ] {
        assert!(seen.contains(code), "{code} never reached: {seen:?}");
    }
}

#[test]
fn swap_settle_and_renew_are_emitted_and_predicted() {
    // Predicted: I7 holds each submission to the oracle's answer, so a run with no
    // violation is a run whose predictions all came true.
    let mut accepted = BTreeSet::new();
    for r in network_runs() {
        assert!(
            r.violations.is_empty(),
            "seed {}: {:?}",
            r.seed,
            r.violations
        );
        let outcomes: std::collections::BTreeMap<_, _> = r
            .batches
            .iter()
            .flat_map(|b| &b.entries)
            .filter_map(|e| match &e.envelope {
                Envelope::Submission(s) => Some((s.submission_id, e.outcome == 0)),
                _ => None,
            })
            .collect();
        for intent in &r.intents {
            if intent
                .submissions
                .iter()
                .any(|id| outcomes.get(id) == Some(&true))
            {
                accepted.insert(intent.kind);
            }
        }
    }
    for kind in [StepKind::SwapCreate, StepKind::Settle, StepKind::Renew] {
        assert!(
            accepted.contains(&kind),
            "{kind:?} never accepted: {accepted:?}"
        );
    }
}

// ---- version 1 is drawn as it was --------------------------------------------------------

/// The steps of a version-1 run, hashed.
fn steps_of(seed: u64, domains: usize) -> (String, BTreeSet<StepKind>) {
    let dir = tempfile::tempdir().unwrap();
    let params = Params {
        steps: 200,
        parties: 3,
        fault_rate_ppm: 0,
        domains,
        genesis_version: 1,
    };
    let r = run(
        seed,
        &params,
        &Config::default(),
        Arc::new(Canonical),
        dir.path(),
    );
    assert!(r.violations.is_empty(), "{:?}", r.violations);
    let mut seen = Vec::new();
    for i in &r.intents {
        seen.extend(format!("{:?}\n", i.step).into_bytes());
    }
    let hash = hw_crypto::hash::h("sim-workload", &seen);
    (
        hw_types::hexfmt::encode(&hash),
        r.intents.iter().map(|i| i.kind).collect(),
    )
}

#[test]
fn version_1_workload_is_unchanged() {
    for (seed, domains, want) in [
        (
            34,
            1,
            "cf8f3b4db13ab48ae2f17a5fdb0fe3a3f73105ef434aaa36ac4ce6af1053a9ab",
        ),
        (
            55,
            3,
            "6c17b4e5ab783d5ecb18ca3a4b9c743c87b73f5c78590ff0319487ad84affad9",
        ),
    ] {
        let (got, kinds) = steps_of(seed, domains);
        assert_eq!(got, want, "seed {seed}");
        assert!(kinds.len() > 8, "{kinds:?}");
    }
}

// ---- the algorithm kinds, over version-2 runs --------------------------------------------

/// Version-2 runs of the first fixed seeds, on one domain and on three.
fn v2_runs() -> Vec<RunResult> {
    let threads: Vec<_> = common::SEEDS
        .iter()
        .take(NETWORK_SEEDS)
        .enumerate()
        .map(|(i, seed)| {
            let seed = *seed;
            std::thread::spawn(move || {
                let dir = tempfile::tempdir().unwrap();
                let params = Params {
                    steps: 200,
                    parties: 3,
                    fault_rate_ppm: if i % 2 == 0 { 0 } else { 20_000 },
                    domains: if i % 4 < 2 { 1 } else { 3 },
                    genesis_version: 2,
                };
                run(
                    seed,
                    &params,
                    &Config::default(),
                    Arc::new(Canonical),
                    dir.path(),
                )
            })
        })
        .collect();
    threads.into_iter().map(|t| t.join().unwrap()).collect()
}

#[test]
fn every_algorithm_kind_is_emitted_over_the_fixed_seeds() {
    let mut seen = BTreeSet::new();
    let mut outcomes = BTreeSet::new();
    for r in v2_runs() {
        // I7 holds every record and delegation to the oracle's answer.
        assert!(
            r.violations.is_empty(),
            "seed {}: {:?}",
            r.seed,
            r.violations
        );
        seen.extend(r.intents.iter().map(|i| i.kind));
        for e in r.batches.iter().flat_map(|b| &b.entries) {
            let record = match &e.envelope {
                Envelope::Delegation(_) => "delegation",
                Envelope::QuantumDay(_) => "record",
                _ => continue,
            };
            outcomes.insert((record, e.outcome().unwrap().to_string()));
        }
    }
    let missing: Vec<StepKind> = StepKind::ALGORITHM
        .into_iter()
        .filter(|k| !seen.contains(k))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    for want in [
        ("delegation", "Accepted"),
        ("delegation", "E_ALGORITHM"),
        ("delegation", "E_QUANTUM_DAY"),
        ("record", "Accepted"),
        ("record", "E_DUPLICATE"),
    ] {
        assert!(
            outcomes.contains(&(want.0, want.1.to_string())),
            "{want:?} never happened: {outcomes:?}"
        );
    }
}
