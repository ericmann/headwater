// SPDX-License-Identifier: Apache-2.0

//! Executes a generated workload against the world, step by step, and records what
//! happened. The runner reads no clock and no randomness outside `SimRng`.

use crate::model::{LaneKind, Model};
use crate::oracle::{Expect, expect};
use crate::rng::SimRng;
use crate::workload::{Directory, Generator, Step, StepKind};
use crate::world::World;
use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_contracts::proposal::{Action, MemberArg};
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_ledger::Applier;
use hw_ledger::build::{
    ChainSigner, approve_quantum_day, commitment_at, new_quantum_day, new_submission,
};
use hw_ledger::hashes::domain_id;
use hw_participant::{LaneKind as PartyLaneKind, LaneRequest, SubmitError};
use hw_types::alg::AlgId;
use hw_types::batch::Batch;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::ids::{ContractId, DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::Outcome;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

/// Microseconds per millisecond.
const MICROS_PER_MS: u64 = 1_000;
/// The streams the runner draws from (the world uses 0 and the participants 1 upward).
const WORKLOAD_STREAM: u64 = 1_000_000;
const TIMING_STREAM: u64 = 1_000_001;
const SIGNING_STREAM: u64 = 1_000_002;
/// A step that finds no lane is tried again after this many ticks at most.
const MAX_RETRY_ATTEMPTS: u32 = 4;
/// Extra drain rounds beyond what `submit.max_sequencing_ms` needs.
const DRAIN_SLACK_ROUNDS: u64 = 4;
/// The amount of the command an invalid step carries.
const PROBE_AMOUNT: u64 = 1;

/// The knobs of one run; they default to `Config.sim` and a caller may override them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    pub steps: u64,
    pub parties: usize,
    pub fault_rate_ppm: u32,
}

impl Params {
    pub fn from_config(config: &Config) -> Params {
        Params {
            steps: config.sim.steps,
            parties: config.sim.parties as usize,
            fault_rate_ppm: config.sim.fault_rate_ppm,
        }
    }
}

/// One step as the runner issued it.
#[derive(Clone, Debug)]
pub struct Intent {
    pub step_no: u64,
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
    pub step_no: Option<u64>,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct RunResult {
    pub seed: u64,
    pub params: Params,
    pub intents: Vec<Intent>,
    pub batches: Vec<Batch>,
    pub faults: Vec<FaultRecord>,
    pub violations: Vec<Violation>,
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

struct Retry {
    intent: usize,
    step: Step,
    attempts: u32,
}

struct Runner {
    config: Config,
    world: World,
    model: Model,
    dir: Directory,
    generator: Generator,
    work: SimRng,
    timing: SimRng,
    signing: SimRng,
    observed: u64,
    intents: Vec<Intent>,
    retries: Vec<Retry>,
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
        faults: Vec::new(),
        violations: Vec::new(),
    };
    let world = match World::new(seed, config.clone(), params.parties, applier, dir) {
        Ok(w) => w,
        Err(e) => {
            result.violations.push(Violation {
                invariant: "setup".into(),
                step_no: None,
                message: e,
            });
            return result;
        }
    };
    let world_config = world.config().clone();
    let mut work = SimRng::new(seed, WORKLOAD_STREAM);
    let generator = Generator::new(&mut work, &world_config);
    let mut runner = Runner {
        dir: Directory::new(params.parties),
        model: Model::new(),
        generator,
        work,
        timing: SimRng::new(seed, TIMING_STREAM),
        signing: SimRng::new(seed, SIGNING_STREAM),
        observed: 0,
        intents: Vec::new(),
        retries: Vec::new(),
        violations: Vec::new(),
        faults: Vec::new(),
        parties_made: 0,
        config: world_config,
        world,
    };
    runner.dir.set_now(runner.world.node(0).now_micros());
    runner.execute_all(params.steps);
    result.batches = runner.world.batches();
    result.intents = runner.intents;
    result.faults = runner.faults;
    result.violations = runner.violations;
    result
}

impl Runner {
    fn execute_all(&mut self, steps: u64) {
        for step_no in 1..=steps {
            let Some(step) = self
                .generator
                .next_step(&mut self.work, &self.model, &self.dir)
            else {
                break;
            };
            let intent = Intent {
                step_no,
                kind: step.kind(),
                expect: expect(&self.model, &step),
                step: step.clone(),
                submissions: Vec::new(),
                refused_at_intake: None,
                not_submitted: None,
            };
            self.intents.push(intent);
            let index = self.intents.len() - 1;
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                self.carry_out(index, &step)?;
                self.settle()
            }));
            match outcome {
                Ok(Ok(())) => {}
                Ok(Err(message)) => {
                    self.violations.push(Violation {
                        invariant: "I8".into(),
                        step_no: Some(step_no),
                        message: format!("step {step_no} ({:?}) failed: {message}", step.kind()),
                    });
                    return;
                }
                Err(payload) => {
                    self.violations.push(Violation {
                        invariant: "I8".into(),
                        step_no: Some(step_no),
                        message: format!(
                            "step {step_no} ({:?}) panicked: {}",
                            step.kind(),
                            panic_message(payload.as_ref())
                        ),
                    });
                    return;
                }
            }
        }
        let drained = catch_unwind(AssertUnwindSafe(|| self.drain()));
        match drained {
            Ok(Ok(())) => {}
            Ok(Err(message)) => self.violations.push(Violation {
                invariant: "I8".into(),
                step_no: None,
                message: format!("the drain failed: {message}"),
            }),
            Err(payload) => self.violations.push(Violation {
                invariant: "I8".into(),
                step_no: None,
                message: format!("the drain panicked: {}", panic_message(payload.as_ref())),
            }),
        }
    }

    /// Carry out one step, queueing a retry when no lane is available.
    fn carry_out(&mut self, index: usize, step: &Step) -> Result<(), String> {
        match self.execute(step) {
            Ok(ids) => self.intents[index].submissions.extend(ids),
            Err(Failure::Busy) => self.retries.push(Retry {
                intent: index,
                step: step.clone(),
                attempts: 0,
            }),
            Err(Failure::Other(why)) => self.intents[index].not_submitted = Some(why),
        }
        if let Step::MalformedBytes { bytes } = step {
            let refused = self
                .world
                .sequencer()
                .lock()
                .map_err(|_| "sequencer lock poisoned".to_string())?
                .submit_bytes(bytes, false)
                .is_err();
            self.intents[index].refused_at_intake = Some(refused);
        }
        Ok(())
    }

    fn fresh_submission_id(&mut self) -> SubmissionId {
        let mut id = [0u8; 16];
        self.signing.fill(&mut id);
        SubmissionId(id)
    }

    fn max_sequencing_time(&mut self) -> u64 {
        self.world.node(0).now_micros().saturating_add(
            self.config
                .submit
                .max_sequencing_ms
                .saturating_mul(MICROS_PER_MS),
        )
    }

    fn host(&self, party: &PartyId) -> Result<usize, Failure> {
        self.dir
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
        let sid = self
            .world
            .node(node)
            .submit_command(*party, command, Vec::new(), None, lane)?;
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
                let id = self
                    .world
                    .node(*node)
                    .create_party(&label)
                    .map_err(|e| Failure::Other(e.to_string()))?;
                self.dir.assign(id, *node);
                Ok(Vec::new())
            }
            Step::CreateLanes {
                party,
                kind,
                count,
                pinned_ttl_ms,
            } => {
                let node = self.host(party)?;
                let now = self.world.node(node).now_micros();
                let request = LaneRequest {
                    count: *count,
                    kind: Some(match kind {
                        LaneKind::Chain => PartyLaneKind::Chain,
                        LaneKind::Static => PartyLaneKind::Static,
                    }),
                    not_after: pinned_ttl_ms
                        .map(|ttl| now.saturating_add(ttl.saturating_mul(MICROS_PER_MS))),
                    ..LaneRequest::default()
                };
                let lanes = self.world.node(node).create_lanes(*party, request)?;
                if pinned_ttl_ms.is_some() {
                    for lane in lanes {
                        self.dir.mark_pinned(lane);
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
                self.world.node(node).revoke(*party, *lane)?;
                Ok(Vec::new())
            }
            Step::ScheduleQuantumDay { effective, .. } => {
                self.schedule_quantum_day(*effective)?;
                Ok(Vec::new())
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
        let sid = self.fresh_submission_id();
        let max_seq = self.max_sequencing_time();
        let mut auths = Vec::new();
        for party in std::iter::once(treasury_party).chain(members.iter()) {
            let node = self.host(party)?;
            auths.push(
                self.world
                    .node(node)
                    .authorize(*party, sid, max_seq, &command)?,
            );
        }
        let lead = self.host(treasury_party)?;
        let domain = self.world.node(lead).state().domain;
        let submission = new_submission(domain, sid, max_seq, command, auths);
        self.world
            .node(lead)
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
            .node(node)
            .keystore()
            .lane(lane)
            .cloned()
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
        let domain = self.world.node(node).state().domain;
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
            .node(node)
            .submit_envelope(&Envelope::Submission(submission))
            .map_err(|e| Failure::Other(e.to_string()))?;
        Ok(vec![sid])
    }

    /// A quantum-day record signed by `governance.threshold` of the world's members.
    fn schedule_quantum_day(&mut self, effective: u64) -> Result<(), Failure> {
        let domain = domain_id(self.world.genesis());
        let affected = vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()];
        let mut nonce = [0u8; 16];
        self.signing.fill(&mut nonce);
        let threshold = self.config.governance.threshold as usize;
        let approvals = self
            .world
            .governance()
            .iter()
            .enumerate()
            .take(threshold)
            .map(|(i, keys)| {
                approve_quantum_day(i as u32, keys, domain, effective, affected.clone(), nonce)
            })
            .collect();
        let record = new_quantum_day(domain, effective, affected, nonce, approvals);
        self.world
            .sequencer()
            .lock()
            .map_err(|_| Failure::Other("sequencer lock poisoned".into()))?
            .submit_bytes(&to_bytes(&Envelope::QuantumDay(record)), false)
            .map_err(|r| Failure::Other(format!("the sequencer refused the record: {r:?}")))?;
        Ok(())
    }

    /// Let a seeded amount of time pass, order what is queued, let every participant
    /// catch up, and feed the new entries to the model.
    fn settle(&mut self) -> Result<(), String> {
        let ms = self
            .timing
            .below(self.config.batch.interval_ms.saturating_add(1));
        self.world.advance_ms(ms);
        self.world.tick()?;
        self.world.sync_all().map_err(|e| e.to_string())?;
        self.dir.set_now(self.world.node(0).now_micros());
        self.observe_new_batches()?;
        self.pump_retries();
        Ok(())
    }

    fn observe_new_batches(&mut self) -> Result<(), String> {
        let fresh: Vec<Batch> = self
            .world
            .sequencer()
            .lock()
            .map_err(|_| "sequencer lock poisoned".to_string())?
            .batches_from(self.observed + 1);
        for batch in fresh {
            for entry in &batch.entries {
                let outcome = entry
                    .outcome()
                    .unwrap_or(Outcome::Rejected(hw_types::reject::Reject::Malformed));
                self.model
                    .observe(entry.record_time, &entry.envelope, outcome);
            }
            self.observed = batch.header.height;
        }
        Ok(())
    }

    /// Steps that found no lane are tried again, up to a bound.
    fn pump_retries(&mut self) {
        let queue = std::mem::take(&mut self.retries);
        for mut retry in queue {
            match self.execute(&retry.step) {
                Ok(ids) => self.intents[retry.intent].submissions.extend(ids),
                Err(Failure::Busy) if retry.attempts + 1 < MAX_RETRY_ATTEMPTS => {
                    retry.attempts += 1;
                    self.retries.push(retry);
                }
                Err(Failure::Busy) => {
                    self.intents[retry.intent].not_submitted =
                        Some("no lane became available".into());
                }
                Err(Failure::Other(why)) => self.intents[retry.intent].not_submitted = Some(why),
            }
        }
    }

    /// Commands still on their way: in flight on a lane, or waiting in the sequencer.
    fn pending_commands(&mut self) -> usize {
        let hosted: BTreeSet<(PartyId, usize)> = self.dir.hosted().map(|(p, n)| (*p, *n)).collect();
        let mut in_flight = 0;
        for (party, node) in hosted {
            in_flight += self
                .world
                .node(node)
                .lanes(&party)
                .lanes
                .iter()
                .map(|l| l.in_flight)
                .sum::<usize>();
        }
        let queued = self
            .world
            .sequencer()
            .lock()
            .map(|s| s.queue_snapshot().len())
            .unwrap_or(0);
        in_flight + queued + self.retries.len()
    }

    /// Move time past `submit.max_sequencing_ms` and sequence a throwaway registration per
    /// round, so record time moves and every in-flight submission is either sequenced or
    /// seen to be stale, until nothing is pending or a bound is reached.
    fn drain(&mut self) -> Result<(), String> {
        let interval = self.config.batch.interval_ms.max(1);
        let window = self.config.submit.max_sequencing_ms;
        self.world.advance_ms(window.saturating_add(interval));
        let rounds = window.div_ceil(interval).saturating_add(DRAIN_SLACK_ROUNDS);
        for _ in 0..rounds {
            self.parties_made += 1;
            let label = format!("drain{}", self.parties_made);
            self.world
                .node(0)
                .create_party(&label)
                .map_err(|e| e.to_string())?;
            self.world.advance_ms(interval);
            self.world.tick()?;
            self.world.sync_all().map_err(|e| e.to_string())?;
            self.dir.set_now(self.world.node(0).now_micros());
            self.observe_new_batches()?;
            self.pump_retries();
            if self.pending_commands() == 0 {
                break;
            }
        }
        Ok(())
    }
}
