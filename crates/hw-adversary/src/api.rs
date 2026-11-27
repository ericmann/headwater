// SPDX-License-Identifier: Apache-2.0

//! The adversary's control API (JSON over HTTP). A scenario asks for a forgery or a
//! front-run; the adversary observes, waits tau, reads the escrow, and acts.

use crate::escrow::{EscrowReader, Recovered, resolve_tau};
use crate::forge::{self, Victim};
use crate::frontrun::{FrontRunError, Plan, front_run};
use crate::observe::{Observed, Source};
use crate::upstream::Upstream;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use hw_contracts::iou::TransferArgs;
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::hexfmt;
use hw_types::ids::{ContractId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Microseconds per millisecond: configuration times are milliseconds.
const MICROS_PER_MS: u64 = 1_000;
/// Largest record the API will decode from a request.
const MAX_RECORD: u32 = u32::MAX;

#[derive(Clone)]
pub struct ApiState {
    pub config: Config,
    pub escrow: EscrowReader,
    pub observed: Arc<Mutex<Observed>>,
    pub upstream: Arc<dyn Upstream>,
    pub domain: DomainId,
    /// Waits `ms` milliseconds; injected so tests do not sleep.
    pub sleeper: Arc<dyn Fn(u64) + Send + Sync>,
    /// The height of the last batch the background follower saw.
    pub height: Arc<AtomicU64>,
}

pub fn router(state: ApiState) -> Router {
    Router::new()
        .route("/v1/health", get(health))
        .route("/v1/observed", get(observed))
        .route("/v1/forge/reuse", post(forge_reuse))
        .route("/v1/forge/backdated", post(forge_backdated))
        .route("/v1/forge/delegation", post(forge_delegation))
        .route("/v1/forge/evidence", post(forge_evidence))
        .route("/v1/front-run", post(front_run_route))
        .with_state(state)
}

type Failure = (StatusCode, String);
type Reply = Result<Json<Value>, Failure>;

fn bad(msg: impl Into<String>) -> Failure {
    (StatusCode::BAD_REQUEST, msg.into())
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn respond(r: Reply) -> Response {
    match r {
        Ok(j) => j.into_response(),
        Err((status, msg)) => (status, Json(json!({ "error": msg }))).into_response(),
    }
}

fn hex_field(v: &Value, key: &str) -> Result<Vec<u8>, Failure> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(hexfmt::decode)
        .ok_or_else(|| bad(format!("{key} must be a hex string")))
}

fn id_field<const N: usize>(v: &Value, key: &str) -> Result<[u8; N], Failure> {
    <[u8; N]>::try_from(hex_field(v, key)?)
        .map_err(|_| bad(format!("{key} must be {} hex characters", N * 2)))
}

fn command_field(v: &Value) -> Result<Command, Failure> {
    from_bytes(&hex_field(v, "command_hex")?, MAX_RECORD)
        .map_err(|e| bad(format!("command_hex is not a command: {e:?}")))
}

fn submission_id(v: &Value) -> Result<SubmissionId, Failure> {
    if v.get("submission_id").is_some() {
        return Ok(SubmissionId(id_field::<16>(v, "submission_id")?));
    }
    let mut b = [0u8; 16];
    hw_crypto::random::os_random(&mut b);
    Ok(SubmissionId(b))
}

fn tau_of(state: &ApiState, v: &Value) -> u64 {
    resolve_tau(&state.config, v.get("tau_ms").and_then(Value::as_u64))
}

fn lane_alg(state: &ApiState) -> Result<AlgId, Failure> {
    AlgId::from_name(&state.config.algs.lane).ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("unknown lane algorithm {}", state.config.algs.lane),
        )
    })
}

/// Observe-then-wait-then-read: the key for the `pk_hex` in the request.
fn recover(state: &ApiState, v: &Value) -> Result<Recovered, Failure> {
    let pk = hex_field(v, "pk_hex")?;
    let tau = tau_of(state, v);
    let seen = lock(&state.observed).clone();
    let sleeper = state.sleeper.clone();
    state
        .escrow
        .recover(&pk, &seen, tau, &mut |ms| sleeper(ms))
        .ok_or((
            StatusCode::NOT_FOUND,
            "the key has not been observed, or the escrow does not hold it".to_string(),
        ))
}

fn victim(state: &ApiState, v: &Value, r: &Recovered) -> Result<Victim, Failure> {
    Ok(Victim {
        domain: state.domain,
        party: PartyId(id_field::<32>(v, "party")?),
        lane: r.lane,
        alg: lane_alg(state)?,
    })
}

fn submitted(state: &ApiState, envelope: &Envelope) -> Reply {
    state
        .upstream
        .submit(envelope)
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(json!({
        "envelope_hex": hexfmt::encode(&to_bytes(envelope)),
        "submitted": true,
    })))
}

/// Run a blocking handler (it may wait tau) off the async executor.
async fn blocking(f: impl FnOnce() -> Reply + Send + 'static) -> Response {
    match tokio::task::spawn_blocking(f).await {
        Ok(r) => respond(r),
        Err(e) => respond(Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))),
    }
}

async fn health(State(state): State<ApiState>) -> Response {
    Json(json!({ "ok": true, "height": state.height.load(Ordering::SeqCst) })).into_response()
}

async fn observed(State(state): State<ApiState>) -> Response {
    let o = lock(&state.observed);
    let (batch, tap, queue) = o.counts();
    Json(json!({
        "total": o.len(),
        "batch": batch,
        "tap": tap,
        "queue": queue,
        "keys_seen_early": o.count_unpublished(),
    }))
    .into_response()
}

async fn forge_reuse(State(state): State<ApiState>, Json(v): Json<Value>) -> Response {
    blocking(move || {
        let command = command_field(&v)?;
        let sid = submission_id(&v)?;
        let r = recover(&state, &v)?;
        let max_seq = v
            .get("max_sequencing_time")
            .and_then(Value::as_u64)
            .unwrap_or(
                crate::now_micros().saturating_add(
                    state
                        .config
                        .submit
                        .max_sequencing_ms
                        .saturating_mul(MICROS_PER_MS),
                ),
            );
        let envelope = forge::reuse_key(&r, &victim(&state, &v, &r)?, sid, max_seq, command);
        submitted(&state, &envelope)
    })
    .await
}

async fn forge_backdated(State(state): State<ApiState>, Json(v): Json<Value>) -> Response {
    blocking(move || {
        let command = command_field(&v)?;
        let sid = submission_id(&v)?;
        let r = recover(&state, &v)?;
        let claimed = v
            .get("claimed_index")
            .and_then(Value::as_u64)
            .ok_or_else(|| bad("claimed_index is required"))?;
        let max_seq = v
            .get("max_sequencing_time")
            .and_then(Value::as_u64)
            .ok_or_else(|| bad("max_sequencing_time is required"))?;
        let envelope =
            forge::backdated(&r, &victim(&state, &v, &r)?, claimed, max_seq, sid, command);
        submitted(&state, &envelope)
    })
    .await
}

async fn forge_delegation(State(state): State<ApiState>, Json(v): Json<Value>) -> Response {
    blocking(move || {
        let r = recover(&state, &v)?;
        let envelope = forge::forged_delegation(&victim(&state, &v, &r)?, &r);
        submitted(&state, &envelope)
    })
    .await
}

async fn forge_evidence(State(state): State<ApiState>, Json(v): Json<Value>) -> Response {
    blocking(move || {
        let command = command_field(&v)?;
        let genuine: Evidence = from_bytes(&hex_field(&v, "evidence_hex")?, MAX_RECORD)
            .map_err(|e| bad(format!("evidence_hex is not an evidence bundle: {e:?}")))?;
        let r = recover(&state, &v)?;
        let forged = forge::forged_evidence(&r, &victim(&state, &v, &r)?, &genuine, command);
        Ok(Json(
            json!({ "evidence_hex": hexfmt::encode(&to_bytes(&forged)) }),
        ))
    })
    .await
}

async fn front_run_route(State(state): State<ApiState>, Json(v): Json<Value>) -> Response {
    blocking(move || {
        let contract = ContractId(id_field::<32>(&v, "contract_id")?);
        let new_owner = PartyId(id_field::<32>(&v, "new_owner")?);
        let tau = tau_of(&state, &v);
        let command = Command::Exercise {
            contract_id: contract,
            choice: "Transfer".into(),
            args: TransferArgs { new_owner }.to_bytes(),
        };
        let sid = submission_id(&v)?;
        // Look at the queue once per batch interval for as long as a scenario lasts.
        let poll_ms = state.config.batch.interval_ms.max(1);
        let polls = state
            .config
            .demo
            .max_scenario_secs
            .saturating_mul(1000)
            .checked_div(poll_ms)
            .unwrap_or(0);
        let plan = Plan {
            command,
            alg: lane_alg(&state)?,
            submission_id: sid,
            polls,
            poll_ms,
        };
        let mut seen = lock(&state.observed).clone();
        let sleeper = state.sleeper.clone();
        let result = front_run(
            state.upstream.as_ref(),
            &mut seen,
            &state.escrow,
            &plan,
            tau,
            &mut crate::now_micros,
            &mut |ms| sleeper(ms),
        );
        match result {
            Ok(done) => {
                lock(&state.observed).observe_body(
                    &to_bytes(&Envelope::Submission(done.honest.clone())),
                    false,
                    Source::Queue,
                    done.observed_at,
                );
                Ok(Json(json!({
                    "envelope_hex": hexfmt::encode(&to_bytes(&done.envelope)),
                    "honest_submission_id": hexfmt::encode(&done.honest_id.0),
                    "observed_at": done.observed_at,
                    "inserted_at": done.inserted_at,
                })))
            }
            Err(FrontRunError::QueueUnavailable(e)) => Err((StatusCode::SERVICE_UNAVAILABLE, e)),
            Err(e) => Err((StatusCode::NOT_FOUND, e.to_string())),
        }
    })
    .await
}
