// SPDX-License-Identifier: Apache-2.0

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use hw_adversary::{
    ApiState, EscrowReader, HttpUpstream, MemoryUpstream, Observed, Plan, Recovered, Source, Tap,
    front_run, router,
};
use hw_adversary::{FrontRunError, QueueAccess};
use hw_contracts::iou::IouArgs;
use hw_crypto::lane_key::derive_lane_key;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{lane_scheme, root_scheme, seal};
use hw_crypto::traits::Attestor;
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_registration,
    new_submission, party_of,
};
use hw_ledger::evidence::{EvidenceError, evidence, verify_evidence};
use hw_sequencer::http::{AppState, router as sequencer_router};
use hw_sequencer::log::BatchLog;
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::hexfmt;
use hw_types::ids::{DomainId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Scope};
use hw_types::reject::{Outcome, Reject};
use serde_json::{Value, json};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

const START: u64 = 1_000_000_000;
const ALG: AlgId = AlgId::P256;
const SEED: [u8; 32] = [9; 32];
const FAR: u64 = 1_000_000_000_000;

struct Lab {
    seq: Arc<Mutex<Sequencer>>,
    config: Config,
    domain: DomainId,
    party: PartyId,
    honest: Envelope,
    honest_id: SubmissionId,
    recovered: Recovered,
    escrow: EscrowReader,
}

fn iou(party: PartyId, amount: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: party,
            owner: party,
            amount,
        }
        .to_bytes(),
    }
}

/// A sequencer with one party and chain lane, and an honest submission (index 1)
/// waiting in its queue.
fn lab() -> Lab {
    let config = Config::default();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], START);
    let clock = Arc::new(TestClock::new(START));
    let seq = Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        clock,
    )));
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let keys = scheme.keygen(&vec![3; scheme.seed_len()]).unwrap();
    let party = party_of(scheme, &keys);
    let domain = seq.lock().unwrap().state().domain;
    let delegation = new_delegation(
        scheme,
        &keys,
        DelegationParams {
            party,
            domain,
            kind: DelegationKind::Chain {
                alg: ALG.to_u8(),
                c1: first_commitment(ALG, &SEED),
            },
            scope: Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: 100,
            supersedes: None,
            nonce: [1; 16],
        },
    );
    let lane = id_of(&delegation);
    {
        let mut s = seq.lock().unwrap();
        for e in [
            Envelope::PartyRegistration(new_registration(scheme, &keys, "A")),
            Envelope::Delegation(delegation),
        ] {
            s.submit_bytes(&to_bytes(&e), false).unwrap();
        }
        s.tick().unwrap();
    }
    let mut signer = ChainSigner::new(ALG, SEED, party, lane);
    let honest_id = SubmissionId([1; 16]);
    let command = iou(party, 1);
    let auth = signer.authorize(&domain, &honest_id, FAR, &command);
    let honest = Envelope::Submission(new_submission(domain, honest_id, FAR, command, vec![auth]));
    seq.lock()
        .unwrap()
        .submit_bytes(&to_bytes(&honest), false)
        .unwrap();
    let key = derive_lane_key(lane_scheme(ALG).unwrap(), &SEED, 1);
    let recovered = Recovered {
        pk: key.pk,
        sk: key.sk,
        lane,
        index: 1,
    };
    let line = format!(
        "{{\"pk_hex\":\"{}\",\"sk_hex\":\"{}\",\"lane\":\"{}\",\"index\":{}}}",
        hexfmt::encode(&recovered.pk),
        hexfmt::encode(&recovered.sk),
        lane.to_hex(),
        recovered.index
    );
    let escrow = EscrowReader::in_memory(Arc::new(Mutex::new(vec![line])));
    Lab {
        seq,
        config,
        domain,
        party,
        honest,
        honest_id,
        recovered,
        escrow,
    }
}

fn outcome_of(lab: &Lab, id: SubmissionId) -> Option<Outcome> {
    lab.seq
        .lock()
        .unwrap()
        .batches_from(1)
        .iter()
        .flat_map(|b| b.entries.iter())
        .find(|e| matches!(&e.envelope, Envelope::Submission(s) if s.submission_id == id))
        .and_then(|e| e.outcome())
}

fn forged_plan(lab: &Lab, id: u8) -> Plan {
    Plan {
        command: iou(lab.party, 666),
        alg: ALG,
        submission_id: SubmissionId([id; 16]),
        polls: 3,
        poll_ms: 1,
    }
}

/// A sequencer router on a real socket (127.0.0.1:0) over `lab`'s sequencer.
async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    format!("http://{addr}")
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(f).await.unwrap()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into()
}

/// A sequencer for the tap tests: its own state, an HTTP router, and a handle.
struct Served {
    app: AppState,
    url: String,
    seal_keys: hw_types::genesis::Genesis,
    _dir: tempfile::TempDir,
}

async fn served(debug_queue: bool) -> Served {
    let dir = tempfile::tempdir().unwrap();
    let config = Config::default();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], START);
    let seq = Sequencer::new(
        genesis.clone(),
        config,
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        Arc::new(TestClock::new(START)),
    );
    let log = BatchLog::open(&dir.path().join("batches.log")).unwrap();
    let app = AppState::new(seq, log, debug_queue);
    let url = serve(sequencer_router(app.clone())).await;
    Served {
        app,
        url,
        seal_keys: genesis,
        _dir: dir,
    }
}

/// An unsealed submission that reveals `lab.recovered.pk`.
fn revealing_body(lab: &Lab) -> Vec<u8> {
    to_bytes(&lab.honest)
}

fn post(url: &str, content_type: &str, body: Vec<u8>) -> u16 {
    agent()
        .post(url)
        .header("content-type", content_type)
        .send(&body[..])
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test(flavor = "multi_thread")]
async fn tap_forwards_requests_and_records_bodies() {
    let lab = lab();
    let s = served(false).await;
    let observed = Arc::new(Mutex::new(Observed::new()));
    let tap = Tap::new(&s.url, observed.clone(), Duration::from_secs(30));
    let tap_url = serve(tap.router()).await;
    let body = revealing_body(&lab);
    let (u, b) = (tap_url.clone(), body.clone());
    let (health, status) = blocking(move || {
        let health = agent().get(format!("{u}/v1/health")).call().unwrap();
        let text = health.into_body().read_to_string().unwrap();
        (
            text,
            post(&format!("{u}/v1/submit"), "application/octet-stream", b),
        )
    })
    .await;
    assert_eq!(health, "{\"height\":0}");
    assert_eq!(status, 202);
    let recorded = tap.recorded();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].body, body);
    assert!(!recorded[0].sealed);
    // The request reached the sequencer.
    assert_eq!(s.app.seq.lock().unwrap().queue_snapshot().len(), 1);
    assert!(observed.lock().unwrap().contains(&lab.recovered.pk));
}

#[tokio::test(flavor = "multi_thread")]
async fn tap_sees_no_key_early_when_sealed() {
    let lab = lab();
    let s = served(false).await;
    let observed = Arc::new(Mutex::new(Observed::new()));
    let tap = Tap::new(&s.url, observed.clone(), Duration::from_secs(30));
    let tap_url = serve(tap.router()).await;
    let sealed = seal()
        .seal(
            &s.seal_keys.seal_classical_pk,
            &s.seal_keys.seal_kem_pk,
            &revealing_body(&lab),
            &[1; 32],
            &[2; 32],
            &[3; 12],
        )
        .unwrap();
    let body = to_bytes(&sealed);
    let u = tap_url.clone();
    let status =
        blocking(move || post(&format!("{u}/v1/submit"), "application/x-hw-sealed", body)).await;
    assert_eq!(status, 202);
    assert_eq!(tap.recorded().len(), 1);
    assert!(tap.recorded()[0].sealed);
    assert_eq!(tap.keys_seen_early(), 0);
    // Once the batch is published the key appears, from the batch.
    let batch = s
        .app
        .tick()
        .unwrap()
        .expect("the sealed submission was queued");
    observed.lock().unwrap().observe_batch(&batch);
    let o = observed.lock().unwrap();
    assert_eq!(
        o.first_seen(&lab.recovered.pk).unwrap().source,
        Source::Batch { height: 1 }
    );
    assert_eq!(o.count_unpublished(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn tap_sees_keys_early_when_unsealed() {
    let lab = lab();
    let s = served(false).await;
    let observed = Arc::new(Mutex::new(Observed::new()));
    let tap = Tap::new(&s.url, observed.clone(), Duration::from_secs(30));
    let tap_url = serve(tap.router()).await;
    let body = revealing_body(&lab);
    let u = tap_url.clone();
    let status =
        blocking(move || post(&format!("{u}/v1/submit"), "application/octet-stream", body)).await;
    assert_eq!(status, 202);
    assert_eq!(tap.keys_seen_early(), 1);
    assert_eq!(
        observed
            .lock()
            .unwrap()
            .first_seen(&lab.recovered.pk)
            .unwrap()
            .source,
        Source::Tap
    );
    // A later batch does not turn it into a published sighting.
    let batch = s.app.tick().unwrap().unwrap();
    observed.lock().unwrap().observe_batch(&batch);
    assert_eq!(tap.keys_seen_early(), 1);
}

/// Run a front-run against the lab's in-memory sequencer, ticking it when the
/// adversary has waited a whole batch interval.
fn run_front_run(lab: &Lab, tau_ms: u64) -> hw_adversary::FrontRun {
    let upstream = MemoryUpstream(lab.seq.clone());
    let interval = lab.config.batch.interval_ms;
    let waited = Mutex::new(0u64);
    let mut observed = Observed::new();
    let mut clock = || START;
    let seq = lab.seq.clone();
    let done = front_run(
        &upstream,
        &mut observed,
        &lab.escrow,
        &forged_plan(lab, 9),
        tau_ms,
        &mut clock,
        &mut |ms| {
            let mut w = waited.lock().unwrap();
            let before = *w;
            *w += ms;
            // The sequencer's own timer fires while the adversary waits.
            if before < interval && *w >= interval {
                seq.lock().unwrap().tick();
            }
        },
    )
    .unwrap();
    assert_eq!(
        observed.counts().2,
        1,
        "the key was first seen in the queue"
    );
    // Whatever is still queued is ordered now.
    lab.seq.lock().unwrap().tick();
    done
}

#[test]
fn front_run_with_tau_below_interval_wins() {
    let lab = lab();
    let tau = lab.config.batch.interval_ms - 1;
    let done = run_front_run(&lab, tau);
    assert_eq!(done.honest_id, lab.honest_id);
    assert_eq!(
        outcome_of(&lab, SubmissionId([9; 16])),
        Some(Outcome::Accepted)
    );
    assert_eq!(
        outcome_of(&lab, lab.honest_id),
        Some(Outcome::Rejected(Reject::CommitmentMismatch))
    );
}

#[test]
fn front_run_with_tau_above_interval_loses() {
    let lab = lab();
    let tau = lab.config.batch.interval_ms + 1;
    run_front_run(&lab, tau);
    assert_eq!(outcome_of(&lab, lab.honest_id), Some(Outcome::Accepted));
    assert_eq!(
        outcome_of(&lab, SubmissionId([9; 16])),
        Some(Outcome::Rejected(Reject::CommitmentMismatch))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn front_run_needs_the_debug_queue() {
    let lab = lab();
    let s = served(false).await;
    let url = s.url.clone();
    let escrow = lab.escrow.clone();
    let plan = forged_plan(&lab, 9);
    let result = blocking(move || {
        let upstream = HttpUpstream::new(&url, Duration::from_secs(30));
        let mut observed = Observed::new();
        front_run(
            &upstream,
            &mut observed,
            &escrow,
            &plan,
            0,
            &mut || 0,
            &mut |_| {},
        )
    })
    .await;
    match result {
        Err(FrontRunError::QueueUnavailable(msg)) => assert!(msg.contains("404"), "{msg}"),
        other => panic!("{other:?}"),
    }
    // With the endpoints on, the same code reads the queue over HTTP.
    let s = served(true).await;
    s.app
        .seq
        .lock()
        .unwrap()
        .submit_bytes(&revealing_body(&lab), false)
        .unwrap();
    let url = s.url.clone();
    let queued = blocking(move || HttpUpstream::new(&url, Duration::from_secs(30)).snapshot())
        .await
        .unwrap();
    assert_eq!(queued.len(), 1);
}

fn api(lab: &Lab, slept: Arc<Mutex<Vec<u64>>>) -> (Router, Arc<Mutex<Observed>>) {
    let observed = Arc::new(Mutex::new(Observed::new()));
    let state = ApiState {
        config: lab.config.clone(),
        escrow: lab.escrow.clone(),
        observed: observed.clone(),
        upstream: Arc::new(MemoryUpstream(lab.seq.clone())),
        domain: lab.domain,
        sleeper: Arc::new(move |ms| slept.lock().unwrap().push(ms)),
        height: Arc::new(AtomicU64::new(0)),
    };
    (router(state), observed)
}

async fn call(app: &Router, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .body(match body {
            Some(b) => Body::from(b.to_string()),
            None => Body::empty(),
        })
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn observe(lab: &Lab, observed: &Arc<Mutex<Observed>>) {
    observed
        .lock()
        .unwrap()
        .observe_body(&to_bytes(&lab.honest), false, Source::Tap, 1);
}

#[tokio::test]
async fn control_api_forge_endpoints_return_envelopes() {
    let lab = lab();
    let (app, observed) = api(&lab, Arc::default());
    let party = hexfmt::encode(&lab.party.0);
    let pk = hexfmt::encode(&lab.recovered.pk);
    let command = hexfmt::encode(&to_bytes(&iou(lab.party, 5)));

    // A key nobody has observed is never released.
    let (status, _) = call(
        &app,
        "POST",
        "/v1/forge/reuse",
        Some(json!({"pk_hex": pk, "party": party, "command_hex": command})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    observe(&lab, &observed);

    let queued = |lab: &Lab| lab.seq.lock().unwrap().queue_snapshot().len();
    let before = queued(&lab);
    let (status, v) = call(
        &app,
        "POST",
        "/v1/forge/reuse",
        Some(json!({"pk_hex": pk, "party": party, "command_hex": command})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let env: Envelope = from_bytes(
        &hexfmt::decode(v["envelope_hex"].as_str().unwrap()).unwrap(),
        u32::MAX,
    )
    .unwrap();
    assert!(matches!(env, Envelope::Submission(_)));
    assert_eq!(queued(&lab), before + 1, "the forgery was submitted");

    let (status, v) = call(
        &app,
        "POST",
        "/v1/forge/backdated",
        Some(json!({
            "pk_hex": pk, "party": party, "command_hex": command,
            "claimed_index": 1, "max_sequencing_time": 5
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let Envelope::Submission(s) = from_bytes::<Envelope>(
        &hexfmt::decode(v["envelope_hex"].as_str().unwrap()).unwrap(),
        u32::MAX,
    )
    .unwrap() else {
        panic!("not a submission");
    };
    assert_eq!(s.max_sequencing_time, 5);

    let (status, v) = call(
        &app,
        "POST",
        "/v1/forge/delegation",
        Some(json!({"pk_hex": pk, "party": party})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let env: Envelope = from_bytes(
        &hexfmt::decode(v["envelope_hex"].as_str().unwrap()).unwrap(),
        u32::MAX,
    )
    .unwrap();
    assert!(matches!(env, Envelope::Delegation(_)));

    // Evidence: a genuine bundle from a real batch, and the forged one beside it.
    let batch = lab.seq.lock().unwrap().tick().unwrap();
    let index = batch
        .entries
        .iter()
        .position(
            |e| matches!(&e.envelope, Envelope::Submission(s) if s.submission_id == lab.honest_id),
        )
        .unwrap();
    let genuine = evidence(&batch, u32::try_from(index).unwrap());
    let ordering_pk = MlDsa65Attestor::from_seed(&[5; 32]).public_key();
    assert_eq!(
        verify_evidence(&genuine, hw_types::alg::V1_ORDERING, &ordering_pk),
        Ok(())
    );
    let (status, v) = call(
        &app,
        "POST",
        "/v1/forge/evidence",
        Some(json!({
            "pk_hex": pk, "party": party, "command_hex": command,
            "evidence_hex": hexfmt::encode(&to_bytes(&genuine))
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let forged: Evidence = from_bytes(
        &hexfmt::decode(v["evidence_hex"].as_str().unwrap()).unwrap(),
        u32::MAX,
    )
    .unwrap();
    assert_eq!(
        verify_evidence(&forged, hw_types::alg::V1_ORDERING, &ordering_pk),
        Err(EvidenceError::EntryNotInBatch)
    );

    let (status, v) = call(&app, "GET", "/v1/observed", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(v["total"], 1);
    assert_eq!(v["tap"], 1);
    assert_eq!(v["keys_seen_early"], 1);
    let (status, v) = call(&app, "GET", "/v1/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(v["ok"], true);
}

#[tokio::test]
async fn front_run_endpoint_reports_what_it_inserted() {
    let lab = lab();
    let (app, observed) = api(&lab, Arc::default());
    let contract = hexfmt::encode(&[7u8; 32]);
    let owner = hexfmt::encode(&[8u8; 32]);
    let (status, v) = call(
        &app,
        "POST",
        "/v1/front-run",
        Some(json!({"contract_id": contract, "new_owner": owner, "tau_ms": 0})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["honest_submission_id"], hexfmt::encode(&lab.honest_id.0));
    assert!(v["inserted_at"].as_u64().unwrap() >= v["observed_at"].as_u64().unwrap());
    let queue = lab.seq.lock().unwrap().queue_snapshot();
    // The forgery sits ahead of the honest submission.
    let Envelope::Submission(first) = &queue[0] else {
        panic!("not a submission");
    };
    assert_ne!(first.submission_id, lab.honest_id);
    assert_eq!(observed.lock().unwrap().counts().2, 1);
}

#[tokio::test]
async fn tau_override_is_honoured() {
    let lab = lab();
    let slept = Arc::new(Mutex::new(Vec::new()));
    let (app, observed) = api(&lab, slept.clone());
    observe(&lab, &observed);
    let body = |extra: Option<u64>| {
        let mut v = json!({
            "pk_hex": hexfmt::encode(&lab.recovered.pk),
            "party": hexfmt::encode(&lab.party.0),
        });
        if let Some(t) = extra {
            v["tau_ms"] = json!(t);
        }
        v
    };
    let (status, _) = call(&app, "POST", "/v1/forge/delegation", Some(body(Some(77)))).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(&app, "POST", "/v1/forge/delegation", Some(body(None))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        *slept.lock().unwrap(),
        vec![77, Config::default().adversary.tau_ms]
    );
}

#[test]
fn adversary_timings_follow_config() {
    use hw_adversary::upstream::timings;
    let base = Config::default();
    let mut c = base.clone();
    c.batch.interval_ms = base.batch.interval_ms + 70;
    c.submit.max_sequencing_ms = base.submit.max_sequencing_ms + 500;
    c.demo.max_scenario_secs = base.demo.max_scenario_secs + 5;
    let (a, b) = (timings(&base), timings(&c));
    assert_eq!(a.feed_wait_ms, base.submit.max_sequencing_ms);
    assert_eq!(b.feed_wait_ms, c.submit.max_sequencing_ms);
    assert_eq!(b.retry_pause, Duration::from_millis(c.batch.interval_ms));
    assert_ne!(a.retry_pause, b.retry_pause);
    assert_eq!(
        b.http_timeout,
        Duration::from_secs(c.demo.max_scenario_secs)
    );
    assert_ne!(a.http_timeout, b.http_timeout);
    assert!(b.feed_timeout > Duration::from_millis(b.feed_wait_ms));
    assert_ne!(a.feed_timeout, b.feed_timeout);
}
