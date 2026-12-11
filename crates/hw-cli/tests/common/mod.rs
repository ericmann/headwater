// SPDX-License-Identifier: Apache-2.0

//! The negative-control harness: `Tamper` wraps a scenario's in-process environment
//! and alters one value on its way out, so a test can check that the assertion that
//! reads that value notices.

// Each test binary uses its own half of this module.
#![allow(dead_code)]

pub mod net;

use hw_cli::client::{
    AlgorithmView, ApiError, CommandRequest, ContractView, Health, LaneListing, ParticipantApi,
    SubmissionView,
};
use hw_cli::demo::adversary_api::{AdversaryApi, FrontRunView, ObservedView};
use hw_cli::demo::env::{DemoEnv, Who};
use hw_cli::demo::inproc::InProcEnv;
use hw_cli::demo::{registered, run_scenarios_in, settings_of};
use hw_participant::LaneRequest;
use hw_types::batch::{Batch, Evidence};
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{ContractId, DelegationId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command};
use hw_types::reject::Outcome;
use std::cell::RefCell;
use std::rc::Rc;

type BatchRule = Box<dyn FnMut(&mut Vec<Batch>)>;
type HealthRule = Box<dyn FnMut(Who, &mut Health)>;
type LanesRule = Box<dyn FnMut(Who, &mut LaneListing)>;
type ContractsRule = Box<dyn FnMut(Who, &mut Vec<ContractView>)>;
type EvidenceRule = Box<dyn FnMut(Who, &mut Option<Evidence>)>;
type SubmissionRule = Box<dyn FnMut(Who, &mut SubmissionView)>;
type OutcomeRule = Box<dyn FnMut(&mut Outcome)>;
type SealedRule = Box<dyn FnMut(&mut Result<(), String>)>;
type AlgorithmsRule = Box<dyn FnMut(Who, &mut Option<AlgorithmView>)>;
type DependencyRule = Box<dyn FnMut(&mut Vec<String>)>;
type BytesRule = Box<dyn FnMut(&str, &mut Result<Vec<u8>, String>)>;
type ForgedEvidenceRule = Box<dyn FnMut(&mut Result<Evidence, String>)>;
type FrontRunRule = Box<dyn FnMut(&mut Result<FrontRunView, String>)>;
type ObservedRule = Box<dyn FnMut(&mut Result<ObservedView, String>)>;

/// The alterations to apply, each given the value about to be returned. Rules may
/// keep state: a closure that counts its calls applies from the n-th call on.
#[derive(Default)]
pub struct Rules {
    pub batches: Vec<BatchRule>,
    pub health: Vec<HealthRule>,
    pub lanes: Vec<LanesRule>,
    pub contracts: Vec<ContractsRule>,
    pub evidence: Vec<EvidenceRule>,
    pub submission: Vec<SubmissionRule>,
    pub quantum_day: Vec<OutcomeRule>,
    /// What the ordering service said to a sealed body sent straight to it.
    pub sealed: Vec<SealedRule>,
    /// What a participant reports of the domain's algorithms and retirements.
    pub algorithms: Vec<AlgorithmsRule>,
    pub dependencies: Vec<DependencyRule>,
    /// Adversary replies, each given the method's name where the reply type is shared.
    pub adversary_bytes: Vec<BytesRule>,
    pub adversary_evidence: Vec<ForgedEvidenceRule>,
    pub adversary_front_run: Vec<FrontRunRule>,
    pub adversary_observed: Vec<ObservedRule>,
}

type Inner = Rc<RefCell<Box<dyn DemoEnv>>>;
type SharedRules = Rc<RefCell<Rules>>;

struct ParticipantProxy {
    who: Who,
    inner: Inner,
    rules: SharedRules,
}

impl ParticipantProxy {
    fn with<R>(&self, f: impl FnOnce(&mut dyn ParticipantApi) -> R) -> R {
        let mut env = self.inner.borrow_mut();
        f(env.participant(self.who))
    }
}

impl ParticipantApi for ParticipantProxy {
    fn create_party(&mut self, label: &str) -> Result<PartyId, ApiError> {
        self.with(|p| p.create_party(label))
    }

    fn create_party_with(
        &mut self,
        label: &str,
        root_alg: Option<&str>,
    ) -> Result<PartyId, ApiError> {
        self.with(|p| p.create_party_with(label, root_alg))
    }

    fn algorithms(&mut self) -> Result<Option<AlgorithmView>, ApiError> {
        let mut out = self.with(|p| p.algorithms());
        if let Ok(view) = &mut out {
            for rule in self.rules.borrow_mut().algorithms.iter_mut() {
                rule(self.who, view);
            }
        }
        out
    }

    fn create_lanes(
        &mut self,
        party: PartyId,
        req: &LaneRequest,
    ) -> Result<Vec<DelegationId>, ApiError> {
        self.with(|p| p.create_lanes(party, req))
    }

    fn lanes(&mut self, party: PartyId) -> Result<LaneListing, ApiError> {
        let mut out = self.with(|p| p.lanes(party));
        if let Ok(listing) = &mut out {
            for rule in self.rules.borrow_mut().lanes.iter_mut() {
                rule(self.who, listing);
            }
        }
        out
    }

    fn submit_command(&mut self, req: &CommandRequest) -> Result<SubmissionId, ApiError> {
        self.with(|p| p.submit_command(req))
    }

    fn authorize(
        &mut self,
        party: PartyId,
        submission_id: SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Result<Authorization, ApiError> {
        self.with(|p| p.authorize(party, submission_id, max_sequencing_time, command))
    }

    fn submission(&mut self, id: SubmissionId) -> Result<SubmissionView, ApiError> {
        let mut out = self.with(|p| p.submission(id));
        if let Ok(view) = &mut out {
            for rule in self.rules.borrow_mut().submission.iter_mut() {
                rule(self.who, view);
            }
        }
        out
    }

    fn contracts(
        &mut self,
        template: Option<&str>,
        party: Option<PartyId>,
    ) -> Result<Vec<ContractView>, ApiError> {
        let mut out = self.with(|p| p.contracts(template, party));
        if let Ok(list) = &mut out {
            for rule in self.rules.borrow_mut().contracts.iter_mut() {
                rule(self.who, list);
            }
        }
        out
    }

    fn evidence(&mut self, id: SubmissionId) -> Result<Option<Evidence>, ApiError> {
        let mut out = self.with(|p| p.evidence(id));
        if let Ok(ev) = &mut out {
            for rule in self.rules.borrow_mut().evidence.iter_mut() {
                rule(self.who, ev);
            }
        }
        out
    }

    fn revoke(&mut self, party: PartyId, delegation: DelegationId) -> Result<(), ApiError> {
        self.with(|p| p.revoke(party, delegation))
    }

    fn health(&mut self) -> Result<Health, ApiError> {
        let mut out = self.with(|p| p.health());
        if let Ok(h) = &mut out {
            for rule in self.rules.borrow_mut().health.iter_mut() {
                rule(self.who, h);
            }
        }
        out
    }

    fn held(&mut self) -> Result<Vec<Vec<u8>>, ApiError> {
        self.with(|p| p.held())
    }
}

struct AdversaryProxy {
    inner: Inner,
    rules: SharedRules,
}

impl AdversaryProxy {
    fn call<R>(&self, f: impl FnOnce(&mut dyn AdversaryApi) -> R) -> R {
        let mut env = self.inner.borrow_mut();
        f(env
            .adversary()
            .expect("the inner environment has an adversary"))
    }

    fn bytes(&self, method: &str, mut out: Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
        for rule in self.rules.borrow_mut().adversary_bytes.iter_mut() {
            rule(method, &mut out);
        }
        out
    }
}

impl AdversaryApi for AdversaryProxy {
    fn forge_reuse(
        &mut self,
        pk: &[u8],
        party: PartyId,
        command: &Command,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        let out = self.call(|a| a.forge_reuse(pk, party, command, tau_ms));
        self.bytes("forge_reuse", out)
    }

    fn forge_backdated(
        &mut self,
        pk: &[u8],
        party: PartyId,
        command: &Command,
        claimed_index: u64,
        max_sequencing_time: u64,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        let out = self.call(|a| {
            a.forge_backdated(
                pk,
                party,
                command,
                claimed_index,
                max_sequencing_time,
                tau_ms,
            )
        });
        self.bytes("forge_backdated", out)
    }

    fn forge_delegation(
        &mut self,
        pk: &[u8],
        party: PartyId,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        let out = self.call(|a| a.forge_delegation(pk, party, tau_ms));
        self.bytes("forge_delegation", out)
    }

    fn forge_evidence(
        &mut self,
        pk: &[u8],
        party: PartyId,
        genuine: &Evidence,
        command: &Command,
        tau_ms: Option<u64>,
    ) -> Result<Evidence, String> {
        let mut out = self.call(|a| a.forge_evidence(pk, party, genuine, command, tau_ms));
        for rule in self.rules.borrow_mut().adversary_evidence.iter_mut() {
            rule(&mut out);
        }
        out
    }

    fn front_run(
        &mut self,
        contract: ContractId,
        new_owner: PartyId,
        tau_ms: Option<u64>,
    ) -> Result<FrontRunView, String> {
        let mut out = self.call(|a| a.front_run(contract, new_owner, tau_ms));
        for rule in self.rules.borrow_mut().adversary_front_run.iter_mut() {
            rule(&mut out);
        }
        out
    }

    fn observed(&mut self) -> Result<ObservedView, String> {
        let mut out = self.call(|a| a.observed());
        for rule in self.rules.borrow_mut().adversary_observed.iter_mut() {
            rule(&mut out);
        }
        out
    }
}

/// A `DemoEnv` that forwards to an inner environment and applies `Rules` to what
/// comes back.
pub struct Tamper {
    inner: Inner,
    rules: SharedRules,
    config: Config,
    proxies: [ParticipantProxy; 3],
    adversary: Option<AdversaryProxy>,
}

impl Tamper {
    pub fn new(mut inner: Box<dyn DemoEnv>, rules: Rules) -> Tamper {
        let config = inner.config().clone();
        let has_adversary = inner.adversary().is_some();
        let inner: Inner = Rc::new(RefCell::new(inner));
        let rules: SharedRules = Rc::new(RefCell::new(rules));
        let proxy = |who| ParticipantProxy {
            who,
            inner: inner.clone(),
            rules: rules.clone(),
        };
        Tamper {
            proxies: [proxy(Who::A), proxy(Who::B), proxy(Who::C)],
            adversary: has_adversary.then(|| AdversaryProxy {
                inner: inner.clone(),
                rules: rules.clone(),
            }),
            inner,
            rules,
            config,
        }
    }
}

impl DemoEnv for Tamper {
    fn participant(&mut self, who: Who) -> &mut dyn ParticipantApi {
        let at = match who {
            Who::A => 0,
            Who::B => 1,
            Who::C => 2,
        };
        &mut self.proxies[at]
    }

    fn settle(&mut self) {
        self.inner.borrow_mut().settle()
    }

    fn wait_ms(&mut self, ms: u64) {
        self.inner.borrow_mut().wait_ms(ms)
    }

    fn now_micros(&mut self) -> u64 {
        self.inner.borrow_mut().now_micros()
    }

    fn batches(&mut self, from: u64) -> Vec<Batch> {
        let mut out = self.inner.borrow_mut().batches(from);
        for rule in self.rules.borrow_mut().batches.iter_mut() {
            rule(&mut out);
        }
        out
    }

    fn genesis(&mut self) -> Genesis {
        self.inner.borrow_mut().genesis()
    }

    fn domain_genesis(&mut self) -> hw_types::genesis::DomainGenesis {
        self.inner.borrow_mut().domain_genesis()
    }

    fn submit_sealed_raw(
        &mut self,
        form: hw_types::genesis::SealedForm,
        bytes: &[u8],
    ) -> Result<(), String> {
        let mut out = self.inner.borrow_mut().submit_sealed_raw(form, bytes);
        for rule in self.rules.borrow_mut().sealed.iter_mut() {
            rule(&mut out);
        }
        out
    }

    fn submit_raw(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.inner.borrow_mut().submit_raw(bytes)
    }

    fn escrow_secret(&mut self, pk: &[u8]) -> Option<Vec<u8>> {
        self.inner.borrow_mut().escrow_secret(pk)
    }

    fn config(&self) -> &Config {
        &self.config
    }

    fn schedule_quantum_day(&mut self, effective: u64, signers: &[u32]) -> Outcome {
        let mut out = self
            .inner
            .borrow_mut()
            .schedule_quantum_day(effective, signers);
        for rule in self.rules.borrow_mut().quantum_day.iter_mut() {
            rule(&mut out);
        }
        out
    }

    fn schedule_quantum_day_for(
        &mut self,
        effective: u64,
        signers: &[u32],
        affected: &[u8],
    ) -> Outcome {
        let mut out = self
            .inner
            .borrow_mut()
            .schedule_quantum_day_for(effective, signers, affected);
        for rule in self.rules.borrow_mut().quantum_day.iter_mut() {
            rule(&mut out);
        }
        out
    }

    fn dependency_names(&mut self) -> Vec<String> {
        let mut out = self.inner.borrow_mut().dependency_names();
        for rule in self.rules.borrow_mut().dependencies.iter_mut() {
            rule(&mut out);
        }
        out
    }

    fn adversary(&mut self) -> Option<&mut dyn AdversaryApi> {
        self.adversary.as_mut().map(|a| a as &mut dyn AdversaryApi)
    }
}

/// What a tampered run produced.
pub struct Tampered {
    pub passed: bool,
    /// The transcript's text lines.
    pub lines: Vec<String>,
    /// The ids of the numbered assertions that did not hold.
    pub failed: Vec<String>,
}

/// Run scenario `id` in process behind a `Tamper` carrying `rules`.
pub fn run_tampered(id: &str, rules: Rules) -> Tampered {
    let scenario = registered()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no scenario {id}"));
    let dir = tempfile::tempdir().unwrap();
    let mut rules = Some(rules);
    let summary = run_scenarios_in(&[scenario], Some(dir.path()), &mut |sc| {
        let settings = settings_of(sc);
        let inner = InProcEnv::new(&settings)?;
        let rules = rules.take().ok_or("the environment is built once")?;
        Ok(Box::new(Tamper::new(Box::new(inner), rules)))
    })
    .unwrap();
    tampered(id, dir.path(), summary.all_passed())
}

/// What a run behind a tamper wrote.
pub fn tampered(id: &str, dir: &std::path::Path, passed: bool) -> Tampered {
    let text = std::fs::read_to_string(dir.join(format!("{id}.txt"))).unwrap();
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap())
            .unwrap();
    let failed = json["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "assertion" && e["holds"] == false)
        .map(|e| e["assertion"].as_str().unwrap().to_string())
        .collect();
    Tampered {
        passed,
        lines: text.lines().map(str::to_string).collect(),
        failed,
    }
}
