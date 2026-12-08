// SPDX-License-Identifier: Apache-2.0

//! SPEC 6.4: the participant's JSON control API. JSON exists only here, at the
//! boundary; everything hashed or signed is canonical bytes carried as hex.

use crate::domains::Domains;
use crate::lanes::{LaneKind, LaneRequest, SubmitError};
use crate::node::{NodeError, Participant, SubmissionStatus};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use hw_types::alg::AlgId;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::hexfmt;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, Inbound, LaneStatus, Scope};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone)]
pub struct ApiState {
    pub domains: Arc<Mutex<Domains>>,
    /// True when `HW_DEBUG_DROP` is set: `GET /debug/held` is served.
    pub debug_held: bool,
}

impl ApiState {
    /// The state of a participant that follows one domain.
    pub fn single(node: Participant, debug_held: bool) -> ApiState {
        ApiState {
            domains: Arc::new(Mutex::new(Domains::single(node))),
            debug_held,
        }
    }
}

fn lock(state: &ApiState) -> MutexGuard<'_, Domains> {
    state.domains.lock().unwrap_or_else(|e| e.into_inner())
}

/// The query of a route: `?domain=` and whatever else the route reads.
type Params = Query<HashMap<String, String>>;

/// Run `f` on the node of the domain `?domain=` names; without it, on the only one. A
/// request that names none of several, or one not followed, is told the labels.
fn on_node<T>(
    state: &ApiState,
    query: &HashMap<String, String>,
    f: impl FnOnce(&mut Participant) -> T,
) -> Result<T, Fail> {
    let mut domains = lock(state);
    let named = query.get("domain").map(String::as_str);
    let id = domains.resolve(named).map_err(|e| {
        let labels: Vec<String> = domains.summaries().into_iter().map(|d| d.label).collect();
        Box::new(json_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": e, "domains": labels }),
        ))
    })?;
    let node = domains
        .node_mut(&id)
        .ok_or_else(|| bad("the domain is not followed"))?;
    Ok(f(node))
}

pub fn router(state: ApiState) -> Router {
    Router::new()
        .route("/v1/parties", post(create_party))
        .route("/v1/parties/{id}/lanes", post(create_lanes).get(list_lanes))
        .route("/v1/parties/{id}/revoke", post(revoke))
        .route("/v1/commands", post(commands))
        .route("/v1/authorize", post(authorize))
        .route("/v1/submissions/{id}", get(submission))
        .route("/v1/contracts", get(contracts))
        .route("/v1/evidence/{id}", get(evidence))
        .route("/v1/health", get(health))
        .route("/v1/domains", get(list_domains))
        .route("/v1/links", get(links))
        .route("/v1/parties/{id}/registration", get(registration))
        .route("/v1/registrations", post(relay))
        .route("/debug/held", get(debug_held))
        .with_state(state)
}

fn json_response(status: StatusCode, v: Value) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/json")],
        v.to_string(),
    )
        .into_response()
}

/// A rejected request, boxed so `Result<_, Fail>` stays small.
type Fail = Box<Response>;

fn bad_resp(msg: impl std::fmt::Display) -> Response {
    json_response(StatusCode::BAD_REQUEST, json!({ "error": msg.to_string() }))
}

fn bad(msg: impl std::fmt::Display) -> Fail {
    Box::new(bad_resp(msg))
}

fn node_error(e: &NodeError) -> Response {
    let status = match e {
        NodeError::Link(_) => StatusCode::BAD_GATEWAY,
        NodeError::Halted(_) => StatusCode::SERVICE_UNAVAILABLE,
        NodeError::Divergence(_) | NodeError::Local(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    json_response(status, json!({ "error": e.to_string() }))
}

fn submit_error(e: &SubmitError) -> Response {
    match e {
        SubmitError::Busy => {
            json_response(StatusCode::TOO_MANY_REQUESTS, json!({ "error": "busy" }))
        }
        SubmitError::UnknownParty | SubmitError::UnknownLane => {
            json_response(StatusCode::NOT_FOUND, json!({ "error": e.to_string() }))
        }
        SubmitError::Unsupported(_) => bad_resp(e),
        SubmitError::Node(n) => node_error(n),
    }
}

fn parse_object(body: &Bytes) -> Result<Map<String, Value>, Fail> {
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(m)) => Ok(m),
        Ok(_) => Err(bad("expected a JSON object")),
        Err(e) => Err(bad(format!("bad JSON: {e}"))),
    }
}

fn str_field<'a>(m: &'a Map<String, Value>, key: &str) -> Result<&'a str, Fail> {
    m.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| bad(format!("missing string field {key}")))
}

fn opt_u64(m: &Map<String, Value>, key: &str) -> Result<Option<u64>, Fail> {
    match m.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .map(Some)
            .ok_or_else(|| bad(format!("{key} must be an unsigned integer"))),
    }
}

fn hex_id<const N: usize>(s: &str, what: &str) -> Result<[u8; N], Fail> {
    hexfmt::decode(s)
        .and_then(|v| <[u8; N]>::try_from(v).ok())
        .ok_or_else(|| bad(format!("{what} must be {} hex characters", N * 2)))
}

fn party_id(s: &str) -> Result<PartyId, Fail> {
    hex_id::<32>(s, "party id").map(PartyId)
}

fn delegation_id(s: &str) -> Result<DelegationId, Fail> {
    hex_id::<32>(s, "delegation id").map(DelegationId)
}

fn submission_id(s: &str) -> Result<SubmissionId, Fail> {
    hex_id::<16>(s, "submission id").map(SubmissionId)
}

fn decode_hex<T: hw_types::canon::Decode>(s: &str, what: &str) -> Result<T, Fail> {
    let bytes = hexfmt::decode(s).ok_or_else(|| bad(format!("{what} is not hex")))?;
    from_bytes::<T>(&bytes, u32::MAX).map_err(|e| bad(format!("{what} does not decode: {e:?}")))
}

fn status_name(s: LaneStatus) -> &'static str {
    match s {
        LaneStatus::Open => "open",
        LaneStatus::Closed => "closed",
        LaneStatus::Revoked => "revoked",
    }
}

async fn create_party(State(app): State<ApiState>, Query(q): Params, body: Bytes) -> Response {
    let m = match parse_object(&body) {
        Ok(m) => m,
        Err(r) => return *r,
    };
    let label = match str_field(&m, "label") {
        Ok(l) => l.to_string(),
        Err(r) => return *r,
    };
    let result =
        tokio::task::spawn_blocking(move || on_node(&app, &q, |n| n.create_party(&label))).await;
    match result {
        Ok(Ok(Ok(id))) => json_response(StatusCode::OK, json!({ "party_id": id.to_hex() })),
        Ok(Ok(Err(e))) => node_error(&e),
        Ok(Err(r)) => *r,
        Err(e) => bad_resp(e),
    }
}

fn lane_request(m: &Map<String, Value>) -> Result<LaneRequest, Fail> {
    let kind = match m.get("kind").and_then(Value::as_str) {
        None | Some("chain") => LaneKind::Chain,
        Some("static") => LaneKind::Static,
        Some(other) => return Err(bad(format!("unknown lane kind {other}"))),
    };
    let count = opt_u64(m, "count")?.unwrap_or(1);
    let count = u32::try_from(count).map_err(|_| bad("count is too large"))?;
    let scope = match m.get("scope") {
        None | Some(Value::Null) => None,
        Some(Value::Object(s)) => {
            let templates = match s.get("templates") {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Array(a)) => a
                    .iter()
                    .map(|t| t.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| bad("scope.templates must be strings"))?,
                Some(_) => return Err(bad("scope.templates must be an array")),
            };
            Some(Scope {
                templates,
                max_amount: opt_u64(s, "max_amount")?,
            })
        }
        Some(_) => return Err(bad("scope must be an object")),
    };
    let alg = match m.get("alg").and_then(Value::as_str) {
        None => None,
        Some(name) => {
            Some(AlgId::from_name(name).ok_or_else(|| bad(format!("unknown algorithm {name}")))?)
        }
    };
    let supersedes = match m.get("supersedes").and_then(Value::as_str) {
        None => None,
        Some(s) => Some(delegation_id(s)?),
    };
    Ok(LaneRequest {
        count,
        scope,
        alg,
        not_before: opt_u64(m, "not_before")?,
        not_after: opt_u64(m, "not_after")?,
        supersedes,
        kind: Some(kind),
    })
}

async fn create_lanes(
    State(app): State<ApiState>,
    Path(id): Path<String>,
    Query(q): Params,
    body: Bytes,
) -> Response {
    let party = match party_id(&id) {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let m = match parse_object(&body) {
        Ok(m) => m,
        Err(r) => return *r,
    };
    let req = match lane_request(&m) {
        Ok(r) => r,
        Err(r) => return *r,
    };
    let result =
        tokio::task::spawn_blocking(move || on_node(&app, &q, |n| n.create_lanes(party, req)))
            .await;
    match result {
        Ok(Ok(Ok(ids))) => json_response(
            StatusCode::OK,
            json!({ "lanes": ids.iter().map(DelegationId::to_hex).collect::<Vec<_>>() }),
        ),
        Ok(Ok(Err(e))) => submit_error(&e),
        Ok(Err(r)) => *r,
        Err(e) => bad_resp(e),
    }
}

async fn list_lanes(
    State(app): State<ApiState>,
    Path(id): Path<String>,
    Query(q): Params,
) -> Response {
    let party = match party_id(&id) {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let info = match on_node(&app, &q, |n| n.lanes(&party)) {
        Ok(i) => i,
        Err(r) => return *r,
    };
    let lanes: Vec<Value> = info
        .lanes
        .iter()
        .map(|l| {
            json!({
                "id": l.id.to_hex(),
                "kind": match l.kind { LaneKind::Chain => "chain", LaneKind::Static => "static" },
                "alg": l.alg.name(),
                "status": if l.accepted { status_name(l.status) } else { "pending" },
                "uses": l.uses,
                "in_flight": l.in_flight,
                "next_index": l.next_index,
            })
        })
        .collect();
    json_response(
        StatusCode::OK,
        json!({
            "root_signatures": info.root_signatures,
            "reanchors": info.reanchors,
            "lanes": lanes,
        }),
    )
}

async fn revoke(
    State(app): State<ApiState>,
    Path(id): Path<String>,
    Query(q): Params,
    body: Bytes,
) -> Response {
    let party = match party_id(&id) {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let m = match parse_object(&body) {
        Ok(m) => m,
        Err(r) => return *r,
    };
    let delegation = match str_field(&m, "delegation_id").and_then(delegation_id) {
        Ok(d) => d,
        Err(r) => return *r,
    };
    let result =
        tokio::task::spawn_blocking(move || on_node(&app, &q, |n| n.revoke(party, delegation)))
            .await;
    match result {
        Ok(Ok(Ok(()))) => json_response(StatusCode::OK, json!({})),
        Ok(Ok(Err(e))) => submit_error(&e),
        Ok(Err(r)) => *r,
        Err(e) => bad_resp(e),
    }
}

async fn commands(State(app): State<ApiState>, Query(q): Params, body: Bytes) -> Response {
    let m = match parse_object(&body) {
        Ok(m) => m,
        Err(r) => return *r,
    };
    let parsed = (|| -> Result<_, Fail> {
        let party = party_id(str_field(&m, "party")?)?;
        let command: Command = decode_hex(str_field(&m, "command_hex")?, "command_hex")?;
        let co = match m.get("co_authorizations") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => a
                .iter()
                .map(|v| {
                    let s = v
                        .as_str()
                        .ok_or_else(|| bad("co_authorizations must be hex strings"))?;
                    decode_hex::<Authorization>(s, "co_authorizations")
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => return Err(bad("co_authorizations must be an array")),
        };
        let sid = match m.get("submission_id").and_then(Value::as_str) {
            None => None,
            Some(s) => Some(submission_id(s)?),
        };
        let max_seq = opt_u64(&m, "max_sequencing_time")?;
        let fixed = match (sid, max_seq) {
            (Some(s), Some(t)) => Some((s, t)),
            (None, None) => None,
            _ => return Err(bad("submission_id and max_sequencing_time go together")),
        };
        let lane = match m.get("lane").and_then(Value::as_str) {
            None => None,
            Some(s) => Some(delegation_id(s)?),
        };
        Ok((party, command, co, fixed, lane))
    })();
    let (party, command, co, fixed, lane) = match parsed {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let result = tokio::task::spawn_blocking(move || {
        on_node(&app, &q, |n| {
            n.submit_command(party, command, co, fixed, lane)
        })
    })
    .await;
    match result {
        Ok(Ok(Ok(sid))) => json_response(StatusCode::OK, json!({ "submission_id": sid.to_hex() })),
        Ok(Ok(Err(e))) => submit_error(&e),
        Ok(Err(r)) => *r,
        Err(e) => bad_resp(e),
    }
}

async fn authorize(State(app): State<ApiState>, Query(q): Params, body: Bytes) -> Response {
    let m = match parse_object(&body) {
        Ok(m) => m,
        Err(r) => return *r,
    };
    let parsed = (|| -> Result<_, Fail> {
        let party = party_id(str_field(&m, "party")?)?;
        let input = m
            .get("signing_input")
            .and_then(Value::as_object)
            .ok_or_else(|| bad("missing object field signing_input"))?;
        let sid = submission_id(str_field(input, "submission_id")?)?;
        let max_seq = opt_u64(input, "max_sequencing_time")?
            .ok_or_else(|| bad("signing_input.max_sequencing_time is required"))?;
        let command: Command = decode_hex(str_field(input, "command_hex")?, "command_hex")?;
        Ok((party, sid, max_seq, command))
    })();
    let (party, sid, max_seq, command) = match parsed {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let result = tokio::task::spawn_blocking(move || {
        on_node(&app, &q, |n| n.authorize(party, sid, max_seq, &command))
    })
    .await;
    match result {
        Ok(Ok(Ok(auth))) => json_response(
            StatusCode::OK,
            json!({ "authorization_hex": hexfmt::encode(&to_bytes(&auth)) }),
        ),
        Ok(Ok(Err(e))) => submit_error(&e),
        Ok(Err(r)) => *r,
        Err(e) => bad_resp(e),
    }
}

async fn submission(
    State(app): State<ApiState>,
    Path(id): Path<String>,
    Query(q): Params,
) -> Response {
    let sid = match submission_id(&id) {
        Ok(s) => s,
        Err(r) => return *r,
    };
    let found = on_node(&app, &q, |n| (n.submission(&sid), n.resubmitted_as(&sid)));
    let (status, resubmitted) = match found {
        Ok(f) => f,
        Err(r) => return *r,
    };
    let mut v = match status {
        SubmissionStatus::Pending => json!({ "status": "pending" }),
        SubmissionStatus::Done {
            record_time,
            outcome,
            height,
        } => json!({
            "status": "done",
            "record_time": record_time,
            "outcome": outcome.to_string(),
            "height": height,
        }),
    };
    if let (Some(again), Some(obj)) = (resubmitted, v.as_object_mut()) {
        obj.insert("resubmitted_as".into(), json!(again.to_hex()));
    }
    json_response(StatusCode::OK, v)
}

async fn contracts(State(app): State<ApiState>, Query(q): Params) -> Response {
    let template = q.get("template").filter(|t| !t.is_empty()).cloned();
    let party = match q.get("party").filter(|p| !p.is_empty()) {
        None => None,
        Some(p) => match party_id(p) {
            Ok(p) => Some(p),
            Err(r) => return *r,
        },
    };
    let found = match on_node(&app, &q, |n| n.contracts(template.as_deref(), party)) {
        Ok(f) => f,
        Err(r) => return *r,
    };
    let list: Vec<Value> = found
        .iter()
        .map(|c| {
            json!({
                "id": c.id.to_hex(),
                "template": c.template,
                "args_hex": hexfmt::encode(&c.args),
                "signatories": c.signatories.iter().map(PartyId::to_hex).collect::<Vec<_>>(),
                "observers": c.observers.iter().map(PartyId::to_hex).collect::<Vec<_>>(),
                "created_at": c.created_at,
            })
        })
        .collect();
    json_response(StatusCode::OK, Value::Array(list))
}

async fn evidence(
    State(app): State<ApiState>,
    Path(id): Path<String>,
    Query(q): Params,
) -> Response {
    let sid = match submission_id(&id) {
        Ok(s) => s,
        Err(r) => return *r,
    };
    let found = match on_node(&app, &q, |n| n.evidence(&sid)) {
        Ok(f) => f,
        Err(r) => return *r,
    };
    match found {
        Some(ev) => (
            [(header::CONTENT_TYPE, "application/octet-stream")],
            to_bytes(&ev),
        )
            .into_response(),
        None => json_response(
            StatusCode::NOT_FOUND,
            json!({ "error": "no evidence for that submission" }),
        ),
    }
}

async fn health(State(app): State<ApiState>, Query(q): Params) -> Response {
    let (height, digest) = match on_node(&app, &q, |n| n.health()) {
        Ok(h) => h,
        Err(r) => return *r,
    };
    json_response(
        StatusCode::OK,
        json!({ "height": height, "state_digest": hexfmt::encode(&digest) }),
    )
}

async fn debug_held(State(app): State<ApiState>, Query(q): Params) -> Response {
    if !app.debug_held {
        return StatusCode::NOT_FOUND.into_response();
    }
    let held = match on_node(&app, &q, |n| n.held()) {
        Ok(h) => h,
        Err(r) => return *r,
    };
    let held: Vec<String> = held.iter().map(|b| hexfmt::encode(b)).collect();
    json_response(StatusCode::OK, json!(held))
}

async fn list_domains(State(app): State<ApiState>) -> Response {
    let list: Vec<Value> = lock(&app)
        .summaries()
        .iter()
        .map(|d| {
            json!({
                "label": d.label,
                "domain_id": d.domain_id.to_hex(),
                "height": d.height,
                "state_digest": hexfmt::encode(&d.state_digest),
            })
        })
        .collect();
    json_response(StatusCode::OK, Value::Array(list))
}

async fn links(State(app): State<ApiState>, Query(q): Params) -> Response {
    let found = on_node(&app, &q, |n| {
        n.state()
            .links
            .iter()
            .map(|(peer, link)| {
                json!({
                    "peer_id": peer.to_hex(),
                    "ordering_pk": hexfmt::encode(&link.ordering_pk),
                    "inbound": match link.inbound {
                        Inbound::Any => "any",
                        Inbound::PqOnly => "pq-only",
                    },
                    "active": link.active,
                })
            })
            .collect::<Vec<Value>>()
    });
    match found {
        Ok(list) => json_response(StatusCode::OK, Value::Array(list)),
        Err(r) => *r,
    }
}

/// The keystore is one for every domain, so this route needs none.
async fn registration(State(app): State<ApiState>, Path(id): Path<String>) -> Response {
    let party = match party_id(&id) {
        Ok(p) => p,
        Err(r) => return *r,
    };
    match lock(&app).keystore().registration(&party) {
        Some(bytes) => json_response(
            StatusCode::OK,
            json!({ "registration": hexfmt::encode(&bytes) }),
        ),
        None => json_response(
            StatusCode::NOT_FOUND,
            json!({ "error": "no registration is held for that party" }),
        ),
    }
}

async fn relay(State(app): State<ApiState>, Query(q): Params, body: Bytes) -> Response {
    let parsed = parse_object(&body).and_then(|m| {
        hexfmt::decode(str_field(&m, "registration")?).ok_or_else(|| bad("registration is not hex"))
    });
    let bytes = match parsed {
        Ok(b) => b,
        Err(r) => return *r,
    };
    let result = tokio::task::spawn_blocking(move || {
        on_node(&app, &q, |n| n.relay_registration_receipt(&bytes))
    })
    .await;
    match result {
        Ok(Ok(Ok((party, receipt)))) => json_response(
            StatusCode::OK,
            json!({ "party_id": party.to_hex(), "submission_id": hexfmt::encode(&receipt) }),
        ),
        // Bytes that are not a registration are the caller's mistake.
        Ok(Ok(Err(e @ NodeError::Local(_)))) => bad_resp(e),
        Ok(Ok(Err(e))) => node_error(&e),
        Ok(Err(r)) => *r,
        Err(e) => bad_resp(e),
    }
}
