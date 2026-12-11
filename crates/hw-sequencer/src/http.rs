// SPDX-License-Identifier: Apache-2.0

//! SPEC 6.3: the sequencer's HTTP interface. Handlers decode and forward; validity
//! is decided by `hw_ledger::apply` inside batch building.

use crate::core::Sequencer;
use crate::log::BatchLog;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use hw_types::batch::{Batch, encode_batches};
use hw_types::canon::{Writer, from_bytes, to_bytes};
use hw_types::genesis::SealedForm;
use hw_types::records::Envelope;
use hw_types::reject::Reject;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::Notify;

const SEALED_CONTENT_TYPE: &str = "application/x-hw-sealed";
const SEALED2_CONTENT_TYPE: &str = "application/x-hw-sealed2";
const OCTET_STREAM: &str = "application/octet-stream";

#[derive(Clone)]
pub struct AppState {
    pub seq: Arc<Mutex<Sequencer>>,
    pub log: Arc<Mutex<BatchLog>>,
    pub notify: Arc<Notify>,
    /// True only when the process was started with `HW_DEBUG_QUEUE=1`.
    pub debug_queue: bool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A poisoned lock still holds consistent data: no handler leaves a half-update.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn new(seq: Sequencer, log: BatchLog, debug_queue: bool) -> Self {
        AppState {
            seq: Arc::new(Mutex::new(seq)),
            log: Arc::new(Mutex::new(log)),
            notify: Arc::new(Notify::new()),
            debug_queue,
        }
    }

    /// Order one batch, append it to the log, and only then wake the long-polls.
    /// The sequencer lock is held across the append, so no reader sees a batch
    /// that is not yet on disk.
    pub fn tick(&self) -> Result<Option<Batch>, String> {
        let batch = {
            let mut seq = lock(&self.seq);
            let Some(batch) = seq.tick() else {
                return Ok(None);
            };
            lock(&self.log).append(&batch)?;
            batch
        };
        self.notify.notify_waiters();
        Ok(Some(batch))
    }
}

pub fn router(app: AppState) -> Router {
    Router::new()
        .route("/v1/genesis", get(genesis))
        .route("/v1/genesis2", get(genesis2))
        .route("/v1/submit", post(submit))
        .route("/v1/batches", get(batches))
        .route("/v1/health", get(health))
        .route("/debug/queue", get(debug_queue))
        .route("/debug/insert-front", post(debug_insert_front))
        .with_state(app)
}

fn octets(body: Vec<u8>) -> Response {
    ([(header::CONTENT_TYPE, OCTET_STREAM)], body).into_response()
}

/// The version-1 genesis; 404 on a version-2 domain (D11).
async fn genesis(State(app): State<AppState>) -> Response {
    match lock(&app.seq).domain_genesis().v1() {
        Some(g) => octets(to_bytes(g)),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// The version-2 genesis; 404 on a version-1 domain (D11).
async fn genesis2(State(app): State<AppState>) -> Response {
    match lock(&app.seq).domain_genesis().v2() {
        Some(g) => octets(to_bytes(g)),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn submit(State(app): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    // The content type is matched exactly: `application/x-hw-sealed` is a `Sealed`,
    // `application/x-hw-sealed2` a `Sealed2`, anything else a plain envelope.
    let form = match headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        Some(SEALED_CONTENT_TYPE) => SealedForm::Sealed,
        Some(SEALED2_CONTENT_TYPE) => SealedForm::Sealed2,
        _ => SealedForm::Plain,
    };
    let result = lock(&app.seq).submit_form(&body, form);
    match result {
        Ok(receipt) => (
            StatusCode::ACCEPTED,
            [(header::CONTENT_TYPE, OCTET_STREAM)],
            receipt.to_vec(),
        )
            .into_response(),
        Err(r) => (StatusCode::BAD_REQUEST, r.as_str()).into_response(),
    }
}

async fn batches(
    State(app): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let from: u64 = q.get("from").and_then(|v| v.parse().ok()).unwrap_or(1);
    let wait_ms: u64 = q.get("wait_ms").and_then(|v| v.parse().ok()).unwrap_or(0);
    let current = |app: &AppState| lock(&app.seq).batches_from(from);
    let found = current(&app);
    if !found.is_empty() || wait_ms == 0 {
        return octets(encode_batches(&found));
    }
    let waiting = async {
        loop {
            // Register for the wake-up before looking, so a batch built in between
            // is not missed.
            let notified = app.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            let found = current(&app);
            if !found.is_empty() {
                return found;
            }
            notified.await;
        }
    };
    match tokio::time::timeout(Duration::from_millis(wait_ms), waiting).await {
        Ok(found) => octets(encode_batches(&found)),
        Err(_) => octets(Vec::new()),
    }
}

async fn health(State(app): State<AppState>) -> Response {
    let height = lock(&app.seq).height();
    (
        [(header::CONTENT_TYPE, "application/json")],
        format!("{{\"height\":{height}}}"),
    )
        .into_response()
}

async fn debug_queue(State(app): State<AppState>) -> Response {
    if !app.debug_queue {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mut w = Writer::new();
    for envelope in lock(&app.seq).queue_snapshot() {
        w.bytes(&to_bytes(&envelope));
    }
    octets(w.finish())
}

async fn debug_insert_front(State(app): State<AppState>, body: Bytes) -> Response {
    if !app.debug_queue {
        return StatusCode::NOT_FOUND.into_response();
    }
    let max = lock(&app.seq).config().limits.max_record_bytes;
    match from_bytes::<Envelope>(&body, max) {
        Ok(envelope) => {
            lock(&app.seq).insert_front(envelope);
            StatusCode::ACCEPTED.into_response()
        }
        Err(_) => (StatusCode::BAD_REQUEST, Reject::Malformed.as_str()).into_response(),
    }
}
