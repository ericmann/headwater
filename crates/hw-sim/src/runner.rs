// SPDX-License-Identifier: Apache-2.0

//! Executes a generated workload against the world, step by step, and records what
//! happened. The runner reads no clock and no randomness outside `SimRng`.

use crate::faults::{AssignFault, Fault, FaultPlan};
use crate::invariants::{
    DecisionBook, IndexBook, NodeView, check_i1, check_i3, check_i4, check_i5, check_i6_under,
    check_i7, check_i9, check_i12, check_i13, check_i14, check_i14_replay,
};
use crate::model::{LaneKind, Model, ModelContract, reassignment_id, reclaimed_id};
use crate::oracle::{Expect, expect, expect_delegation};
use crate::rng::SimRng;
use crate::workload::{Directory, Forgery, Generator, Move, Network, Step, StepKind};
use crate::world::World;
use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_contracts::proposal::{Action, MemberArg, RenewArg};
use hw_contracts::swap::{ByArg, SwapArgs};
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_crypto::registry::root_scheme;
use hw_ledger::build::{
    ChainSigner, DelegationParams, approve_domain_link, approve_domain_link2, approve_quantum_day,
    assign_command, commitment_at, id_of, new_delegation, new_domain_link, new_domain_link2,
    new_quantum_day, new_submission, reclaim_command, unassign_command,
};
use hw_ledger::hashes::{delegation_id, genesis_id};
use hw_ledger::state::genesis_state_of;
use hw_ledger::{Applier, State};
use hw_participant::{LaneKind as PartyLaneKind, LaneRequest, NodeError, SubmitError};
use hw_types::alg::{AlgId, Role};
use hw_types::batch::Batch;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::{DomainGenesis, DomainParams};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Inbound, Scope};
use hw_types::reject::Outcome;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

/// Microseconds per millisecond.
const MICROS_PER_MS: u64 = 1_000;
const MICROS_PER_SEC: u64 = 1_000_000;
/// The streams the runner draws from (the world uses 0 and the participants 1 upward).
const WORKLOAD_STREAM: u64 = 1_000_000;
const TIMING_STREAM: u64 = 1_000_001;
const SIGNING_STREAM: u64 = 1_000_002;
const INVARIANT_STREAM: u64 = 1_000_003;
/// The algorithm a step uses on a version-2 domain; a version-1 run draws nothing here.
const ALGORITHM_STREAM: u64 = 1_000_004;
/// A command is sequenced within this many batch intervals of the time it was issued.
const GUARD_INTERVALS: u64 = 3;
/// Extra drain rounds beyond what `submit.max_sequencing_ms` needs.
const DRAIN_SLACK_ROUNDS: u64 = 4;
/// The drain stops only after this many rounds in a row with nothing pending and nothing
/// but throwaway registrations sequenced: a participant repairing a lane needs a few.
const DRAIN_QUIET_ROUNDS: u32 = 5;
/// The amount of the command an invalid step carries.
const PROBE_AMOUNT: u64 = 1;
/// A held `Assign` arrives this many steps later.
const ASSIGN_HOLD_STEPS: u64 = 3;
/// How far past its notice a fault's quantum day takes effect, in milliseconds.
const FAULT_DAY_MARGIN_MS: u64 = 10;

/// The knobs of one run; they default to `Config.sim` and a caller may override them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    pub steps: u64,
    pub parties: usize,
    pub fault_rate_ppm: u32,
    /// Domains in the world; each step acts on one of them.
    pub domains: usize,
    /// The genesis version of every domain: 1 or 2.
    pub genesis_version: u8,
}

impl Params {
    pub fn from_config(config: &Config) -> Params {
        Params {
            steps: config.sim.steps,
            parties: config.sim.parties as usize,
            fault_rate_ppm: config.sim.fault_rate_ppm,
            domains: config.sim.domains as usize,
            genesis_version: 1,
        }
    }
}

/// One step as the runner issued it.
#[derive(Clone, Debug)]
pub struct Intent {
    pub step_no: u64,
    /// The domain the step acts on.
    pub domain: usize,
    pub kind: StepKind,
    pub step: Step,
    pub expect: Expect,
    /// The submissions this step produced, in order.
    pub submissions: Vec<SubmissionId>,
    /// For malformed bytes: whether the sequencer refused them at intake.
    pub refused_at_intake: Option<bool>,
    /// Why nothing was submitted (no lane, an unknown party), if that is so.
    pub not_submitted: Option<String>,
}

/// An injected fault; filled in by the fault injector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaultRecord {
    pub step_no: u64,
    pub kind: String,
    pub detail: String,
}

/// A broken invariant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub invariant: String,
    pub step: Option<u64>,
    pub height: Option<u64>,
    pub detail: String,
}

/// One domain's genesis and the batches its sequencer built.
#[derive(Clone, Debug)]
pub struct DomainLog {
    pub genesis: DomainGenesis,
    pub batches: Vec<Batch>,
}

#[derive(Clone, Debug)]
pub struct RunResult {
    pub seed: u64,
    pub params: Params,
    pub intents: Vec<Intent>,
    /// Every domain's batches, one domain after another.
    pub batches: Vec<Batch>,
    pub logs: Vec<DomainLog>,
    pub faults: Vec<FaultRecord>,
    pub violations: Vec<Violation>,
    /// What the run was built from, for replaying its log.
    pub genesis: Option<DomainGenesis>,
    pub config: Config,
    /// Which submission a participant sent again in place of which.
    pub resubmitted: std::collections::BTreeMap<SubmissionId, SubmissionId>,
}

/// What stops a step: a broken invariant, or an error that is an I8 violation.
enum Fail {
    Violation(Violation),
    Error(String),
}

impl From<String> for Fail {
    fn from(e: String) -> Self {
        Fail::Error(e)
    }
}

fn sync_fail(e: NodeError) -> Fail {
    match e {
        NodeError::Divergence(_) | NodeError::Halted(_) => Fail::Violation(Violation {
            invariant: "I1".into(),
            step: None,
            height: None,
            detail: format!("a participant halted: {e}"),
        }),
        other => Fail::Error(other.to_string()),
    }
}

enum Failure {
    /// No lane can take the command right now.
    Busy,
    Other(String),
}

impl From<SubmitError> for Failure {
    fn from(e: SubmitError) -> Self {
        match e {
            SubmitError::Busy => Failure::Busy,
            other => Failure::Other(other.to_string()),
        }
    }
}

/// A record other than a submission whose outcome the oracle has predicted.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Sent {
    /// A quantum-day record, by its nonce.
    Retirement([u8; 16]),
    Delegation(DelegationId),
}

struct Retry {
    intent: usize,
    step: Step,
}

/// What the runner tracks for one domain.
struct Net {
    model: Model,
    dir: Directory,
    generator: Generator,
    book: IndexBook,
    observed: u64,
    seq_restart_pending: bool,
    /// The domain's ledger, replayed from its log, for the invariants that look across
    /// domains.
    ledger: State,
}

struct Runner {
    config: Config,
    world: World,
    nets: Vec<Net>,
    /// The domain of the step in hand.
    at: usize,
    /// Each domain's id.
    ids: Vec<DomainId>,
    /// What I10 and I11 remember.
    decisions: DecisionBook,
    /// Every reassignment seen to begin.
    moves: std::collections::BTreeMap<ReassignmentId, Move>,
    /// The expectation of each link record sent, by its nonce.
    links_sent: std::collections::BTreeMap<[u8; 16], (u64, Expect)>,
    /// The expectation of each retirement record and each workload delegation whose
    /// outcome the algorithm kinds predict.
    records_sent: std::collections::BTreeMap<Sent, (u64, Expect)>,
    /// Links held unlinked while a delayed `Assign` is on its way: until which step, on
    /// which domain, for which peer.
    held_links: Vec<(u64, usize, usize)>,
    work: SimRng,
    timing: SimRng,
    signing: SimRng,
    checks: SimRng,
    choices: SimRng,
    /// Each domain's genesis decisions.
    params: Vec<DomainParams>,
    plan: FaultPlan,
    current_step: Option<u64>,
    applier: Arc<dyn Applier>,
    intents: Vec<Intent>,
    retries: Vec<Retry>,
    resubmission_seen: BTreeSet<usize>,
    activity: bool,
    resub_map: std::collections::BTreeMap<SubmissionId, SubmissionId>,
    sequenced: std::collections::BTreeMap<SubmissionId, u8>,
    owner_of: std::collections::BTreeMap<SubmissionId, usize>,
    violations: Vec<Violation>,
    faults: Vec<FaultRecord>,
    parties_made: u64,
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "a panic with no message".to_string()
    }
}

/// The checks of one batch that read only the genesis, the model and the batch: I13, I5
/// and I14, in that order. `model` has observed `batch`. The sabotage tests call this, so
/// they exercise what a run exercises.
pub fn check_batch(params: &DomainParams, model: &Model, batch: &Batch) -> Option<Violation> {
    let height = batch.header.height;
    check_i13(params, model, batch)
        .or_else(|| check_i5(model, height, &batch.entries))
        .or_else(|| check_i14(model, height, &batch.entries))
}

/// The replay of one domain's whole log from genesis after the drain: I14, then I4.
pub fn check_replay(
    genesis: &DomainGenesis,
    config: &Config,
    applier: &dyn Applier,
    batches: &[Batch],
) -> Option<Violation> {
    check_i14_replay(genesis, config, applier, batches)
        .or_else(|| check_i4(genesis, config, applier, batches))
}

/// Run `params.steps` steps of the workload for `seed` against a new world in `dir`, then
/// drain. A failure to even build the world is reported as a violation.
pub fn run(
    seed: u64,
    params: &Params,
    config: &Config,
    applier: Arc<dyn Applier>,
    dir: &Path,
) -> RunResult {
    let mut result = RunResult {
        seed,
        params: params.clone(),
        intents: Vec::new(),
        batches: Vec::new(),
        logs: Vec::new(),
        faults: Vec::new(),
        violations: Vec::new(),
        genesis: None,
        resubmitted: std::collections::BTreeMap::new(),
        config: config.clone(),
    };
    let domains = params.domains.max(1);
    let built = World::with_version(
        seed,
        config.clone(),
        params.parties,
        domains,
        params.genesis_version,
        applier.clone(),
        dir,
    )
    .and_then(|w| {
        // The ledger and the model of each domain, from its genesis alone.
        let views = (0..domains)
            .map(|d| {
                let genesis = w.genesis_of(d);
                let decided = genesis.params().map_err(|e| e.to_string())?;
                let ledger = genesis_state_of(genesis, w.config()).map_err(|e| e.to_string())?;
                let model = Model::for_genesis(genesis.version(), &genesis.canonical_bytes())?;
                Ok((decided, ledger, model))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok((w, views))
    });
    let (mut world, views) = match built {
        Ok(b) => b,
        Err(e) => {
            result.violations.push(Violation {
                invariant: "setup".into(),
                step: None,
                height: None,
                detail: e,
            });
            return result;
        }
    };
    let world_config = world.config().clone();
    let mut work = SimRng::new(seed, WORKLOAD_STREAM);
    let guard = GUARD_INTERVALS
        .saturating_mul(world_config.batch.interval_ms)
        .saturating_mul(MICROS_PER_MS);
    let decided: Vec<DomainParams> = views.iter().map(|v| v.0.clone()).collect();
    let nets = views
        .into_iter()
        .enumerate()
        .map(|(d, (_, ledger, model))| {
            let mut dir = Directory::new(params.parties);
            dir.set_now(world.node_in(0, d).now_micros());
            dir.set_guard(guard);
            Net {
                model,
                dir,
                generator: Generator::new(&mut work, &world_config),
                book: IndexBook::new(),
                observed: 0,
                seq_restart_pending: false,
                ledger,
            }
        })
        .collect();
    let ids = (0..domains)
        .map(|d| genesis_id(world.genesis_of(d)))
        .collect();
    let mut runner = Runner {
        nets,
        at: 0,
        ids,
        decisions: DecisionBook::new(),
        moves: std::collections::BTreeMap::new(),
        links_sent: std::collections::BTreeMap::new(),
        records_sent: std::collections::BTreeMap::new(),
        held_links: Vec::new(),
        work,
        timing: SimRng::new(seed, TIMING_STREAM),
        signing: SimRng::new(seed, SIGNING_STREAM),
        checks: SimRng::new(seed, INVARIANT_STREAM),
        choices: SimRng::new(seed, ALGORITHM_STREAM),
        params: decided,
        plan: FaultPlan::new(
            seed,
            params.fault_rate_ppm,
            params.parties * domains,
            world_config.lane.pipeline_depth,
        ),
        current_step: None,
        applier,
        intents: Vec::new(),
        retries: Vec::new(),
        resubmission_seen: BTreeSet::new(),
        activity: false,
        resub_map: std::collections::BTreeMap::new(),
        sequenced: std::collections::BTreeMap::new(),
        owner_of: std::collections::BTreeMap::new(),
        violations: Vec::new(),
        faults: Vec::new(),
        parties_made: 0,
        config: world_config,
        world,
    };
    runner.execute_all(params.steps);
    result.genesis = Some(runner.world.genesis().clone());
    result.config = runner.config.clone();
    result.logs = (0..domains)
        .map(|d| DomainLog {
            genesis: runner.world.genesis_of(d).clone(),
            batches: runner.world.batches_of(d),
        })
        .collect();
    result.batches = result.logs.iter().flat_map(|l| l.batches.clone()).collect();
    if runner.violations.is_empty() {
        runner.final_checks(&result.logs);
    }
    result.resubmitted = runner.resub_map.clone();
    result.intents = runner.intents;
    result.faults = runner.faults;
    result.violations = runner.violations;
    result
}

impl Runner {
    fn execute_all(&mut self, steps: u64) {
        for step_no in 1..=steps {
            // One domain draws nothing here, so its runs are as they were.
            self.at = if self.nets.len() > 1 {
                self.work.below(self.nets.len() as u64) as usize
            } else {
                0
            };
            let Some((step, expected)) = self.next_step() else {
                break;
            };
            let intent = Intent {
                step_no,
                domain: self.at,
                kind: step.kind(),
                expect: expected,
                step: step.clone(),
                submissions: Vec::new(),
                refused_at_intake: None,
                not_submitted: None,
            };
            if let Step::Link { nonce, .. }
            | Step::Unlink { nonce, .. }
            | Step::Relink { nonce, .. } = &step
            {
                self.links_sent
                    .insert(*nonce, (step_no, intent.expect.clone()));
            }
            self.intents.push(intent);
            let index = self.intents.len() - 1;
            self.current_step = Some(step_no);
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                self.start_step(step_no)?;
                let step = self.assign_fault(index, step_no, step.clone())?;
                self.carry_out(index, &step)?;
                self.settle()
            }));
            match outcome {
                Ok(Ok(())) => {}
                Ok(Err(Fail::Violation(mut v))) => {
                    v.step = Some(step_no);
                    self.violations.push(v);
                    return;
                }
                Ok(Err(Fail::Error(message))) => {
                    self.violations.push(Violation {
                        invariant: "I8".into(),
                        step: Some(step_no),
                        height: None,
                        detail: format!("step {step_no} ({:?}) failed: {message}", step.kind()),
                    });
                    return;
                }
                Err(payload) => {
                    self.violations.push(Violation {
                        invariant: "I8".into(),
                        step: Some(step_no),
                        height: None,
                        detail: format!(
                            "step {step_no} ({:?}) panicked: {}",
                            step.kind(),
                            panic_message(payload.as_ref())
                        ),
                    });
                    return;
                }
            }
        }
        self.current_step = None;
        let drained = catch_unwind(AssertUnwindSafe(|| self.drain()));
        match drained {
            Ok(Ok(())) => {}
            Ok(Err(Fail::Violation(v))) => self.violations.push(v),
            Ok(Err(Fail::Error(message))) => self.violations.push(Violation {
                invariant: "I8".into(),
                step: None,
                height: None,
                detail: format!("the drain failed: {message}"),
            }),
            Err(payload) => self.violations.push(Violation {
                invariant: "I8".into(),
                step: None,
                height: None,
                detail: format!("the drain panicked: {}", panic_message(payload.as_ref())),
            }),
        }
    }

    /// The next step for the current domain, with what the oracle says about it.
    fn next_step(&mut self) -> Option<(Step, Expect)> {
        let at = self.at;
        if self.nets.len() == 1 {
            let net = &mut self.nets[at];
            let step = net
                .generator
                .next_step(&mut self.work, &net.model, &net.dir)?;
            let expected = expect(&net.model, &step);
            return Some((step, expected));
        }
        let moves: Vec<Move> = self.moves.values().cloned().collect();
        let mut generator = self.nets[at].generator.clone();
        let network = Network {
            at,
            ids: &self.ids,
            models: self.nets.iter().map(|n| &n.model).collect(),
            dirs: self.nets.iter().map(|n| &n.dir).collect(),
            moves: &moves,
        };
        let step = generator.next_step_in(&mut self.work, &network)?;
        let expected = network.expect(&step);
        drop(network);
        self.nets[at].generator = generator;
        Some((step, expected))
    }

    /// What the oracle says about `step` on the current domain, as it stands now.
    fn expectation(&self, step: &Step) -> Expect {
        let moves: Vec<Move> = self.moves.values().cloned().collect();
        let network = Network {
            at: self.at,
            ids: &self.ids,
            models: self.nets.iter().map(|n| &n.model).collect(),
            dirs: self.nets.iter().map(|n| &n.dir).collect(),
            moves: &moves,
        };
        network.expect(step)
    }

    fn note_fault(&mut self, step_no: u64, fault: AssignFault, detail: String) {
        self.faults.push(FaultRecord {
            step_no,
            kind: fault.name().to_string(),
            detail,
        });
    }

    /// Roll a fault for an `Assign` step and put it in place, returning the step to
    /// carry out. Any other step is returned as it is.
    fn assign_fault(&mut self, index: usize, step_no: u64, step: Step) -> Result<Step, Fail> {
        let Step::Assign {
            actor,
            reassignment,
            forgery: None,
            ..
        } = step
        else {
            return Ok(step);
        };
        // Two kinds only mean something for an assign that would be accepted now, and
        // are preferred when they fire for one, since such assigns are the rarest.
        let accepted = self.intents[index].expect == Expect::Accepted;
        let fired = self.plan.roll_assign();
        let preference = [
            AssignFault::DelayedPastUnlink,
            AssignFault::QuantumDayBetween,
            AssignFault::CrashBefore,
            AssignFault::WrongDomain,
            AssignFault::Duplicated,
            AssignFault::Dropped,
        ];
        let chosen = preference.into_iter().find(|f| {
            let needs_accepted = matches!(
                f,
                AssignFault::DelayedPastUnlink | AssignFault::QuantumDayBetween
            );
            fired.contains(f) && (accepted || !needs_accepted)
        });
        let Some(fault) = chosen else {
            return Ok(step);
        };
        let Some(node) = self.nets[self.at].dir.host_of(&actor) else {
            return Ok(step);
        };
        let Some(source) = self.moves.get(&reassignment).map(|m| m.source) else {
            return Ok(step);
        };
        let assign = |actor, lane| Step::Assign {
            actor,
            lane,
            reassignment,
            forgery: None,
        };
        match fault {
            AssignFault::Dropped => {
                self.world.inject_in(node, self.at, Fault::Drop)?;
                self.note_fault(step_no, fault, format!("participant {node}"));
            }
            AssignFault::Duplicated => {
                self.world.inject_in(node, self.at, Fault::Duplicate)?;
                self.note_fault(step_no, fault, format!("participant {node}"));
            }
            AssignFault::DelayedPastUnlink => {
                self.world.inject_in(
                    node,
                    self.at,
                    Fault::HoldLate {
                        steps: ASSIGN_HOLD_STEPS,
                    },
                )?;
                let mut nonce = [0u8; 16];
                self.signing.fill(&mut nonce);
                self.link(source, Inbound::Any, false, nonce, false)
                    .map_err(|_| Fail::Error("the unlink was refused".into()))?;
                self.nets[self.at].dir.hold_link(source);
                self.held_links
                    .push((step_no + ASSIGN_HOLD_STEPS, self.at, source));
                self.intents[index].expect =
                    Expect::Rejected(hw_types::reject::Reject::UnknownDomain);
                self.note_fault(step_no, fault, format!("unlinked d{source}"));
            }
            AssignFault::WrongDomain => {
                let target = self.at;
                for other in (0..self.nets.len()).filter(|d| *d != target) {
                    self.at = other;
                    let moves: Vec<Move> = self.moves.values().cloned().collect();
                    let presenters = Network {
                        at: other,
                        ids: &self.ids,
                        models: self.nets.iter().map(|n| &n.model).collect(),
                        dirs: self.nets.iter().map(|n| &n.dir).collect(),
                        moves: &moves,
                    }
                    .presenters();
                    if let Some((actor, lane)) = presenters.first().copied() {
                        let moved = assign(actor, lane);
                        self.intents[index].domain = other;
                        self.intents[index].step = moved.clone();
                        self.intents[index].expect = self.expectation(&moved);
                        self.note_fault(step_no, fault, format!("sent to d{other}, not d{target}"));
                        return Ok(moved);
                    }
                }
                self.at = target;
            }
            AssignFault::CrashBefore => {
                // After a restart only a `Static` lane is sure to sign again.
                let here = &self.nets[self.at];
                let fixed = here
                    .model
                    .lanes_of(&actor)
                    .into_iter()
                    .find(|(id, l)| {
                        l.kind == LaneKind::Static
                            && l.status == hw_types::records::LaneStatus::Open
                            && !here.dir.is_pinned(id)
                            && !here.dir.lane_tainted(id)
                            && here.dir.now().saturating_add(here.dir.guard()) <= l.not_after
                    })
                    .map(|(id, _)| id);
                let Some(fixed) = fixed else {
                    return Ok(step);
                };
                let kept = self.at;
                self.restart_participant(node, step_no)?;
                self.at = kept;
                self.note_fault(step_no, fault, format!("participant {node}"));
                let again = assign(actor, fixed);
                self.intents[index].step = again.clone();
                self.intents[index].expect = self.expectation(&again);
                return Ok(again);
            }
            AssignFault::QuantumDayBetween => {
                let model = &self.nets[self.at].model;
                if model.retirement_scheduled() || !model.has_classical_algs() {
                    return Ok(step);
                }
                let wait = self
                    .config
                    .quantum_day
                    .min_notice_ms
                    .saturating_add(FAULT_DAY_MARGIN_MS);
                let here = self.at;
                let now = self.world.node_in(0, here).now_micros();
                self.schedule_quantum_day(now.saturating_add(wait * MICROS_PER_MS))
                    .map_err(|_| Fail::Error("the quantum day was refused".into()))?;
                self.nets[here].generator.note_quantum_day();
                // The record is ordered, then time passes its effective time.
                self.settle()?;
                self.world.advance_ms(wait);
                self.settle()?;
                self.at = here;
                self.note_fault(step_no, fault, format!("on d{here}"));
                self.intents[index].expect = self.expectation(&step);
            }
        }
        Ok(step)
    }

    /// Carry out one step, queueing a retry when no lane is available.
    fn carry_out(&mut self, index: usize, step: &Step) -> Result<(), Fail> {
        match self.run_step(index, step) {
            Ok(ids) => self.record_submissions(index, ids),
            Err(Failure::Busy) => {
                // It is sent after a later tick, perhaps after later steps have run.
                self.taint_after(step);
                self.delayed(index);
                self.retries.push(Retry {
                    intent: index,
                    step: step.clone(),
                });
            }
            Err(Failure::Other(why)) => self.intents[index].not_submitted = Some(why),
        }
        if let Step::MalformedBytes { bytes } = step {
            let refused = self
                .world
                .sequencer_of(self.at)
                .lock()
                .map_err(|_| Fail::Error("sequencer lock poisoned".to_string()))?
                .submit_bytes(bytes, false)
                .is_err();
            self.intents[index].refused_at_intake = Some(refused);
        }
        Ok(())
    }

    /// The party whose participant submits the command of a command step.
    fn acting_party(step: &Step) -> Option<PartyId> {
        match step {
            Step::IssueIou { issuer, .. } => Some(*issuer),
            Step::Transfer { actor, .. }
            | Step::Redeem { actor, .. }
            | Step::WrongParty { actor, .. } => Some(*actor),
            Step::TreasuryCreate { treasury_party, .. } => Some(*treasury_party),
            Step::Propose { member, .. }
            | Step::Approve { member, .. }
            | Step::Execute { member, .. } => Some(*member),
            Step::SpentKey { party, .. }
            | Step::ExpiredWindow { party, .. }
            | Step::RevokedLane { party, .. }
            | Step::ClassicalAfterCutover { party, .. } => Some(*party),
            Step::Unassign { actor, .. }
            | Step::Assign { actor, .. }
            | Step::Reclaim { actor, .. } => Some(*actor),
            Step::SwapCreate { party_a, .. } => Some(*party_a),
            Step::Settle { by, .. } => Some(*by),
            Step::Renew { member, .. } => Some(*member),
            _ => None,
        }
    }

    /// Deliver what is due, then roll this step's faults and put them in place.
    fn start_step(&mut self, step_no: u64) -> Result<(), Fail> {
        self.world.release_due(step_no, false)?;
        for (until, d, peer) in std::mem::take(&mut self.held_links) {
            if until < step_no {
                self.nets[d].dir.release_link(peer);
            } else {
                self.held_links.push((until, d, peer));
            }
        }
        let domains = self.nets.len();
        let step_domain = self.at;
        for planned in self.plan.roll() {
            // The plan picks one of the world's links: a node and a domain.
            let node = planned.participant / domains;
            self.at = planned.participant % domains;
            match planned.fault {
                Fault::RestartParticipant => {
                    self.restart_participant(node, step_no)?;
                    continue;
                }
                Fault::RestartSequencer => {
                    self.nets[self.at].seq_restart_pending = true;
                    continue;
                }
                _ => {}
            }
            self.world.inject_in(node, self.at, planned.fault)?;
            let _ = self.log_applied(node, step_no, &[])?;
        }
        self.at = step_domain;
        Ok(())
    }

    /// Every submission id one send of a command led to, following resubmissions.
    fn chain_of(&self, first: SubmissionId) -> Vec<SubmissionId> {
        let mut chain = vec![first];
        let mut at = first;
        while let Some(next) = self.resub_map.get(&at) {
            if chain.contains(next) {
                break;
            }
            chain.push(*next);
            at = *next;
        }
        chain
    }

    /// Whether the ledger has given a verdict on this step's command: some send of it was
    /// sequenced with an outcome other than a lane-level refusal.
    fn resolved(&self, intent: usize) -> bool {
        let mismatch = Outcome::Rejected(hw_types::reject::Reject::CommitmentMismatch).to_u8();
        self.intents[intent].submissions.iter().any(|first| {
            self.chain_of(*first)
                .iter()
                .any(|id| self.sequenced.get(id).is_some_and(|o| *o != mismatch))
        })
    }

    /// Write a fault against a step whose command was in flight when something restarted,
    /// and keep the workload away from what it names.
    fn record_lost(&mut self, intent: usize, kind: &str, detail: String) {
        self.faults.push(FaultRecord {
            step_no: self.intents[intent].step_no,
            kind: kind.to_string(),
            detail,
        });
        self.taint_intent(intent);
    }

    /// Discard participant `node`'s memory. What it had in flight and not yet seen decided
    /// is gone; those steps are entered in the fault log, and the workload no longer relies
    /// on the lanes of its parties.
    fn restart_participant(&mut self, node: usize, step_no: u64) -> Result<(), Fail> {
        let mut lost = 0;
        for d in 0..self.nets.len() {
            let hosted: BTreeSet<PartyId> = self.nets[d]
                .dir
                .hosted()
                .filter(|(_, n)| **n == node)
                .map(|(p, _)| *p)
                .collect();
            for index in 0..self.intents.len() {
                if self.intents[index].domain != d {
                    continue;
                }
                let Some(party) = Self::acting_party(&self.intents[index].step) else {
                    continue;
                };
                if !hosted.contains(&party)
                    || self.intents[index].submissions.is_empty()
                    || self.resolved(index)
                {
                    continue;
                }
                lost += 1;
                self.record_lost(
                    index,
                    "restart-participant",
                    format!("participant {node} restarted with the command in flight"),
                );
            }
            // The new participant does not remember which lanes were pinned, and it
            // supersedes every open Chain lane: the directory forgets what it knew.
            let net = &mut self.nets[d];
            let pinned: Vec<_> = net
                .model
                .lanes()
                .iter()
                .filter(|(id, l)| net.dir.is_pinned(id) && hosted.contains(&l.party))
                .map(|(id, _)| *id)
                .collect();
            for lane in pinned {
                net.dir.taint_lane(lane);
            }
            for party in &hosted {
                net.dir.taint_party(*party);
            }
        }
        self.world.restart_participant(node)?;
        self.faults.push(FaultRecord {
            step_no,
            kind: Fault::RestartParticipant.name().to_string(),
            detail: format!("participant {node} restarted with {lost} commands in flight"),
        });
        Ok(())
    }

    /// Rebuild the sequencer from its log if a restart is due and its queue holds nothing
    /// but commands (a lost registration or delegation would leave a participant believing
    /// in a party or lane the ledger never heard of; that is a different failure).
    fn maybe_restart_sequencer(&mut self, step_no: u64) -> Result<(), Fail> {
        if !self.nets[self.at].seq_restart_pending {
            return Ok(());
        }
        let queued = self.world.queued_of(self.at);
        if queued.iter().any(|e| !matches!(e, Envelope::Submission(_))) {
            return Ok(());
        }
        self.nets[self.at].seq_restart_pending = false;
        for envelope in &queued {
            let Envelope::Submission(sub) = envelope else {
                continue;
            };
            let mut root = sub.submission_id;
            while let Some((from, _)) = self.resub_map.iter().find(|(_, to)| **to == root) {
                root = *from;
            }
            if let Some(index) = self.owner_of.get(&root).copied() {
                self.record_lost(
                    index,
                    "restart-sequencer",
                    "the sequencer restarted with the command in its queue".to_string(),
                );
            }
        }
        let lost = self.world.restart_sequencer_of(self.at)?;
        self.faults.push(FaultRecord {
            step_no,
            kind: Fault::RestartSequencer.name().to_string(),
            detail: format!("the sequencer restarted and lost {lost} queued envelopes"),
        });
        Ok(())
    }

    /// Write down the faults participant `node`'s link carried out, with the
    /// submissions they touched.
    fn log_applied(
        &mut self,
        node: usize,
        step_no: u64,
        ids: &[SubmissionId],
    ) -> Result<Vec<Fault>, Fail> {
        let applied = self.world.take_applied_in(node, self.at)?;
        for fault in &applied {
            let touched: Vec<String> = ids
                .iter()
                .map(|id| hw_types::hexfmt::encode(&id.0))
                .collect();
            self.faults.push(FaultRecord {
                step_no,
                kind: fault.name().to_string(),
                detail: format!("participant {node} submissions [{}]", touched.join(", ")),
            });
        }
        Ok(applied)
    }

    fn record_submissions(&mut self, index: usize, ids: Vec<SubmissionId>) {
        for id in &ids {
            self.owner_of.insert(*id, index);
        }
        self.intents[index].submissions.extend(ids);
    }

    /// The legs of a swap, which a settle that arrives late would move.
    fn taint_legs(&mut self, swap: &ContractId) {
        let net = &mut self.nets[self.at];
        if let Some(ModelContract::Swap { iou_a, iou_b, .. }) = net.model.contract(swap) {
            let (a, b) = (*iou_a, *iou_b);
            net.dir.taint_contract(a);
            net.dir.taint_contract(b);
        }
    }

    /// A network command that arrives late may meet a state in which it is valid: a
    /// registration relayed, a link restored, a proposal lapsed. All that can then be
    /// held of it is that it takes effect at most once.
    fn delayed(&mut self, index: usize) {
        let unlinked = self.faults.iter().any(|f| {
            f.step_no == self.intents[index].step_no
                && f.kind == AssignFault::DelayedPastUnlink.name()
        });
        if StepKind::NETWORK.contains(&self.intents[index].kind) && !unlinked {
            self.intents[index].expect = Expect::Accepted;
            self.faults.push(FaultRecord {
                step_no: self.intents[index].step_no,
                kind: "delayed".to_string(),
                detail: "a network command was sent late or sent again".to_string(),
            });
        }
    }

    /// `taint_after` for the step of an intent, on that intent's domain.
    fn taint_intent(&mut self, index: usize) {
        self.delayed(index);
        let step = self.intents[index].step.clone();
        let here = self.at;
        self.at = self.intents[index].domain;
        self.taint_after(&step);
        self.at = here;
    }

    /// A command that was dropped or held can still arrive, or be sent again, later: the
    /// workload stops depending on the exact state of what it names.
    fn taint_after(&mut self, step: &Step) {
        if let Step::Settle { swap, .. } = step {
            self.taint_legs(swap);
        }
        let dir = &mut self.nets[self.at].dir;
        if let Some(party) = Self::acting_party(step) {
            dir.taint_party(party);
        }
        match step {
            Step::Transfer { contract, .. }
            | Step::Redeem { contract, .. }
            | Step::WrongParty { contract, .. } => dir.taint_contract(*contract),
            Step::Propose { treasury, .. } => dir.taint_contract(*treasury),
            Step::Approve { proposal, .. } | Step::Execute { proposal, .. } => {
                dir.taint_contract(*proposal)
            }
            Step::ExpiredWindow { lane, .. }
            | Step::RevokedLane { lane, .. }
            | Step::ClassicalAfterCutover { lane, .. }
            | Step::SpentKey { lane, .. } => dir.taint_lane(*lane),
            Step::Unassign { contract, .. } => dir.taint_contract(*contract),
            Step::SwapCreate {
                party_b,
                iou_a,
                iou_b,
                ..
            } => {
                dir.taint_party(*party_b);
                dir.taint_contract(*iou_a);
                dir.taint_contract(*iou_b);
            }
            Step::Settle { swap, .. } => dir.taint_contract(*swap),
            Step::Renew { proposal, .. } => dir.taint_contract(*proposal),
            Step::Assign {
                lane, reassignment, ..
            }
            | Step::Reclaim {
                lane, reassignment, ..
            } => {
                dir.taint_lane(*lane);
                dir.taint_reassignment(*reassignment);
            }
            _ => {}
        }
    }

    /// `execute`, with the acting participant's link open to faults, and every fault it
    /// carries out logged against the step.
    fn run_step(&mut self, intent: usize, step: &Step) -> Result<Vec<SubmissionId>, Failure> {
        // A forged second copy is never delayed: arriving after the contract had left, it
        // would be the dishonest operator PROTO 14.3 trusts, not a fault.
        let forged = matches!(
            step,
            Step::Assign {
                forgery: Some(Forgery::SecondCopy),
                ..
            }
        );
        let node = Self::acting_party(step)
            .filter(|_| !forged)
            .and_then(|p| self.nets[self.at].dir.host_of(&p));
        if let Some(n) = node {
            self.world
                .set_gate_in(n, self.at, true)
                .map_err(Failure::Other)?;
        }
        // Every participant that signs for the step: one with a withheld feed signs on what it
        // has seen, which is behind the ledger, and may pick a lane that has since been
        // revoked. Written down as a fault that touched this step.
        let mut signers: Vec<PartyId> = Self::acting_party(step).into_iter().collect();
        if let Step::TreasuryCreate { members, .. } = step {
            signers.extend(members.iter().copied());
        }
        if let Step::SwapCreate { party_b, .. } = step {
            signers.push(*party_b);
        }
        for party in signers {
            if let Some(n) = self.nets[self.at].dir.host_of(&party)
                && self.world.feed_held_in(n, self.at)
            {
                self.nets[self.at].dir.taint_party(party);
                self.faults.push(FaultRecord {
                    step_no: self.intents[intent].step_no,
                    kind: "feed-delayed-step".to_string(),
                    detail: format!("participant {n} signed while its feed was withheld"),
                });
            }
        }
        let result = self.execute(step);
        if let Some(n) = node {
            self.world
                .set_gate_in(n, self.at, false)
                .map_err(Failure::Other)?;
            let step_no = self.intents[intent].step_no;
            let ids = result.as_ref().map(|v| v.clone()).unwrap_or_default();
            let applied = self.log_applied(n, step_no, &ids).map_err(|f| match f {
                Fail::Error(e) => Failure::Other(e),
                Fail::Violation(v) => Failure::Other(v.detail),
            })?;
            if applied
                .iter()
                .any(|f| matches!(f, Fault::Drop | Fault::HoldLate { .. }))
            {
                self.taint_after(step);
                self.delayed(intent);
            }
        }
        result
    }

    fn fresh_submission_id(&mut self) -> SubmissionId {
        let mut id = [0u8; 16];
        self.signing.fill(&mut id);
        SubmissionId(id)
    }

    fn max_sequencing_time(&mut self) -> u64 {
        self.world.node_in(0, self.at).now_micros().saturating_add(
            self.config
                .submit
                .max_sequencing_ms
                .saturating_mul(MICROS_PER_MS),
        )
    }

    fn host(&self, party: &PartyId) -> Result<usize, Failure> {
        self.nets[self.at]
            .dir
            .host_of(party)
            .ok_or_else(|| Failure::Other("the party is not hosted".into()))
    }

    fn command(
        &mut self,
        party: &PartyId,
        command: Command,
        lane: Option<DelegationId>,
    ) -> Result<Vec<SubmissionId>, Failure> {
        let node = self.host(party)?;
        let sid = self.world.node_in(node, self.at).submit_command(
            *party,
            command,
            Vec::new(),
            None,
            lane,
        )?;
        Ok(vec![sid])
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

    /// Run one step through the participant's own API (or build it by hand for the
    /// invalid kinds that need it). Returns the submissions it produced.
    fn execute(&mut self, step: &Step) -> Result<Vec<SubmissionId>, Failure> {
        match step {
            Step::RegisterParty { node } => {
                self.parties_made += 1;
                let label = format!("p{}", self.parties_made);
                let root = self.choose_root();
                let id = self
                    .world
                    .node_in(*node, self.at)
                    .create_party_with(&label, root)
                    .map_err(|e| Failure::Other(e.to_string()))?;
                self.nets[self.at].dir.assign(id, *node);
                Ok(Vec::new())
            }
            Step::CreateLanes {
                party,
                kind,
                count,
                pinned_ttl_ms,
            } => {
                let node = self.host(party)?;
                let now = self.world.node_in(node, self.at).now_micros();
                let alg = self.choose_lane_alg(*kind);
                let request = LaneRequest {
                    count: *count,
                    alg,
                    kind: Some(match kind {
                        LaneKind::Chain => PartyLaneKind::Chain,
                        LaneKind::Static => PartyLaneKind::Static,
                    }),
                    not_after: pinned_ttl_ms
                        .map(|ttl| now.saturating_add(ttl.saturating_mul(MICROS_PER_MS))),
                    ..LaneRequest::default()
                };
                let lanes = self
                    .world
                    .node_in(node, self.at)
                    .create_lanes(*party, request)?;
                if pinned_ttl_ms.is_some() {
                    for lane in lanes {
                        self.nets[self.at].dir.mark_pinned(lane);
                    }
                }
                Ok(Vec::new())
            }
            Step::IssueIou {
                issuer,
                owner,
                amount,
            } => self.command(issuer, Self::iou_create(*issuer, *owner, *amount), None),
            Step::Transfer {
                actor,
                contract,
                new_owner,
            } => self.command(
                actor,
                Self::exercise(
                    *contract,
                    "Transfer",
                    TransferArgs {
                        new_owner: *new_owner,
                    }
                    .to_bytes(),
                ),
                None,
            ),
            Step::Redeem { actor, contract } => {
                self.command(actor, Self::exercise(*contract, "Redeem", Vec::new()), None)
            }
            Step::TreasuryCreate {
                treasury_party,
                members,
                threshold,
            } => self.treasury_create(treasury_party, members, *threshold),
            Step::Propose {
                member,
                treasury,
                owner,
                amount,
                expires_at,
            } => self.command(
                member,
                Self::exercise(
                    *treasury,
                    "Propose",
                    ProposeArgs {
                        member: *member,
                        action: Action::IssueIou {
                            owner: *owner,
                            amount: *amount,
                        },
                        expires_at: *expires_at,
                    }
                    .to_bytes(),
                ),
                None,
            ),
            Step::Approve { member, proposal } => self.command(
                member,
                Self::exercise(
                    *proposal,
                    "Approve",
                    MemberArg { member: *member }.to_bytes(),
                ),
                None,
            ),
            Step::Execute {
                member, proposal, ..
            } => self.command(
                member,
                Self::exercise(
                    *proposal,
                    "Execute",
                    MemberArg { member: *member }.to_bytes(),
                ),
                None,
            ),
            Step::RevokeLane { party, lane } => {
                let node = self.host(party)?;
                self.world.node_in(node, self.at).revoke(*party, *lane)?;
                Ok(Vec::new())
            }
            Step::ScheduleQuantumDay { effective, .. } => {
                self.schedule_quantum_day(*effective)?;
                Ok(Vec::new())
            }
            Step::Sunset {
                affected,
                effective,
                ..
            }
            | Step::Reschedule {
                affected,
                effective,
                ..
            } => {
                let expected = self.expectation(step);
                let nonce = self.retire(affected.clone(), *effective)?;
                self.records_sent
                    .insert(Sent::Retirement(nonce), (self.step_no(), expected));
                Ok(Vec::new())
            }
            Step::DelegateEach { party } => self.delegate_each(party),
            Step::UnacceptedDelegation { party, kind, alg } => {
                self.unaccepted_delegation(party, *kind, *alg)
            }
            Step::WrongParty { actor, contract } => self.command(
                actor,
                Self::exercise(
                    *contract,
                    "Transfer",
                    TransferArgs { new_owner: *actor }.to_bytes(),
                ),
                None,
            ),
            Step::SpentKey { party, lane, index } => self.spent_key(party, lane, *index),
            Step::ExpiredWindow { party, lane }
            | Step::RevokedLane { party, lane }
            | Step::ClassicalAfterCutover { party, lane } => self.command(
                party,
                Self::iou_create(*party, *party, PROBE_AMOUNT),
                Some(*lane),
            ),
            // Sent to the sequencer by `carry_out`.
            Step::MalformedBytes { .. } => Ok(Vec::new()),
            Step::Link {
                peer,
                inbound,
                nonce,
                short_of_approvals,
            } => self.link(*peer, *inbound, true, *nonce, *short_of_approvals),
            Step::Unlink { peer, nonce } => self.link(*peer, Inbound::Any, false, *nonce, false),
            Step::Relink {
                peer,
                inbound,
                nonce,
            } => self.link(*peer, *inbound, true, *nonce, false),
            Step::Relay { party, from } => self.relay(party, *from),
            Step::Unassign {
                actor,
                contract,
                target,
            } => {
                let record = self.nets[self.at]
                    .model
                    .contract_record(contract)
                    .ok_or_else(|| Failure::Other("the contract is gone".into()))?;
                self.command(actor, unassign_command(&record, self.ids[*target]), None)
            }
            Step::Assign {
                actor,
                lane,
                reassignment,
                forgery,
            } => self.assign(actor, *lane, reassignment, *forgery),
            Step::Reclaim {
                actor,
                lane,
                reassignment,
            } => self.reclaim(actor, *lane, reassignment),
            Step::SwapCreate {
                party_a,
                party_b,
                iou_a,
                iou_b,
                expires_at,
            } => {
                let command = Command::Create {
                    template: "Swap".into(),
                    args: SwapArgs {
                        party_a: *party_a,
                        party_b: *party_b,
                        iou_a: *iou_a,
                        iou_b: *iou_b,
                        expires_at: *expires_at,
                    }
                    .to_bytes(),
                };
                self.multi_party(&[*party_a, *party_b], command)
            }
            Step::Settle { by, swap, .. } => self.command(
                by,
                Self::exercise(*swap, "Settle", ByArg { by: *by }.to_bytes()),
                None,
            ),
            Step::Renew {
                member,
                proposal,
                expires_at,
                ..
            } => self.command(
                member,
                Self::exercise(
                    *proposal,
                    "Renew",
                    RenewArg {
                        member: *member,
                        expires_at: *expires_at,
                    }
                    .to_bytes(),
                ),
                None,
            ),
        }
    }

    /// On a version-2 world, a root row every domain accepts, so that the party can be
    /// relayed anywhere; none (the participant's default) on a version-1 world.
    fn choose_root(&mut self) -> Option<AlgId> {
        let first = self.params.first()?;
        if first.version == 1 {
            return None;
        }
        let shared: Vec<AlgId> = first
            .root_algs
            .iter()
            .copied()
            .filter(|a| !a.is_slow_to_sign())
            .filter(|a| self.params.iter().all(|p| p.accepts(Role::Root, *a)))
            .collect();
        let at = self.choices.below(shared.len() as u64) as usize;
        shared.get(at).copied()
    }

    /// On a version-2 domain, one of the lane rows of `kind` it accepts, for a `Chain`
    /// lane one with no retirement time; none (the participant's default) on a version-1
    /// domain.
    fn choose_lane_alg(&mut self, kind: LaneKind) -> Option<AlgId> {
        let params = &self.params[self.at];
        if params.version == 1 {
            return None;
        }
        let model = &self.nets[self.at].model;
        let accepted: Vec<AlgId> = match kind {
            LaneKind::Chain => params
                .chain_algs
                .iter()
                .copied()
                .filter(|a| model.retirement_time(a.to_u8()).is_none())
                .collect(),
            LaneKind::Static => params.static_algs.clone(),
        };
        let at = self.choices.below(accepted.len() as u64) as usize;
        accepted.get(at).copied()
    }

    /// A link record approved by this domain's governance, one approval short when
    /// `short`.
    fn link(
        &mut self,
        peer: usize,
        inbound: Inbound,
        active: bool,
        nonce: [u8; 16],
        short: bool,
    ) -> Result<Vec<SubmissionId>, Failure> {
        let threshold = self.config.governance.threshold;
        let approvals = if short {
            threshold.saturating_sub(1)
        } else {
            threshold
        };
        let domain = self.ids[self.at];
        let signers = (0..approvals).zip(self.world.governance_of(self.at));
        // The record's kind follows the peer's genesis version (PROTO 14.2).
        let envelope = match self.world.genesis_of(peer) {
            DomainGenesis::V1(g) => {
                let mut record = new_domain_link(domain, g.clone(), inbound, active, nonce);
                for (i, keys) in signers {
                    approve_domain_link(&mut record, i, keys);
                }
                Envelope::DomainLink(record)
            }
            DomainGenesis::V2(g) => {
                let mut record = new_domain_link2(domain, g.clone(), inbound, active, nonce);
                for (i, keys) in signers {
                    approve_domain_link2(&mut record, i, keys);
                }
                Envelope::DomainLink2(record)
            }
        };
        self.world
            .sequencer_of(self.at)
            .lock()
            .map_err(|_| Failure::Other("sequencer lock poisoned".into()))?
            .submit_bytes(&to_bytes(&envelope), false)
            .map_err(|r| Failure::Other(format!("the sequencer refused the record: {r:?}")))?;
        Ok(Vec::new())
    }

    /// Relay a party's registration from domain `from` to this one, by the node that
    /// holds its root.
    fn relay(&mut self, party: &PartyId, from: usize) -> Result<Vec<SubmissionId>, Failure> {
        let node = self.nets[from]
            .dir
            .host_of(party)
            .ok_or_else(|| Failure::Other("the party is not hosted".into()))?;
        let bytes = self
            .world
            .node_in(node, from)
            .registration_bytes(party)
            .ok_or_else(|| Failure::Other("no stored registration".into()))?;
        self.world
            .node_in(node, self.at)
            .relay_registration(&bytes)
            .map_err(|e| Failure::Other(e.to_string()))?;
        self.nets[self.at].dir.assign(*party, node);
        Ok(Vec::new())
    }

    /// Evidence for a sequenced submission of domain `d`, from a node that has it.
    fn evidence_of(
        &mut self,
        d: usize,
        id: SubmissionId,
    ) -> Result<hw_types::batch::Evidence, Failure> {
        for n in 0..self.world.parties() {
            if let Some(e) = self.world.node_in(n, d).evidence(&id) {
                return Ok(e);
            }
        }
        Err(Failure::Other("no node has seen the entry".into()))
    }

    fn assign(
        &mut self,
        actor: &PartyId,
        lane: DelegationId,
        reassignment: &ReassignmentId,
        forgery: Option<Forgery>,
    ) -> Result<Vec<SubmissionId>, Failure> {
        let m = self
            .moves
            .get(reassignment)
            .cloned()
            .ok_or_else(|| Failure::Other("unknown reassignment".into()))?;
        let evidence = match forgery {
            Some(Forgery::SecondCopy) => {
                let sid = self.fresh_submission_id();
                let unassign = new_submission(
                    self.ids[m.source],
                    sid,
                    u64::MAX,
                    unassign_command(&m.contract, self.ids[self.at]),
                    Vec::new(),
                );
                self.world
                    .attest_forgery(m.source, Envelope::Submission(unassign))
            }
            _ => {
                let mut evidence = self.evidence_of(m.source, m.unassign)?;
                if forgery == Some(Forgery::Tampered)
                    && let Some(byte) = evidence.attestation.first_mut()
                {
                    *byte ^= 1;
                }
                evidence
            }
        };
        self.command(actor, assign_command(m.contract, evidence), Some(lane))
    }

    fn reclaim(
        &mut self,
        actor: &PartyId,
        lane: DelegationId,
        reassignment: &ReassignmentId,
    ) -> Result<Vec<SubmissionId>, Failure> {
        let m = self
            .moves
            .get(reassignment)
            .ok_or_else(|| Failure::Other("unknown reassignment".into()))?;
        let (target, presented) = (m.target, m.refused.or(m.presented));
        let presented = presented.ok_or_else(|| Failure::Other("nothing was presented".into()))?;
        let evidence = self.evidence_of(target, presented)?;
        self.command(actor, reclaim_command(evidence), Some(lane))
    }

    /// Note the reassignment effects of an entry of the current domain, which the model
    /// has just observed.
    fn note_move(&mut self, record_time: u64, entry: &hw_types::batch::Entry, outcome: Outcome) {
        let Envelope::Submission(s) = &entry.envelope else {
            return;
        };
        match &s.command {
            Command::Unassign {
                contract_id,
                target,
                ..
            } if outcome == Outcome::Accepted => {
                let id = reassignment_id(&s.domain, target, contract_id, record_time);
                let Some(moved) = self.nets[self.at].model.outbound().get(&id) else {
                    return;
                };
                let ModelContract::Iou {
                    issuer,
                    owner,
                    amount,
                } = &moved.contract
                else {
                    return;
                };
                let Some(target) = self.ids.iter().position(|d| d == target) else {
                    return;
                };
                let args = IouArgs {
                    issuer: *issuer,
                    owner: *owner,
                    amount: *amount,
                };
                let contract = Contract {
                    id: *contract_id,
                    template: "Iou".into(),
                    args: args.to_bytes(),
                    signatories: BTreeSet::from([*issuer]),
                    observers: BTreeSet::from([*owner]),
                    created_at: moved.created_at,
                };
                let m = Move {
                    reassignment: id,
                    source: self.at,
                    target,
                    contract,
                    unassign: s.submission_id,
                    post_quantum: s.authorizations.iter().all(|a| a.pk.is_empty()),
                    refused: None,
                    presented: None,
                };
                self.moves.insert(id, m);
            }
            Command::Assign { contract, evidence } => {
                let id = reassignment_id(
                    &evidence.header.domain,
                    &s.domain,
                    &contract.id,
                    evidence.entry.record_time,
                );
                if let Some(m) = self.moves.get_mut(&id) {
                    if outcome == Outcome::Rejected(hw_types::reject::Reject::QuantumDay) {
                        m.refused = Some(s.submission_id);
                    } else {
                        m.presented = Some(s.submission_id);
                    }
                }
            }
            Command::Reclaim { evidence } if outcome == Outcome::Accepted => {
                if let Some(id) = reclaimed_id(evidence) {
                    self.moves.remove(&id);
                }
            }
            _ => {}
        }
    }

    /// One submission with an authorization from the treasury party and every member.
    fn treasury_create(
        &mut self,
        treasury_party: &PartyId,
        members: &[PartyId],
        threshold: u32,
    ) -> Result<Vec<SubmissionId>, Failure> {
        let command = Command::Create {
            template: "Treasury".into(),
            args: TreasuryArgs {
                treasury_party: *treasury_party,
                members: members.to_vec(),
                threshold,
                label: "sim".into(),
            }
            .to_bytes(),
        };
        let signers: Vec<PartyId> = std::iter::once(treasury_party)
            .chain(members.iter())
            .copied()
            .collect();
        self.multi_party(&signers, command)
    }

    /// One submission with an authorization from each of `parties`, sent by the first's
    /// participant.
    fn multi_party(
        &mut self,
        parties: &[PartyId],
        command: Command,
    ) -> Result<Vec<SubmissionId>, Failure> {
        let first = parties
            .first()
            .ok_or_else(|| Failure::Other("nobody signs".into()))?;
        let sid = self.fresh_submission_id();
        let max_seq = self.max_sequencing_time();
        let mut auths = Vec::new();
        for party in parties {
            let node = self.host(party)?;
            auths.push(
                self.world
                    .node_in(node, self.at)
                    .authorize(*party, sid, max_seq, &command)?,
            );
        }
        let lead = self.host(first)?;
        let domain = self.world.node_in(lead, self.at).state().domain;
        let submission = new_submission(domain, sid, max_seq, command, auths);
        self.world
            .node_in(lead, self.at)
            .submit_envelope(&Envelope::Submission(submission))
            .map_err(|e| Failure::Other(e.to_string()))?;
        Ok(vec![sid])
    }

    /// A new command signed with the key of an index the lane has already consumed.
    fn spent_key(
        &mut self,
        party: &PartyId,
        lane: &DelegationId,
        index: u64,
    ) -> Result<Vec<SubmissionId>, Failure> {
        let node = self.host(party)?;
        let stored = self
            .world
            .node_in(node, self.at)
            .keystore()
            .lane(lane)
            .ok_or_else(|| Failure::Other("the lane seed is not in the keystore".into()))?;
        let alg = AlgId::from_u8(stored.alg)
            .ok_or_else(|| Failure::Other("the lane algorithm is unknown".into()))?;
        let seed: [u8; 32] = stored
            .seed
            .as_slice()
            .try_into()
            .map_err(|_| Failure::Other("the lane seed has the wrong length".into()))?;
        let signer = ChainSigner::new(alg, seed, *party, *lane);
        let command = Self::iou_create(*party, *party, PROBE_AMOUNT);
        let sid = self.fresh_submission_id();
        let max_seq = self.max_sequencing_time();
        let domain = self.world.node_in(node, self.at).state().domain;
        let auth = signer.authorize_at(
            index,
            commitment_at(alg, &seed, index + 1),
            &domain,
            &sid,
            max_seq,
            &command,
        );
        let submission = new_submission(domain, sid, max_seq, command, vec![auth]);
        self.world
            .node_in(node, self.at)
            .submit_envelope(&Envelope::Submission(submission))
            .map_err(|e| Failure::Other(e.to_string()))?;
        Ok(vec![sid])
    }

    /// A whole-domain quantum day: every classical algorithm the domain accepts.
    fn schedule_quantum_day(&mut self, effective: u64) -> Result<(), Failure> {
        let affected: Vec<u8> = self.params[self.at]
            .classical_algs()
            .into_iter()
            .map(AlgId::to_u8)
            .collect();
        self.retire(affected, effective)?;
        Ok(())
    }

    /// A quantum-day record signed by `governance.threshold` of the world's members;
    /// returns its nonce.
    fn retire(&mut self, affected: Vec<u8>, effective: u64) -> Result<[u8; 16], Failure> {
        let domain = self.ids[self.at];
        let mut nonce = [0u8; 16];
        self.signing.fill(&mut nonce);
        let threshold = self.config.governance.threshold as usize;
        let approvals = self
            .world
            .governance_of(self.at)
            .iter()
            .enumerate()
            .take(threshold)
            .map(|(i, keys)| {
                approve_quantum_day(i as u32, keys, domain, effective, affected.clone(), nonce)
            })
            .collect();
        let record = new_quantum_day(domain, effective, affected, nonce, approvals);
        self.world
            .sequencer_of(self.at)
            .lock()
            .map_err(|_| Failure::Other("sequencer lock poisoned".into()))?
            .submit_bytes(&to_bytes(&Envelope::QuantumDay(record)), false)
            .map_err(|r| Failure::Other(format!("the sequencer refused the record: {r:?}")))?;
        Ok(nonce)
    }

    /// The step being carried out.
    fn step_no(&self) -> u64 {
        self.current_step.unwrap_or(0)
    }

    /// Predict a delegation the workload has just had submitted on the current domain.
    fn predict_delegation(&mut self, id: DelegationId, kind: LaneKind, alg: u8) {
        let now = self.nets[self.at].dir.now();
        let expected = expect_delegation(&self.nets[self.at].model, kind, alg, now);
        self.records_sent
            .insert(Sent::Delegation(id), (self.step_no(), expected));
    }

    /// One lane for every `Chain` and `Static` algorithm the domain accepts, a retired one
    /// among them, through the participant's own API.
    fn delegate_each(&mut self, party: &PartyId) -> Result<Vec<SubmissionId>, Failure> {
        let node = self.host(party)?;
        let params = &self.params[self.at];
        let rows: Vec<(LaneKind, AlgId)> = params
            .chain_algs
            .iter()
            .map(|a| (LaneKind::Chain, *a))
            .chain(params.static_algs.iter().map(|a| (LaneKind::Static, *a)))
            .collect();
        for (kind, alg) in rows {
            let request = LaneRequest {
                count: 1,
                alg: Some(alg),
                kind: Some(match kind {
                    LaneKind::Chain => PartyLaneKind::Chain,
                    LaneKind::Static => PartyLaneKind::Static,
                }),
                ..LaneRequest::default()
            };
            let lanes = self
                .world
                .node_in(node, self.at)
                .create_lanes(*party, request)?;
            for lane in lanes {
                self.predict_delegation(lane, kind, alg.to_u8());
            }
        }
        Ok(Vec::new())
    }

    /// A delegation that is right in every way but its algorithm, signed with the party's
    /// own root and sent by its participant.
    fn unaccepted_delegation(
        &mut self,
        party: &PartyId,
        kind: LaneKind,
        alg: u8,
    ) -> Result<Vec<SubmissionId>, Failure> {
        let node = self.host(party)?;
        let root = self
            .world
            .node_in(node, self.at)
            .keystore()
            .root(party)
            .ok_or_else(|| Failure::Other("the root is not in the keystore".into()))?;
        let scheme = AlgId::from_u8(root.alg)
            .and_then(root_scheme)
            .ok_or_else(|| Failure::Other("no root scheme".into()))?;
        let keys = scheme
            .keygen(&root.seed)
            .ok_or_else(|| Failure::Other("root key regeneration failed".into()))?;
        let mut c1 = [0u8; 32];
        self.signing.fill(&mut c1);
        let mut nonce = [0u8; 16];
        self.signing.fill(&mut nonce);
        let now = self.world.node_in(node, self.at).now_micros();
        let domain = self.ids[self.at];
        let delegation = new_delegation(
            scheme,
            &keys,
            DelegationParams {
                party: *party,
                domain,
                kind: match kind {
                    LaneKind::Chain => DelegationKind::Chain { alg, c1 },
                    LaneKind::Static => DelegationKind::Static {
                        alg,
                        pk: c1.to_vec(),
                    },
                },
                scope: Scope {
                    templates: Vec::new(),
                    max_amount: None,
                },
                not_before: now,
                not_after: now
                    .saturating_add(self.config.lane.ttl_secs.saturating_mul(MICROS_PER_SEC)),
                max_uses: self.config.lane.max_uses,
                supersedes: None,
                nonce,
            },
        );
        let id = id_of(&delegation);
        self.world
            .node_in(node, self.at)
            .submit_envelope(&Envelope::Delegation(delegation))
            .map_err(|e| Failure::Other(e.to_string()))?;
        self.predict_delegation(id, kind, alg);
        Ok(Vec::new())
    }

    /// Let a seeded amount of time pass, order what is queued on every domain, let every
    /// participant catch up, and feed the new entries to the models.
    fn settle(&mut self) -> Result<(), Fail> {
        let ms = self
            .timing
            .below(self.config.batch.interval_ms.saturating_add(1));
        self.world.advance_ms(ms);
        for d in 0..self.nets.len() {
            self.at = d;
            if let Some(step_no) = self.current_step {
                self.maybe_restart_sequencer(step_no)?;
            }
            self.world.tick_in(d)?;
        }
        self.catch_up()?;
        self.pump_retries();
        Ok(())
    }

    /// Sync every participant, then bring every domain's model and checks up to date.
    fn catch_up(&mut self) -> Result<(), Fail> {
        self.world.sync_all().map_err(sync_fail)?;
        for d in 0..self.nets.len() {
            let now = self.world.node_in(0, d).now_micros();
            self.nets[d].dir.set_now(now);
        }
        self.taint_resubmitted();
        for d in 0..self.nets.len() {
            self.at = d;
            self.observe_new_batches()?;
        }
        self.check_network()
    }

    /// I9, I10 and I11, once every domain is up to date.
    fn check_network(&mut self) -> Result<(), Fail> {
        if self.nets.len() < 2 {
            return Ok(());
        }
        // Issued and not redeemed, over every domain: a party may redeem where it never
        // issued.
        let parties: BTreeSet<PartyId> = self
            .nets
            .iter()
            .flat_map(|n| n.model.parties().iter().copied())
            .collect();
        let supply: std::collections::BTreeMap<PartyId, u64> = parties
            .into_iter()
            .map(|p| {
                let issued: u64 = self.nets.iter().map(|n| n.model.issued(&p)).sum();
                let redeemed: u64 = self.nets.iter().map(|n| n.model.redeemed(&p)).sum();
                (p, issued.saturating_sub(redeemed))
            })
            .collect();
        let states: Vec<&State> = self.nets.iter().map(|n| &n.ledger).collect();
        let violation = check_i9(&states)
            .or_else(|| self.decisions.check_i10(&states))
            .or_else(|| self.decisions.check_i11(&states, &supply));
        match violation {
            Some(mut v) => {
                v.step = self.current_step;
                Err(Fail::Violation(v))
            }
            None => Ok(()),
        }
    }

    /// A participant that sends a failed command again may sequence it after later steps:
    /// the workload stops depending on the state of what that command names.
    fn taint_resubmitted(&mut self) {
        let mut ids: Vec<SubmissionId> = self.owner_of.keys().copied().collect();
        ids.extend(self.resub_map.values().copied());
        for id in ids {
            if self.resub_map.contains_key(&id) {
                continue;
            }
            'found: for d in 0..self.nets.len() {
                for n in 0..self.world.parties() {
                    if let Some(next) = self.world.node_in(n, d).resubmitted_as(&id) {
                        self.resub_map.insert(id, next);
                        break 'found;
                    }
                }
            }
        }
        for index in 0..self.intents.len() {
            if self.resubmission_seen.contains(&index) {
                continue;
            }
            let moved = self.intents[index]
                .submissions
                .iter()
                .any(|id| self.resub_map.contains_key(id));
            if moved {
                self.resubmission_seen.insert(index);
                self.taint_intent(index);
            }
        }
    }

    /// A violation found on the current domain, which a world of several names.
    fn violation_at(&self, mut v: Violation) -> Fail {
        v.step = self.current_step;
        if self.nets.len() > 1 {
            v.detail = format!("domain d{}: {}", self.at, v.detail);
        }
        Fail::Violation(v)
    }

    /// Feed every new batch of the current domain to its model, then check I2, I5 and I6
    /// per batch and I1 and I3 on the participants once they have caught up.
    fn observe_new_batches(&mut self) -> Result<(), Fail> {
        let fresh: Vec<Batch> = self
            .world
            .sequencer_of(self.at)
            .lock()
            .map_err(|_| Fail::Error("sequencer lock poisoned".to_string()))?
            .batches_from(self.nets[self.at].observed + 1);
        for batch in fresh {
            for entry in &batch.entries {
                if !matches!(entry.envelope, Envelope::PartyRegistration(_)) {
                    self.activity = true;
                }
                let outcome = entry
                    .outcome()
                    .unwrap_or(Outcome::Rejected(hw_types::reject::Reject::Malformed));
                self.nets[self.at]
                    .model
                    .observe(entry.record_time, &entry.envelope, outcome);
                self.note_move(entry.record_time, entry, outcome);
                // A link record is no submission: its expectation is checked here.
                let link_nonce = match &entry.envelope {
                    Envelope::DomainLink(l) => Some(l.nonce),
                    Envelope::DomainLink2(l) => Some(l.nonce),
                    _ => None,
                };
                if let Some(nonce) = link_nonce
                    && let Some((step_no, expected)) = self.links_sent.remove(&nonce)
                {
                    let met = match expected {
                        Expect::Accepted => outcome == Outcome::Accepted,
                        Expect::Rejected(r) => outcome == Outcome::Rejected(r),
                        Expect::RefusedAtIntake => false,
                    };
                    if !met {
                        return Err(self.violation_at(Violation {
                            invariant: "I7".into(),
                            step: None,
                            height: Some(batch.header.height),
                            detail: format!(
                                "step {step_no}: the link record got {outcome}, not {expected:?}"
                            ),
                        }));
                    }
                }
                let sent = match &entry.envelope {
                    Envelope::QuantumDay(q) => Some(Sent::Retirement(q.nonce)),
                    Envelope::Delegation(d) => Some(Sent::Delegation(delegation_id(d))),
                    _ => None,
                };
                if let Some((step_no, expected)) =
                    sent.and_then(|key| self.records_sent.remove(&key))
                {
                    let met = match expected {
                        Expect::Accepted => outcome == Outcome::Accepted,
                        Expect::Rejected(r) => outcome == Outcome::Rejected(r),
                        Expect::RefusedAtIntake => false,
                    };
                    if !met {
                        return Err(self.violation_at(Violation {
                            invariant: "I7".into(),
                            step: None,
                            height: Some(batch.header.height),
                            detail: format!(
                                "step {step_no}: the record got {outcome}, not {expected:?}"
                            ),
                        }));
                    }
                }
                if let Envelope::Submission(sub) = &entry.envelope {
                    self.sequenced
                        .entry(sub.submission_id)
                        .or_insert(outcome.to_u8());
                }
                // A lane-level refusal is not the command's verdict: the participant will
                // sign it again, perhaps after later steps, so the workload lets it be.
                if outcome == Outcome::Rejected(hw_types::reject::Reject::CommitmentMismatch)
                    && let Envelope::Submission(sub) = &entry.envelope
                    && let Some(index) = self.owner_of.get(&sub.submission_id).copied()
                {
                    self.taint_intent(index);
                }
            }
            let height = batch.header.height;
            if self.nets.len() > 1 {
                let net = &mut self.nets[self.at];
                for entry in &batch.entries {
                    self.applier
                        .apply(&mut net.ledger, entry.record_time, &entry.envelope);
                }
                self.decisions.observe(&batch.entries);
                // Before I5, which sees only this domain's half of an assign.
                if let Some(v) = check_i12(&net.model, &net.ledger, height, &batch.entries) {
                    return Err(self.violation_at(v));
                }
            }
            let net = &mut self.nets[self.at];
            net.observed = height;
            if let Some(v) = net.book.check(&net.model, height, &batch.entries) {
                return Err(self.violation_at(v));
            }
            let model = &self.nets[self.at].model;
            if let Some(v) = check_batch(&self.params[self.at], model, &batch) {
                return Err(self.violation_at(v));
            }
            if !batch.entries.is_empty() {
                let index = self.checks.below(batch.entries.len() as u64) as u32;
                let flip = self.checks.next_u64();
                let params = &self.params[self.at];
                if let Some(v) = check_i6_under(
                    &batch,
                    index,
                    flip,
                    params.ordering_alg,
                    &params.ordering_pk,
                ) {
                    return Err(self.violation_at(v));
                }
            }
        }
        self.check_nodes()
    }

    /// I1 and I3 over every participant of the current domain that has replayed its
    /// whole log.
    fn check_nodes(&mut self) -> Result<(), Fail> {
        let batches = self.world.batches_of(self.at);
        let headers: Vec<[u8; 32]> = batches.iter().map(|b| b.header.state_digest).collect();
        let head = batches.len() as u64;
        let mut views = Vec::new();
        for i in 0..self.world.parties() {
            let node = self.world.node_in(i, self.at);
            let (height, digest) = node.health();
            views.push(NodeView {
                index: i,
                height,
                digest,
                halted: false,
                contracts: node.state().contracts.values().cloned().collect(),
            });
        }
        if let Some(v) = check_i1(&headers, &views) {
            return Err(self.violation_at(v));
        }
        for view in views.iter().filter(|v| v.height == head) {
            if let Some(v) = check_i3(&self.nets[self.at].model, view) {
                return Err(self.violation_at(v));
            }
        }
        Ok(())
    }

    /// I4 for each domain and I7 over all of them, after the drain.
    fn final_checks(&mut self, logs: &[DomainLog]) {
        for (d, log) in logs.iter().enumerate() {
            self.at = d;
            let replayed = check_replay(&log.genesis, &self.config, &*self.applier, &log.batches);
            if let Some(mut v) = replayed {
                if logs.len() > 1 {
                    v.detail = format!("domain d{d}: {}", v.detail);
                }
                self.violations.push(v);
                return;
            }
        }
        let entries: Vec<_> = logs
            .iter()
            .flat_map(|l| l.batches.iter())
            .flat_map(|b| b.entries.clone())
            .collect();
        // Follow chains of resubmissions to their end.
        for _ in 0..self.intents.len().max(1) {
            let before = self.resub_map.len();
            self.taint_resubmitted();
            if self.resub_map.len() == before {
                break;
            }
        }
        let resubmitted = self.resub_map.clone();
        if let Some(v) = check_i7(&self.intents, &entries, &self.faults, &resubmitted) {
            self.violations.push(v);
        }
    }

    /// Steps that found no lane are tried again after every tick; the drain gives up.
    fn pump_retries(&mut self) {
        let queue = std::mem::take(&mut self.retries);
        for retry in queue {
            self.at = self.intents[retry.intent].domain;
            match self.run_step(retry.intent, &retry.step) {
                Ok(ids) => self.record_submissions(retry.intent, ids),
                Err(Failure::Busy) => self.retries.push(retry),
                Err(Failure::Other(why)) => self.intents[retry.intent].not_submitted = Some(why),
            }
        }
    }

    /// Envelopes waiting in any domain's sequencer.
    fn queued(&self) -> usize {
        (0..self.nets.len())
            .map(|d| self.world.queued_of(d).len())
            .sum()
    }

    /// Commands still on their way: in flight on a lane, or waiting in a sequencer.
    fn pending_commands(&mut self) -> usize {
        let mut in_flight = 0;
        for d in 0..self.nets.len() {
            let hosted: BTreeSet<(PartyId, usize)> =
                self.nets[d].dir.hosted().map(|(p, n)| (*p, *n)).collect();
            for (party, node) in hosted {
                in_flight += self
                    .world
                    .node_in(node, d)
                    .lanes(&party)
                    .lanes
                    .iter()
                    .map(|l| l.in_flight)
                    .sum::<usize>();
            }
        }
        in_flight + self.queued() + self.retries.len()
    }

    /// Order what is queued on every domain.
    fn tick_all(&mut self) -> Result<(), Fail> {
        for d in 0..self.nets.len() {
            self.world.tick_in(d)?;
        }
        Ok(())
    }

    /// Move time past `submit.max_sequencing_ms` and sequence a throwaway registration per
    /// domain per round, so record time moves and every in-flight submission is either
    /// sequenced or seen to be stale, until nothing is pending or a bound is reached.
    fn drain(&mut self) -> Result<(), Fail> {
        let interval = self.config.batch.interval_ms.max(1);
        let window = self.config.submit.max_sequencing_ms;
        self.world.release_due(u64::MAX, true)?;
        // What is already queued is ordered before time jumps, so that the jump does not
        // make a fresh resubmission stale.
        for _ in 0..self.config.lane.pipeline_depth {
            if self.queued() == 0 {
                break;
            }
            self.world.advance_ms(interval);
            self.tick_all()?;
            self.catch_up()?;
        }
        self.world.advance_ms(window.saturating_add(interval));
        let rounds = window
            .div_ceil(interval)
            .saturating_add(DRAIN_SLACK_ROUNDS)
            .saturating_add(u64::from(self.config.lane.pipeline_depth))
            .saturating_add(u64::from(DRAIN_QUIET_ROUNDS));
        let mut quiet = 0;
        for _ in 0..rounds {
            self.activity = false;
            for d in 0..self.nets.len() {
                self.parties_made += 1;
                let label = format!("drain{}", self.parties_made);
                self.world
                    .node_in(0, d)
                    .create_party(&label)
                    .map_err(|e| Fail::Error(e.to_string()))?;
            }
            self.world.advance_ms(interval);
            self.tick_all()?;
            self.catch_up()?;
            self.pump_retries();
            if self.pending_commands() == 0 && !self.world.faults_pending() && !self.activity {
                quiet += 1;
                if quiet >= DRAIN_QUIET_ROUNDS {
                    break;
                }
            } else {
                quiet = 0;
            }
        }
        for retry in std::mem::take(&mut self.retries) {
            self.intents[retry.intent].not_submitted = Some("no lane became available".into());
        }
        Ok(())
    }
}
