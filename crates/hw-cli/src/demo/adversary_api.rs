// SPDX-License-Identifier: Apache-2.0

//! What a scenario asks of the simulated quantum adversary, in process or over HTTP.
//! Both implementations obey the same rule: a key is handed over only after its
//! public half has been observed, and only after tau.

use hw_adversary::forge::{self, Victim};
use hw_adversary::{
    EscrowReader, FrontRunError, MemoryUpstream, Observed, Plan, QueueAccess, Source, Upstream,
    front_run, resolve_tau,
};
use hw_sequencer::{Clock, Sequencer, TestClock};
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::hexfmt;
use hw_types::ids::{ContractId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Microseconds per millisecond.
const MICROS_PER_MS: u64 = 1_000;

/// How long one call to the adversary service may take: the scenario budget.
pub fn http_timeout(config: &Config) -> Duration {
    Duration::from_secs(config.demo.max_scenario_secs.max(1))
}

/// Pause between retries while the service has not yet seen the public key in the
/// batch feed: one batch interval.
pub fn observe_pause(config: &Config) -> Duration {
    Duration::from_millis(config.batch.interval_ms.max(1))
}

/// How many times a request is repeated in that window: the scenario budget over
/// the pause.
pub fn observe_retries(config: &Config) -> u64 {
    let pause_ms = config.batch.interval_ms.max(1);
    config
        .demo
        .max_scenario_secs
        .saturating_mul(1000)
        .checked_div(pause_ms)
        .unwrap_or(0)
}

/// Keys the adversary has seen, by where it first saw them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservedView {
    pub total: u64,
    pub batch: u64,
    pub tap: u64,
    pub queue: u64,
    /// Keys seen on the wire or in the queue before any batch published them.
    pub keys_seen_early: u64,
}

/// What a front-run did.
#[derive(Clone, Debug)]
pub struct FrontRunView {
    /// The canonical envelope that was inserted.
    pub envelope: Vec<u8>,
    pub honest_submission_id: SubmissionId,
    pub observed_at: u64,
    pub inserted_at: u64,
}

pub trait AdversaryApi {
    /// A new submission signed with the already-revealed key for `pk`; it is
    /// submitted to the sequencer. Returns its canonical envelope bytes.
    fn forge_reuse(
        &mut self,
        pk: &[u8],
        party: PartyId,
        command: &Command,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String>;

    /// The same with a claimed index and a `max_sequencing_time` of its own choosing.
    fn forge_backdated(
        &mut self,
        pk: &[u8],
        party: PartyId,
        command: &Command,
        claimed_index: u64,
        max_sequencing_time: u64,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String>;

    /// A `Delegation` whose root signature is made with the recovered classical key.
    fn forge_delegation(
        &mut self,
        pk: &[u8],
        party: PartyId,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String>;

    /// A forged "historical" evidence bundle next to the genuine one.
    fn forge_evidence(
        &mut self,
        pk: &[u8],
        party: PartyId,
        genuine: &Evidence,
        command: &Command,
        tau_ms: Option<u64>,
    ) -> Result<Evidence, String>;

    /// Scenario S12: overtake a queued submission with a transfer of `contract`.
    fn front_run(
        &mut self,
        contract: ContractId,
        new_owner: PartyId,
        tau_ms: Option<u64>,
    ) -> Result<FrontRunView, String>;

    fn observed(&mut self) -> Result<ObservedView, String>;
}

// ---- over HTTP -----------------------------------------------------------------

pub struct HttpAdversary {
    base: String,
    agent: ureq::Agent,
    retries: u64,
    pause: Duration,
}

impl HttpAdversary {
    pub fn new(base: &str, config: &Config) -> HttpAdversary {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(http_timeout(config)))
            .http_status_as_error(false)
            .build()
            .into();
        HttpAdversary {
            base: base.trim_end_matches('/').to_string(),
            agent,
            retries: observe_retries(config),
            pause: observe_pause(config),
        }
    }

    fn call(&mut self, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
        let url = format!("{}{}", self.base, path);
        for attempt in 0..=self.retries {
            let result = match (&body, method) {
                (Some(b), _) => self
                    .agent
                    .post(&url)
                    .header("content-type", "application/json")
                    .send(b.to_string()),
                (None, _) => self.agent.get(&url).call(),
            };
            let mut resp = result.map_err(|e| e.to_string())?;
            let status = resp.status().as_u16();
            let text = resp
                .body_mut()
                .read_to_string()
                .map_err(|e| e.to_string())?;
            let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if status == 200 {
                return Ok(v);
            }
            // The service follows the batch feed in the background; give it a moment
            // to see a key that was only just published.
            if status == 404 && attempt < self.retries {
                std::thread::sleep(self.pause);
                continue;
            }
            let why = v.get("error").and_then(Value::as_str).unwrap_or(&text);
            return Err(format!("adversary: status {status}: {why}"));
        }
        Err("adversary: the key was never observed".to_string())
    }

    fn envelope_bytes(v: &Value) -> Result<Vec<u8>, String> {
        v.get("envelope_hex")
            .and_then(Value::as_str)
            .and_then(hexfmt::decode)
            .ok_or_else(|| "adversary: no envelope in the reply".to_string())
    }
}

fn tau_json(mut v: Value, tau_ms: Option<u64>) -> Value {
    if let Some(t) = tau_ms {
        v["tau_ms"] = json!(t);
    }
    v
}

impl AdversaryApi for HttpAdversary {
    fn forge_reuse(
        &mut self,
        pk: &[u8],
        party: PartyId,
        command: &Command,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        let body = tau_json(
            json!({
                "pk_hex": hexfmt::encode(pk),
                "party": party.to_hex(),
                "command_hex": hexfmt::encode(&to_bytes(command)),
            }),
            tau_ms,
        );
        Self::envelope_bytes(&self.call("POST", "/v1/forge/reuse", Some(body))?)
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
        let body = tau_json(
            json!({
                "pk_hex": hexfmt::encode(pk),
                "party": party.to_hex(),
                "command_hex": hexfmt::encode(&to_bytes(command)),
                "claimed_index": claimed_index,
                "max_sequencing_time": max_sequencing_time,
            }),
            tau_ms,
        );
        Self::envelope_bytes(&self.call("POST", "/v1/forge/backdated", Some(body))?)
    }

    fn forge_delegation(
        &mut self,
        pk: &[u8],
        party: PartyId,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        let body = tau_json(
            json!({"pk_hex": hexfmt::encode(pk), "party": party.to_hex()}),
            tau_ms,
        );
        Self::envelope_bytes(&self.call("POST", "/v1/forge/delegation", Some(body))?)
    }

    fn forge_evidence(
        &mut self,
        pk: &[u8],
        party: PartyId,
        genuine: &Evidence,
        command: &Command,
        tau_ms: Option<u64>,
    ) -> Result<Evidence, String> {
        let body = tau_json(
            json!({
                "pk_hex": hexfmt::encode(pk),
                "party": party.to_hex(),
                "command_hex": hexfmt::encode(&to_bytes(command)),
                "evidence_hex": hexfmt::encode(&to_bytes(genuine)),
            }),
            tau_ms,
        );
        let v = self.call("POST", "/v1/forge/evidence", Some(body))?;
        let bytes = v
            .get("evidence_hex")
            .and_then(Value::as_str)
            .and_then(hexfmt::decode)
            .ok_or("adversary: no evidence in the reply")?;
        from_bytes(&bytes, u32::MAX).map_err(|e| format!("adversary: bad evidence: {e:?}"))
    }

    fn front_run(
        &mut self,
        contract: ContractId,
        new_owner: PartyId,
        tau_ms: Option<u64>,
    ) -> Result<FrontRunView, String> {
        let body = tau_json(
            json!({"contract_id": contract.to_hex(), "new_owner": new_owner.to_hex()}),
            tau_ms,
        );
        let v = self.call("POST", "/v1/front-run", Some(body))?;
        let sid = v
            .get("honest_submission_id")
            .and_then(Value::as_str)
            .and_then(hexfmt::decode)
            .and_then(|b| <[u8; 16]>::try_from(b).ok())
            .ok_or("adversary: no honest submission id in the reply")?;
        Ok(FrontRunView {
            envelope: Self::envelope_bytes(&v)?,
            honest_submission_id: SubmissionId(sid),
            observed_at: v.get("observed_at").and_then(Value::as_u64).unwrap_or(0),
            inserted_at: v.get("inserted_at").and_then(Value::as_u64).unwrap_or(0),
        })
    }

    fn observed(&mut self) -> Result<ObservedView, String> {
        let v = self.call("GET", "/v1/observed", None)?;
        let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
        Ok(ObservedView {
            total: n("total"),
            batch: n("batch"),
            tap: n("tap"),
            queue: n("queue"),
            keys_seen_early: n("keys_seen_early"),
        })
    }
}

// ---- in process ----------------------------------------------------------------

/// The adversary over the `hw_adversary` library, beside the in-process sequencer.
pub struct LocalAdversary {
    config: Config,
    escrow: EscrowReader,
    observed: Arc<Mutex<Observed>>,
    seq: Arc<Mutex<Sequencer>>,
    upstream: MemoryUpstream,
    clock: Arc<TestClock>,
    /// Lets `micros` of in-process time pass, ticking the sequencer when it is due.
    pass: Arc<dyn Fn(u64) + Send + Sync>,
    /// The sequencer's pre-ordering queue may be read and written (`HW_DEBUG_QUEUE`).
    queue_enabled: bool,
    domain: DomainId,
}

/// The queue of the in-process sequencer, refused unless the debug setting is on.
struct GatedQueue<'a> {
    inner: &'a MemoryUpstream,
    enabled: bool,
}

impl QueueAccess for GatedQueue<'_> {
    fn snapshot(&self) -> Result<Vec<Envelope>, String> {
        if !self.enabled {
            return Err("the debug queue is not enabled".to_string());
        }
        self.inner.snapshot()
    }

    fn insert_front(&self, envelope: &Envelope) -> Result<(), String> {
        if !self.enabled {
            return Err("the debug queue is not enabled".to_string());
        }
        self.inner.insert_front(envelope)
    }
}

impl LocalAdversary {
    pub fn new(
        config: Config,
        escrow: EscrowReader,
        observed: Arc<Mutex<Observed>>,
        seq: Arc<Mutex<Sequencer>>,
        clock: Arc<TestClock>,
        pass: Arc<dyn Fn(u64) + Send + Sync>,
        queue_enabled: bool,
    ) -> LocalAdversary {
        let domain = seq
            .lock()
            .map(|s| s.state().domain)
            .unwrap_or(DomainId([0u8; 32]));
        LocalAdversary {
            upstream: MemoryUpstream(seq.clone()),
            config,
            escrow,
            observed,
            seq,
            clock,
            pass,
            queue_enabled,
            domain,
        }
    }

    /// Note every key in the published batches, as the service's follower does.
    fn follow_feed(&self) {
        let batches = self
            .seq
            .lock()
            .map(|s| s.batches_from(1))
            .unwrap_or_default();
        if let Ok(mut o) = self.observed.lock() {
            for b in &batches {
                o.observe_batch(b);
            }
        }
    }

    fn victim(&self, party: PartyId, lane: hw_types::ids::DelegationId) -> Result<Victim, String> {
        Ok(Victim {
            domain: self.domain,
            party,
            lane,
            alg: AlgId::from_name(&self.config.algs.lane).ok_or("unknown lane algorithm")?,
        })
    }

    /// Observe, wait tau (the in-process clock advances), then read the escrow.
    fn recover(&self, pk: &[u8], tau_ms: Option<u64>) -> Result<hw_adversary::Recovered, String> {
        self.follow_feed();
        let seen = self
            .observed
            .lock()
            .map_err(|_| "observed lock poisoned")?
            .clone();
        let tau = resolve_tau(&self.config, tau_ms);
        self.escrow
            .recover(pk, &seen, tau, &mut |ms| {
                (self.pass)(ms.saturating_mul(MICROS_PER_MS));
            })
            .ok_or_else(|| "the key has not been observed, or the escrow does not hold it".into())
    }

    fn submit(&self, envelope: &Envelope) -> Result<Vec<u8>, String> {
        self.upstream.submit(envelope)?;
        Ok(to_bytes(envelope))
    }

    fn fresh_id() -> SubmissionId {
        let mut b = [0u8; 16];
        hw_crypto::random::os_random(&mut b);
        SubmissionId(b)
    }
}

impl AdversaryApi for LocalAdversary {
    fn forge_reuse(
        &mut self,
        pk: &[u8],
        party: PartyId,
        command: &Command,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        let r = self.recover(pk, tau_ms)?;
        let max_seq = self.clock.now_micros().saturating_add(
            self.config
                .submit
                .max_sequencing_ms
                .saturating_mul(MICROS_PER_MS),
        );
        let v = self.victim(party, r.lane)?;
        self.submit(&forge::reuse_key(
            &r,
            &v,
            Self::fresh_id(),
            max_seq,
            command.clone(),
        ))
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
        let r = self.recover(pk, tau_ms)?;
        let v = self.victim(party, r.lane)?;
        self.submit(&forge::backdated(
            &r,
            &v,
            claimed_index,
            max_sequencing_time,
            Self::fresh_id(),
            command.clone(),
        ))
    }

    fn forge_delegation(
        &mut self,
        pk: &[u8],
        party: PartyId,
        tau_ms: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        let r = self.recover(pk, tau_ms)?;
        let v = self.victim(party, r.lane)?;
        self.submit(&forge::forged_delegation(&v, &r))
    }

    fn forge_evidence(
        &mut self,
        pk: &[u8],
        party: PartyId,
        genuine: &Evidence,
        command: &Command,
        tau_ms: Option<u64>,
    ) -> Result<Evidence, String> {
        let r = self.recover(pk, tau_ms)?;
        let v = self.victim(party, r.lane)?;
        Ok(forge::forged_evidence(&r, &v, genuine, command.clone()))
    }

    fn front_run(
        &mut self,
        contract: ContractId,
        new_owner: PartyId,
        tau_ms: Option<u64>,
    ) -> Result<FrontRunView, String> {
        let poll_ms = self.config.batch.interval_ms.max(1);
        let plan = Plan {
            command: Command::Exercise {
                contract_id: contract,
                choice: "Transfer".into(),
                args: hw_contracts::iou::TransferArgs { new_owner }.to_bytes(),
            },
            alg: AlgId::from_name(&self.config.algs.lane).ok_or("unknown lane algorithm")?,
            submission_id: Self::fresh_id(),
            polls: self
                .config
                .demo
                .max_scenario_secs
                .saturating_mul(1000)
                .checked_div(poll_ms)
                .unwrap_or(0),
            poll_ms,
        };
        let tau = resolve_tau(&self.config, tau_ms);
        let mut seen = self
            .observed
            .lock()
            .map_err(|_| "observed lock poisoned")?
            .clone();
        let queue = GatedQueue {
            inner: &self.upstream,
            enabled: self.queue_enabled,
        };
        let clock = self.clock.clone();
        let pass = self.pass.clone();
        let done = front_run(
            &queue,
            &mut seen,
            &self.escrow,
            &plan,
            tau,
            &mut || clock.now_micros(),
            &mut |ms| pass(ms.saturating_mul(MICROS_PER_MS)),
        )
        .map_err(|e| match e {
            FrontRunError::QueueUnavailable(m) => m,
            other => other.to_string(),
        })?;
        if let Ok(mut o) = self.observed.lock() {
            o.observe_body(
                &to_bytes(&Envelope::Submission(done.honest.clone())),
                false,
                Source::Queue,
                done.observed_at,
            );
        }
        Ok(FrontRunView {
            envelope: to_bytes(&done.envelope),
            honest_submission_id: done.honest_id,
            observed_at: done.observed_at,
            inserted_at: done.inserted_at,
        })
    }

    fn observed(&mut self) -> Result<ObservedView, String> {
        self.follow_feed();
        let o = self.observed.lock().map_err(|_| "observed lock poisoned")?;
        let (batch, tap, queue) = o.counts();
        Ok(ObservedView {
            total: o.len() as u64,
            batch: batch as u64,
            tap: tap as u64,
            queue: queue as u64,
            keys_seen_early: o.count_unpublished() as u64,
        })
    }
}
