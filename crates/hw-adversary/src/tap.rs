// SPDX-License-Identifier: Apache-2.0

//! The network tap of scenario S11: a forwarding proxy for the sequencer's HTTP
//! API that records every submit body it carries and feeds `Observed`.

use crate::observe::{Observed, Source};
use axum::Router;
use axum::extract::{Request, State};
use axum::http::{Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SEALED_CONTENT_TYPE: &str = "application/x-hw-sealed";
const SUBMIT_PATH: &str = "/v1/submit";
/// A long poll through the tap may last as long as the sequencer lets it.
const FORWARD_TIMEOUT: Duration = Duration::from_secs(120);

/// One submit body the tap carried.
#[derive(Clone, Debug)]
pub struct Recorded {
    pub at_micros: u64,
    pub sealed: bool,
    pub body: Vec<u8>,
}

struct Inner {
    upstream: String,
    observed: Arc<Mutex<Observed>>,
    recorded: Mutex<Vec<Recorded>>,
    agent: ureq::Agent,
}

#[derive(Clone)]
pub struct Tap {
    inner: Arc<Inner>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Tap {
    /// A tap in front of the sequencer at `upstream`, feeding `observed`.
    pub fn new(upstream: &str, observed: Arc<Mutex<Observed>>) -> Tap {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(FORWARD_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        Tap {
            inner: Arc::new(Inner {
                upstream: upstream.trim_end_matches('/').to_string(),
                observed,
                recorded: Mutex::new(Vec::new()),
                agent,
            }),
        }
    }

    pub fn router(&self) -> Router {
        Router::new().fallback(forward).with_state(self.clone())
    }

    /// Every submit body carried so far, in arrival order.
    pub fn recorded(&self) -> Vec<Recorded> {
        lock(&self.inner.recorded).clone()
    }

    /// Keys seen on the tap before any batch published them.
    pub fn keys_seen_early(&self) -> usize {
        lock(&self.inner.observed).count_unpublished()
    }

    fn note_submit(&self, content_type: Option<&str>, body: &[u8]) {
        let sealed = content_type.is_some_and(|c| c.starts_with(SEALED_CONTENT_TYPE));
        let at_micros = crate::now_micros();
        lock(&self.inner.recorded).push(Recorded {
            at_micros,
            sealed,
            body: body.to_vec(),
        });
        lock(&self.inner.observed).observe_body(body, sealed, Source::Tap, at_micros);
    }

    /// Relay one request to the sequencer. A transport failure is a 502.
    fn relay(
        &self,
        method: &Method,
        path_and_query: &str,
        content_type: Option<String>,
        body: &[u8],
    ) -> (u16, Option<String>, Vec<u8>) {
        let url = format!("{}{}", self.inner.upstream, path_and_query);
        let path = path_and_query.split('?').next().unwrap_or("");
        let result = if *method == Method::GET {
            self.inner.agent.get(&url).call()
        } else if *method == Method::POST {
            if path == SUBMIT_PATH {
                self.note_submit(content_type.as_deref(), body);
            }
            let mut req = self.inner.agent.post(&url);
            if let Some(ct) = &content_type {
                req = req.header("content-type", ct);
            }
            req.send(body)
        } else {
            return (StatusCode::METHOD_NOT_ALLOWED.as_u16(), None, Vec::new());
        };
        match result {
            Ok(mut resp) => {
                let status = resp.status().as_u16();
                let ct = resp
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_string);
                let bytes = resp
                    .body_mut()
                    .with_config()
                    .limit(u64::MAX)
                    .read_to_vec()
                    .unwrap_or_default();
                (status, ct, bytes)
            }
            Err(e) => (
                StatusCode::BAD_GATEWAY.as_u16(),
                None,
                e.to_string().into_bytes(),
            ),
        }
    }
}

async fn forward(State(tap): State<Tap>, req: Request) -> Response {
    let (parts, body) = req.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, usize::MAX).await else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let path_and_query = parts
        .uri
        .path_and_query()
        .map_or_else(|| parts.uri.path().to_string(), |p| p.as_str().to_string());
    let content_type = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let method = parts.method;
    let relayed = tokio::task::spawn_blocking(move || {
        tap.relay(&method, &path_and_query, content_type, &bytes)
    })
    .await;
    match relayed {
        Ok((status, ct, body)) => {
            let status = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY);
            match ct {
                Some(ct) => (status, [(header::CONTENT_TYPE, ct)], body).into_response(),
                None => (status, body).into_response(),
            }
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
