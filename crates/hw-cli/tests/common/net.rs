// SPDX-License-Identifier: Apache-2.0

//! The network counterpart of `Tamper`: it wraps the in-process network and alters one
//! value on its way out to a scenario.

#![allow(dead_code)]

use hw_cli::client::{
    ApiError, CommandRequest, ContractView, DomainView, Health, LaneListing, LinkView,
    ParticipantApi, ReassignmentEntry, ReassignmentsView, SubmissionView,
};
use hw_cli::demo::adversary_api::AdversaryApi;
use hw_cli::demo::env::Who;
use hw_cli::demo::net_env::{Domain, NetEnv};
use hw_cli::demo::net_inproc::NetInProcEnv;
use hw_cli::demo::{registered, run_scenarios_with};
use hw_crypto::traits::KeyPair;
use hw_participant::LaneRequest;
use hw_types::batch::{Batch, Evidence};
use hw_types::config::Config;
use hw_types::genesis::{DomainGenesis, Genesis};
use hw_types::ids::{ContractId, DelegationId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{Authorization, Command};
use hw_types::reject::Outcome;
use std::cell::RefCell;
use std::rc::Rc;

/// What a participant is asked, with the domain the question is scoped to.
type Rule<T> = Box<dyn FnMut(Who, &str, &mut T)>;

type BatchRule = Box<dyn FnMut(Domain, &mut Vec<Batch>)>;
type DayRule = Box<dyn FnMut(Domain, &mut Outcome)>;

/// The alterations to apply, each given the value about to be returned.
#[derive(Default)]
pub struct NetRules {
    pub batches: Vec<BatchRule>,
    pub lanes: Vec<Rule<LaneListing>>,
    pub contracts: Vec<Rule<Vec<ContractView>>>,
    pub health: Vec<Rule<Health>>,
    pub links: Vec<Rule<Vec<LinkView>>>,
    pub reassignments: Vec<Rule<ReassignmentsView>>,
    pub entry: Vec<Rule<ReassignmentEntry>>,
    pub evidence: Vec<Rule<Option<Evidence>>>,
    pub quantum_day: Vec<DayRule>,
}

type Inner = Rc<RefCell<NetInProcEnv>>;
type Shared = Rc<RefCell<NetRules>>;

struct Proxy {
    who: Who,
    domain: Option<String>,
    inner: Inner,
    rules: Shared,
}

impl Proxy {
    fn with<R>(&self, f: impl FnOnce(&mut dyn ParticipantApi) -> R) -> R {
        let mut env = self.inner.borrow_mut();
        let api = env.participant(self.who);
        // One participant serves every proxy call, so say which domain this one means.
        let _ = api.select_domain(self.domain.as_deref());
        f(api)
    }

    fn domain(&self) -> String {
        self.domain.clone().unwrap_or_default()
    }
}

/// A call whose successful answer the rules of one kind may alter.
macro_rules! altered {
    ($self:ident, $kind:ident, $call:expr) => {{
        let domain = $self.domain();
        let mut out = $self.with($call);
        if let Ok(value) = &mut out {
            for rule in $self.rules.borrow_mut().$kind.iter_mut() {
                rule($self.who, &domain, value);
            }
        }
        out
    }};
}

impl ParticipantApi for Proxy {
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
    fn create_lanes(
        &mut self,
        party: PartyId,
        req: &LaneRequest,
    ) -> Result<Vec<DelegationId>, ApiError> {
        self.with(|p| p.create_lanes(party, req))
    }
    fn lanes(&mut self, party: PartyId) -> Result<LaneListing, ApiError> {
        altered!(self, lanes, |p| p.lanes(party))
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
        self.with(|p| p.submission(id))
    }
    fn contracts(
        &mut self,
        template: Option<&str>,
        party: Option<PartyId>,
    ) -> Result<Vec<ContractView>, ApiError> {
        altered!(self, contracts, |p| p.contracts(template, party))
    }
    fn evidence(&mut self, id: SubmissionId) -> Result<Option<Evidence>, ApiError> {
        altered!(self, evidence, |p| p.evidence(id))
    }
    fn revoke(&mut self, party: PartyId, delegation: DelegationId) -> Result<(), ApiError> {
        self.with(|p| p.revoke(party, delegation))
    }
    fn health(&mut self) -> Result<Health, ApiError> {
        altered!(self, health, |p| p.health())
    }
    fn held(&mut self) -> Result<Vec<Vec<u8>>, ApiError> {
        self.with(|p| p.held())
    }
    fn select_domain(&mut self, domain: Option<&str>) -> Result<(), ApiError> {
        self.domain = domain.map(str::to_string);
        Ok(())
    }
    fn domains(&mut self) -> Result<Vec<DomainView>, ApiError> {
        self.with(|p| p.domains())
    }
    fn links(&mut self) -> Result<Vec<LinkView>, ApiError> {
        altered!(self, links, |p| p.links())
    }
    fn reassignments(&mut self) -> Result<ReassignmentsView, ApiError> {
        altered!(self, reassignments, |p| p.reassignments())
    }
    fn reassign(
        &mut self,
        contract: ContractId,
        from: &str,
        to: &str,
        party: PartyId,
    ) -> Result<ReassignmentEntry, ApiError> {
        altered!(self, entry, |p| p.reassign(contract, from, to, party))
    }
    fn reclaim(
        &mut self,
        id: ReassignmentId,
        party: PartyId,
    ) -> Result<ReassignmentEntry, ApiError> {
        altered!(self, entry, |p| p.reclaim(id, party))
    }
    fn registration(&mut self, party: PartyId) -> Result<Vec<u8>, ApiError> {
        self.with(|p| p.registration(party))
    }
    fn relay_registration(&mut self, envelope: &[u8]) -> Result<(PartyId, String), ApiError> {
        self.with(|p| p.relay_registration(envelope))
    }
}

pub struct NetTamper {
    inner: Inner,
    rules: Shared,
    config: Config,
    proxies: [Proxy; 3],
}

impl NetTamper {
    pub fn new(env: NetInProcEnv, rules: NetRules) -> NetTamper {
        let config = env.config().clone();
        let inner = Rc::new(RefCell::new(env));
        let rules = Rc::new(RefCell::new(rules));
        let proxies = [Who::A, Who::B, Who::C].map(|who| Proxy {
            who,
            domain: None,
            inner: inner.clone(),
            rules: rules.clone(),
        });
        NetTamper {
            inner,
            rules,
            config,
            proxies,
        }
    }
}

impl NetEnv for NetTamper {
    fn participant(&mut self, who: Who) -> &mut dyn ParticipantApi {
        let i = match who {
            Who::A => 0,
            Who::B => 1,
            Who::C => 2,
        };
        &mut self.proxies[i]
    }
    fn settle(&mut self) {
        self.inner.borrow_mut().settle();
    }
    fn wait_ms(&mut self, ms: u64) {
        self.inner.borrow_mut().wait_ms(ms);
    }
    fn now_micros(&mut self, domain: Domain) -> u64 {
        self.inner.borrow_mut().now_micros(domain)
    }
    fn batches(&mut self, domain: Domain, from: u64) -> Vec<Batch> {
        let mut out = self.inner.borrow_mut().batches(domain, from);
        for rule in self.rules.borrow_mut().batches.iter_mut() {
            rule(domain, &mut out);
        }
        out
    }
    fn genesis(&mut self, domain: Domain) -> Genesis {
        self.inner.borrow_mut().genesis(domain)
    }
    fn domain_genesis(&mut self, domain: Domain) -> DomainGenesis {
        self.inner.borrow_mut().domain_genesis(domain)
    }
    fn submit_raw(&mut self, domain: Domain, bytes: &[u8]) -> Result<(), String> {
        self.inner.borrow_mut().submit_raw(domain, bytes)
    }
    fn escrow_secret(&mut self, pk: &[u8]) -> Option<Vec<u8>> {
        self.inner.borrow_mut().escrow_secret(pk)
    }
    fn config(&self) -> &Config {
        &self.config
    }
    fn governance_keys(&mut self, domain: Domain) -> Vec<KeyPair> {
        self.inner.borrow_mut().governance_keys(domain)
    }
    fn schedule_quantum_day(&mut self, domain: Domain, effective: u64, signers: &[u32]) -> Outcome {
        let mut outcome = self
            .inner
            .borrow_mut()
            .schedule_quantum_day(domain, effective, signers);
        for rule in self.rules.borrow_mut().quantum_day.iter_mut() {
            rule(domain, &mut outcome);
        }
        outcome
    }
    fn adversary(&mut self) -> Option<&mut dyn AdversaryApi> {
        None
    }
}

/// Run network scenario `id` in process behind a `NetTamper` carrying `rules`.
pub fn run_net_tampered(id: &str, rules: NetRules) -> super::Tampered {
    let scenario = registered()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no scenario {id}"));
    let dir = tempfile::tempdir().unwrap();
    let mut rules = Some(rules);
    let summary = run_scenarios_with(
        &[scenario],
        Some(dir.path()),
        &mut |sc| Err(format!("{} is not a network scenario", sc.id)),
        &mut |sc| {
            let inner = NetInProcEnv::for_scenario(sc)?;
            let rules = rules.take().ok_or("the environment is built once")?;
            Ok(Box::new(NetTamper::new(inner, rules)))
        },
    )
    .unwrap();
    super::tampered(id, dir.path(), summary.all_passed())
}
