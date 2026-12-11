// SPDX-License-Identifier: Apache-2.0

//! SPEC 6.4: the participant's JSON control API. JSON exists only here, at the
//! boundary; everything hashed or signed is canonical bytes carried as hex.

use crate::domains::Domains;
use crate::lanes::{LaneKind, LaneRequest, SubmitError};
use crate::node::{NodeError, Participant, SubmissionStatus};
use crate::reassign::ReassignError;
use crate::reassign::journal::{JournalEntry, ReassignState};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use hw_ledger::InboundDecision;
use hw_types::alg::{AlgId, Role};
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::hexfmt;
use hw_types::ids::{ContractId, DelegationId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{Authorization, Command, Inbound, LaneStatus, Scope};
use hw_types::reject::Reject;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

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
        .route("/v1/reassign", post(reassign))
        .route("/v1/reclaim", post(reclaim))
        .route("/v1/reassignments", get(reassignments))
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
    // The root algorithm is optional and resolved in the root role; the default is `algs.root`.
    let root_alg = match m.get("root_alg").and_then(Value::as_str) {
        None => None,
        Some(name) => match AlgId::by_role(Role::Root, name) {
            Some(a) => Some(a),
            None => return *bad(format!("{name} is not a root algorithm")),
        },
    };
    let result = tokio::task::spawn_blocking(move || {
        on_node(&app, &q, |n| n.create_party_with(&label, root_alg))
    })
    .await;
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
            // A name is resolved in the lane's role: one name can be two rows,
            // one of them for a `Static` lane.
            let role = match kind {
                LaneKind::Chain => Role::ChainLane,
                LaneKind::Static => Role::StaticLane,
            };
            // A classical row can name a `Static` lane under `bench.allow_classical_static`;
            // whether the domain accepts it is the ledger's decision, not the API's.
            Some(
                AlgId::by_role(role, name)
                    .or_else(|| {
                        (kind == LaneKind::Static)
                            .then(|| AlgId::by_role(Role::ChainLane, name))
                            .flatten()
                    })
                    .ok_or_else(|| bad(format!("{name} is not a lane algorithm of that kind")))?,
            )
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
    let ((height, digest), mut facts) =
        match on_node(&app, &q, |n| (n.health(), algorithm_facts(n))) {
            Ok(h) => h,
            Err(r) => return *r,
        };
    facts["height"] = json!(height);
    facts["state_digest"] = json!(hexfmt::encode(&digest));
    json_response(StatusCode::OK, facts)
}

/// What the node knows of the domain's algorithms (PROTO 9, 12): the genesis version, the
/// accepted rows, each retirement time with whether it is in force at the last record time
/// this node has applied, and whether a quantum day is effective then.
fn algorithm_facts(n: &Participant) -> Value {
    let state = n.state();
    let p = &state.params;
    let names = |rows: &[AlgId]| rows.iter().map(|a| a.name()).collect::<Vec<_>>();
    let at = n.latest_record_time;
    let retirements: Vec<Value> = state
        .retirement
        .iter()
        .map(|(alg, t)| json!({ "alg": alg.name(), "at": t, "retired": *t <= at }))
        .collect();
    json!({
        "genesis_version": p.version,
        "algorithms": {
            "root": names(&p.root_algs),
            "chain": names(&p.chain_algs),
            "static": names(&p.static_algs),
            "ordering": p.ordering_alg.name(),
            "governance": p.governance_alg.name(),
            "seal": p.seal_alg.name(),
        },
        "retirements": retirements,
        "quantum_day_effective": hw_ledger::quantum_day::quantum_day_effective(state, at),
    })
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
                    "ordering_alg": link.ordering_alg.name(),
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

/// A journal entry as the API shows it.
fn entry_json(domains: &Domains, e: &JournalEntry) -> Value {
    let name = |id| {
        domains
            .label_of(id)
            .map_or_else(|| id.to_hex(), str::to_string)
    };
    json!({
        "local_id": e.local_id,
        "reassignment_id": e.reassignment_id.map(|r| r.to_hex()),
        "contract_id": e.contract_id.to_hex(),
        "from": name(&e.from),
        "to": name(&e.to),
        "party": e.party.to_hex(),
        "state": e.state.name(),
        "code": e.last_code.map(|c| c.as_str()),
        "states": domains
            .journal()
            .states(e.local_id)
            .iter()
            .map(ReassignState::name)
            .collect::<Vec<_>>(),
    })
}

fn reassign_error(e: &ReassignError) -> Response {
    let status = match e {
        ReassignError::UnknownDomain => StatusCode::BAD_REQUEST,
        ReassignError::UnknownParty
        | ReassignError::NotActive
        | ReassignError::UnknownReassignment => StatusCode::NOT_FOUND,
        ReassignError::WrongState(_) => StatusCode::CONFLICT,
        ReassignError::Submit(s) => return submit_error(s),
        ReassignError::Journal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    json_response(status, json!({ "error": e.to_string() }))
}

/// Answer with the entry once `done` says so, or after `reassign.wait_ms`. The
/// reassignment goes on either way: nothing is abandoned when the wait ends.
async fn answer_when(
    app: ApiState,
    local_id: u64,
    done: impl Fn(&JournalEntry) -> bool,
) -> Response {
    let (wait, pause) = {
        let domains = lock(&app);
        let config = domains
            .ids()
            .first()
            .and_then(|id| domains.node(id))
            .map(|n| n.config().clone())
            .unwrap_or_default();
        (
            Duration::from_millis(config.reassign.wait_ms),
            Duration::from_millis(config.batch.interval_ms.max(1)),
        )
    };
    let watch = async {
        while !lock(&app).journal().entry(local_id).is_some_and(&done) {
            tokio::time::sleep(pause).await;
        }
    };
    // A wait that runs out is not an error.
    let _ = tokio::time::timeout(wait, watch).await;
    let domains = lock(&app);
    match domains.journal().entry(local_id) {
        Some(e) => json_response(StatusCode::OK, entry_json(&domains, e)),
        None => reassign_error(&ReassignError::UnknownReassignment),
    }
}

async fn reassign(State(app): State<ApiState>, body: Bytes) -> Response {
    let parsed = parse_object(&body).and_then(|m| {
        Ok((
            hex_id::<32>(str_field(&m, "contract_id")?, "contract id").map(ContractId)?,
            str_field(&m, "from")?.to_string(),
            str_field(&m, "to")?.to_string(),
            party_id(str_field(&m, "party")?)?,
        ))
    });
    let (contract, from, to, party) = match parsed {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let shared = app.clone();
    let started = tokio::task::spawn_blocking(move || {
        let mut domains = lock(&shared);
        let from = domains.resolve(Some(&from)).map_err(bad)?;
        let to = domains.resolve(Some(&to)).map_err(bad)?;
        // Asking again for a move that waits on a missing registration retries it.
        let waiting = domains
            .journal()
            .entries()
            .find(|e| {
                e.contract_id == contract
                    && e.from == from
                    && e.to == to
                    && e.state == ReassignState::Unassigned
                    && e.last_code == Some(Reject::UnknownParty)
            })
            .map(|e| e.local_id);
        match waiting {
            Some(id) => domains.retry_reassignment(id),
            None => domains.start_reassignment(contract, from, to, party),
        }
        .map_err(|e| Box::new(reassign_error(&e)))
    })
    .await;
    match started {
        Ok(Ok(entry)) => {
            // A retry is answered once its assign is, a new move once its unassign is.
            let retry = entry.state == ReassignState::Unassigned;
            let sent = entry.assign_submissions.len();
            answer_when(app, entry.local_id, move |e| {
                if retry {
                    e.state != ReassignState::Unassigned
                        || (e.last_code.is_some() && e.assign_submissions.len() >= sent)
                } else {
                    e.state != ReassignState::Started
                }
            })
            .await
        }
        Ok(Err(r)) => *r,
        Err(e) => bad_resp(e),
    }
}

async fn reclaim(State(app): State<ApiState>, body: Bytes) -> Response {
    let parsed = parse_object(&body).and_then(|m| {
        Ok((
            hex_id::<32>(str_field(&m, "reassignment_id")?, "reassignment id")
                .map(ReassignmentId)?,
            party_id(str_field(&m, "party")?)?,
        ))
    });
    let (id, party) = match parsed {
        Ok(p) => p,
        Err(r) => return *r,
    };
    let shared = app.clone();
    let started = tokio::task::spawn_blocking(move || {
        lock(&shared)
            .reclaim_reassignment(id, party)
            .map_err(|e| Box::new(reassign_error(&e)))
    })
    .await;
    match started {
        Ok(Ok(entry)) => {
            let before = entry.last_code;
            answer_when(app, entry.local_id, move |e| {
                e.state != ReassignState::Refused || e.last_code != before
            })
            .await
        }
        Ok(Err(r)) => *r,
        Err(e) => bad_resp(e),
    }
}

async fn reassignments(State(app): State<ApiState>, Query(q): Params) -> Response {
    let found = on_node(&app, &q, |n| {
        let state = n.state();
        let outbound: Vec<Value> = state
            .outbound
            .iter()
            .map(|(id, c)| json!({ "reassignment_id": id.to_hex(), "contract_id": c.id.to_hex() }))
            .collect();
        let inbound: Vec<Value> = state
            .inbound
            .iter()
            .map(|(id, decision)| {
                json!({
                    "reassignment_id": id.to_hex(),
                    "decision": match decision {
                        InboundDecision::Assigned => "Assigned",
                        InboundDecision::Refused => "Refused",
                    },
                })
            })
            .collect();
        (state.domain, outbound, inbound)
    });
    let (domain, outbound, inbound) = match found {
        Ok(f) => f,
        Err(r) => return *r,
    };
    let domains = lock(&app);
    let journal: Vec<Value> = domains
        .journal()
        .entries()
        .filter(|e| e.from == domain || e.to == domain)
        .map(|e| entry_json(&domains, e))
        .collect();
    json_response(
        StatusCode::OK,
        json!({ "outbound": outbound, "inbound": inbound, "journal": journal }),
    )
}
