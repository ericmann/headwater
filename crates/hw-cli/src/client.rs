// SPDX-License-Identifier: Apache-2.0

//! The participant API as a trait with two implementations: HTTP (the JSON of
//! SPEC 6.4, ids and bytes as lowercase hex) and an in-process participant.

use hw_participant::{LaneKind, LaneRequest, Participant, SubmissionStatus, SubmitError};
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::hexfmt;
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{Authorization, Command, LaneStatus};
use hw_types::reject::{Outcome, Reject};
use serde_json::{Value, json};
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    /// Every lane is at its pipeline depth; the caller may retry.
    Busy,
    NotFound(String),
    BadRequest(String),
    Server(String),
    Transport(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Busy => f.write_str("busy: every lane is at its pipeline depth"),
            ApiError::NotFound(m) => write!(f, "not found: {m}"),
            ApiError::BadRequest(m) => write!(f, "bad request: {m}"),
            ApiError::Server(m) => write!(f, "participant error: {m}"),
            ApiError::Transport(m) => write!(f, "transport: {m}"),
        }
    }
}

impl std::error::Error for ApiError {}

#[derive(Clone, Debug)]
pub struct CommandRequest {
    pub party: PartyId,
    pub command: Command,
    pub co: Vec<Authorization>,
    pub fixed: Option<(SubmissionId, u64)>,
    pub lane: Option<DelegationId>,
}

impl CommandRequest {
    pub fn new(party: PartyId, command: Command) -> Self {
        CommandRequest {
            party,
            command,
            co: Vec::new(),
            fixed: None,
            lane: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmissionView {
    Pending {
        resubmitted_as: Option<SubmissionId>,
    },
    Done {
        record_time: u64,
        outcome: Outcome,
        height: u64,
        resubmitted_as: Option<SubmissionId>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractView {
    pub id: ContractId,
    pub template: String,
    pub args: Vec<u8>,
    pub signatories: Vec<PartyId>,
    pub observers: Vec<PartyId>,
    pub created_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneView {
    pub id: DelegationId,
    pub kind: String,
    pub alg: String,
    pub status: String,
    pub uses: u64,
    pub in_flight: u64,
    pub next_index: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneListing {
    pub root_signatures: u64,
    pub reanchors: u64,
    pub lanes: Vec<LaneView>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Health {
    pub height: u64,
    pub state_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainView {
    pub label: String,
    pub domain_id: DomainId,
    pub height: u64,
    pub state_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkView {
    pub peer_id: DomainId,
    pub ordering_pk: Vec<u8>,
    /// `any` or `pq-only`.
    pub inbound: String,
    pub active: bool,
}

/// A journal entry as the participant answers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReassignmentEntry {
    pub local_id: u64,
    pub reassignment_id: Option<ReassignmentId>,
    pub contract_id: ContractId,
    pub from: String,
    pub to: String,
    pub party: PartyId,
    pub state: String,
    pub code: Option<Reject>,
    pub states: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReassignmentsView {
    pub outbound: Vec<(ReassignmentId, ContractId)>,
    /// With the domain's decision, `Assigned` or `Refused`.
    pub inbound: Vec<(ReassignmentId, String)>,
    pub journal: Vec<ReassignmentEntry>,
}

fn unsupported<T>(method: &str) -> Result<T, ApiError> {
    Err(ApiError::BadRequest(format!(
        "not supported by this participant: {method}"
    )))
}

/// One method per SPEC 6.4 row, plus `held` for the debug hook, and the methods of a
/// participant that follows several domains.
pub trait ParticipantApi {
    fn create_party(&mut self, label: &str) -> Result<PartyId, ApiError>;
    fn create_lanes(
        &mut self,
        party: PartyId,
        req: &LaneRequest,
    ) -> Result<Vec<DelegationId>, ApiError>;
    fn lanes(&mut self, party: PartyId) -> Result<LaneListing, ApiError>;
    fn submit_command(&mut self, req: &CommandRequest) -> Result<SubmissionId, ApiError>;
    fn authorize(
        &mut self,
        party: PartyId,
        submission_id: SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Result<Authorization, ApiError>;
    fn submission(&mut self, id: SubmissionId) -> Result<SubmissionView, ApiError>;
    fn contracts(
        &mut self,
        template: Option<&str>,
        party: Option<PartyId>,
    ) -> Result<Vec<ContractView>, ApiError>;
    fn evidence(&mut self, id: SubmissionId) -> Result<Option<Evidence>, ApiError>;
    fn revoke(&mut self, party: PartyId, delegation: DelegationId) -> Result<(), ApiError>;
    fn health(&mut self) -> Result<Health, ApiError>;
    fn held(&mut self) -> Result<Vec<Vec<u8>>, ApiError>;

    /// Scope later calls to one domain, by label or hex id; `None` names none.
    fn select_domain(&mut self, domain: Option<&str>) -> Result<(), ApiError> {
        match domain {
            None => Ok(()),
            Some(_) => unsupported("select_domain"),
        }
    }
    fn domains(&mut self) -> Result<Vec<DomainView>, ApiError> {
        unsupported("domains")
    }
    fn links(&mut self) -> Result<Vec<LinkView>, ApiError> {
        unsupported("links")
    }
    fn reassignments(&mut self) -> Result<ReassignmentsView, ApiError> {
        unsupported("reassignments")
    }
    fn reassign(
        &mut self,
        _contract: ContractId,
        _from: &str,
        _to: &str,
        _party: PartyId,
    ) -> Result<ReassignmentEntry, ApiError> {
        unsupported("reassign")
    }
    fn reclaim(
        &mut self,
        _id: ReassignmentId,
        _party: PartyId,
    ) -> Result<ReassignmentEntry, ApiError> {
        unsupported("reclaim")
    }
    /// The registration envelope of a party whose root the participant holds.
    fn registration(&mut self, _party: PartyId) -> Result<Vec<u8>, ApiError> {
        unsupported("registration")
    }
    /// Submit a registration envelope; returns the party and the receipt.
    fn relay_registration(&mut self, _envelope: &[u8]) -> Result<(PartyId, String), ApiError> {
        unsupported("relay_registration")
    }
}

/// `Outcome` from its `Display` string: `Accepted` or a rejection code.
pub fn parse_outcome(s: &str) -> Option<Outcome> {
    if s == Outcome::Accepted.to_string() {
        Some(Outcome::Accepted)
    } else {
        Reject::from_code(s).map(Outcome::Rejected)
    }
}

// ---- HTTP ----------------------------------------------------------------

pub struct HttpParticipant {
    base: String,
    agent: ureq::Agent,
    domain: Option<String>,
}

/// A query value with every byte outside the unreserved set escaped.
fn query_value(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

impl HttpParticipant {
    pub fn new(base: &str, timeout: Duration) -> HttpParticipant {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .build()
            .into();
        HttpParticipant {
            base: base.trim_end_matches('/').to_string(),
            agent,
            domain: None,
        }
    }

    fn send(
        &mut self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<(u16, Vec<u8>), ApiError> {
        let mut url = format!("{}{}", self.base, path);
        if let Some(domain) = &self.domain {
            // Routes that need no domain ignore it.
            url.push(if path.contains('?') { '&' } else { '?' });
            url.push_str("domain=");
            url.push_str(&query_value(domain));
        }
        let result = match (method, body) {
            ("POST", Some(b)) => self
                .agent
                .post(&url)
                .header("content-type", "application/json")
                .send(b.to_string()),
            ("POST", None) => self.agent.post(&url).send_empty(),
            _ => self.agent.get(&url).call(),
        };
        let mut resp = result.map_err(|e| ApiError::Transport(e.to_string()))?;
        let status = resp.status().as_u16();
        let bytes = resp
            .body_mut()
            .with_config()
            .limit(u64::MAX)
            .read_to_vec()
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        Ok((status, bytes))
    }

    /// A JSON reply on success, a typed error otherwise.
    fn json(&mut self, method: &str, path: &str, body: Option<Value>) -> Result<Value, ApiError> {
        let (status, bytes) = self.send(method, path, body)?;
        let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        classify(status, &v)?;
        Ok(v)
    }
}

fn classify(status: u16, v: &Value) -> Result<(), ApiError> {
    if (200..300).contains(&status) {
        return Ok(());
    }
    let msg = v
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or("no error message")
        .to_string();
    Err(match status {
        429 => ApiError::Busy,
        404 => ApiError::NotFound(msg),
        400 => ApiError::BadRequest(msg),
        s => ApiError::Server(format!("status {s}: {msg}")),
    })
}

fn bad_reply(what: &str) -> ApiError {
    ApiError::Server(format!("unexpected reply: {what}"))
}

fn hex32<T: From<[u8; 32]>>(v: &Value, key: &str) -> Result<T, ApiError> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(hexfmt::decode)
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .map(T::from)
        .ok_or_else(|| bad_reply(key))
}

fn hex16(v: &Value, key: &str) -> Option<SubmissionId> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(hexfmt::decode)
        .and_then(|b| <[u8; 16]>::try_from(b).ok())
        .map(SubmissionId)
}

fn id32<T: From<[u8; 32]>>(s: &str) -> Option<T> {
    hexfmt::decode(s)
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .map(T::from)
}

fn array<'a>(v: &'a Value, what: &str) -> Result<&'a Vec<Value>, ApiError> {
    v.as_array().ok_or_else(|| bad_reply(what))
}

fn text(v: &Value, key: &str) -> Result<String, ApiError> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| bad_reply(key))
}

fn number(v: &Value, key: &str) -> Result<u64, ApiError> {
    v.get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| bad_reply(key))
}

fn reassignment_entry(v: &Value) -> Result<ReassignmentEntry, ApiError> {
    Ok(ReassignmentEntry {
        local_id: number(v, "local_id")?,
        reassignment_id: match v.get("reassignment_id") {
            Some(Value::Null) | None => None,
            Some(_) => Some(hex32(v, "reassignment_id")?),
        },
        contract_id: hex32(v, "contract_id")?,
        from: text(v, "from")?,
        to: text(v, "to")?,
        party: hex32(v, "party")?,
        state: text(v, "state")?,
        code: match v.get("code").and_then(Value::as_str) {
            None => None,
            Some(c) => Some(Reject::from_code(c).ok_or_else(|| bad_reply("code"))?),
        },
        states: v
            .get("states")
            .and_then(Value::as_array)
            .ok_or_else(|| bad_reply("states"))?
            .iter()
            .map(|s| {
                s.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| bad_reply("states"))
            })
            .collect::<Result<_, _>>()?,
    })
}

fn lane_request_json(req: &LaneRequest) -> Value {
    let mut m = serde_json::Map::new();
    m.insert(
        "kind".into(),
        json!(match req.kind {
            Some(LaneKind::Static) => "static",
            _ => "chain",
        }),
    );
    m.insert("count".into(), json!(req.count));
    if let Some(s) = &req.scope {
        m.insert(
            "scope".into(),
            json!({"templates": s.templates, "max_amount": s.max_amount}),
        );
    }
    if let Some(a) = req.alg {
        m.insert("alg".into(), json!(a.name()));
    }
    if let Some(t) = req.not_before {
        m.insert("not_before".into(), json!(t));
    }
    if let Some(t) = req.not_after {
        m.insert("not_after".into(), json!(t));
    }
    if let Some(d) = req.supersedes {
        m.insert("supersedes".into(), json!(d.to_hex()));
    }
    Value::Object(m)
}

impl ParticipantApi for HttpParticipant {
    fn select_domain(&mut self, domain: Option<&str>) -> Result<(), ApiError> {
        self.domain = domain.map(str::to_string);
        Ok(())
    }

    fn domains(&mut self) -> Result<Vec<DomainView>, ApiError> {
        let v = self.json("GET", "/v1/domains", None)?;
        array(&v, "domains")?
            .iter()
            .map(|d| {
                Ok(DomainView {
                    label: text(d, "label")?,
                    domain_id: hex32(d, "domain_id")?,
                    height: number(d, "height")?,
                    state_digest: hex32::<DigestBytes>(d, "state_digest")?.0,
                })
            })
            .collect()
    }

    fn links(&mut self) -> Result<Vec<LinkView>, ApiError> {
        let v = self.json("GET", "/v1/links", None)?;
        array(&v, "links")?
            .iter()
            .map(|l| {
                Ok(LinkView {
                    peer_id: hex32(l, "peer_id")?,
                    ordering_pk: hexfmt::decode(&text(l, "ordering_pk")?)
                        .ok_or_else(|| bad_reply("ordering_pk"))?,
                    inbound: text(l, "inbound")?,
                    active: l
                        .get("active")
                        .and_then(Value::as_bool)
                        .ok_or_else(|| bad_reply("active"))?,
                })
            })
            .collect()
    }

    fn reassignments(&mut self) -> Result<ReassignmentsView, ApiError> {
        let v = self.json("GET", "/v1/reassignments", None)?;
        let part = |key: &str| {
            v.get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| bad_reply(key))
        };
        Ok(ReassignmentsView {
            outbound: part("outbound")?
                .iter()
                .map(|x| Ok((hex32(x, "reassignment_id")?, hex32(x, "contract_id")?)))
                .collect::<Result<_, ApiError>>()?,
            inbound: part("inbound")?
                .iter()
                .map(|x| Ok((hex32(x, "reassignment_id")?, text(x, "decision")?)))
                .collect::<Result<_, ApiError>>()?,
            journal: part("journal")?
                .iter()
                .map(reassignment_entry)
                .collect::<Result<_, _>>()?,
        })
    }

    fn reassign(
        &mut self,
        contract: ContractId,
        from: &str,
        to: &str,
        party: PartyId,
    ) -> Result<ReassignmentEntry, ApiError> {
        let v = self.json(
            "POST",
            "/v1/reassign",
            Some(json!({
                "contract_id": contract.to_hex(),
                "from": from,
                "to": to,
                "party": party.to_hex(),
            })),
        )?;
        reassignment_entry(&v)
    }

    fn reclaim(
        &mut self,
        id: ReassignmentId,
        party: PartyId,
    ) -> Result<ReassignmentEntry, ApiError> {
        let v = self.json(
            "POST",
            "/v1/reclaim",
            Some(json!({ "reassignment_id": id.to_hex(), "party": party.to_hex() })),
        )?;
        reassignment_entry(&v)
    }

    fn registration(&mut self, party: PartyId) -> Result<Vec<u8>, ApiError> {
        let v = self.json(
            "GET",
            &format!("/v1/parties/{}/registration", party.to_hex()),
            None,
        )?;
        hexfmt::decode(&text(&v, "registration")?).ok_or_else(|| bad_reply("registration"))
    }

    fn relay_registration(&mut self, envelope: &[u8]) -> Result<(PartyId, String), ApiError> {
        let v = self.json(
            "POST",
            "/v1/registrations",
            Some(json!({ "registration": hexfmt::encode(envelope) })),
        )?;
        Ok((hex32(&v, "party_id")?, text(&v, "submission_id")?))
    }

    fn create_party(&mut self, label: &str) -> Result<PartyId, ApiError> {
        let v = self.json("POST", "/v1/parties", Some(json!({ "label": label })))?;
        hex32(&v, "party_id")
    }

    fn create_lanes(
        &mut self,
        party: PartyId,
        req: &LaneRequest,
    ) -> Result<Vec<DelegationId>, ApiError> {
        let v = self.json(
            "POST",
            &format!("/v1/parties/{}/lanes", party.to_hex()),
            Some(lane_request_json(req)),
        )?;
        v.get("lanes")
            .and_then(Value::as_array)
            .ok_or_else(|| bad_reply("lanes"))?
            .iter()
            .map(|x| {
                x.as_str()
                    .and_then(id32)
                    .ok_or_else(|| bad_reply("lane id"))
            })
            .collect()
    }

    fn lanes(&mut self, party: PartyId) -> Result<LaneListing, ApiError> {
        let v = self.json(
            "GET",
            &format!("/v1/parties/{}/lanes", party.to_hex()),
            None,
        )?;
        let num = |x: &Value, k: &str| x.get(k).and_then(Value::as_u64).ok_or_else(|| bad_reply(k));
        let text = |x: &Value, k: &str| {
            x.get(k)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| bad_reply(k))
        };
        let lanes = v
            .get("lanes")
            .and_then(Value::as_array)
            .ok_or_else(|| bad_reply("lanes"))?
            .iter()
            .map(|l| {
                Ok(LaneView {
                    id: hex32(l, "id")?,
                    kind: text(l, "kind")?,
                    alg: text(l, "alg")?,
                    status: text(l, "status")?,
                    uses: num(l, "uses")?,
                    in_flight: num(l, "in_flight")?,
                    next_index: num(l, "next_index")?,
                })
            })
            .collect::<Result<Vec<_>, ApiError>>()?;
        Ok(LaneListing {
            root_signatures: num(&v, "root_signatures")?,
            reanchors: num(&v, "reanchors")?,
            lanes,
        })
    }

    fn submit_command(&mut self, req: &CommandRequest) -> Result<SubmissionId, ApiError> {
        let mut m = serde_json::Map::new();
        m.insert("party".into(), json!(req.party.to_hex()));
        m.insert(
            "command_hex".into(),
            json!(hexfmt::encode(&to_bytes(&req.command))),
        );
        if !req.co.is_empty() {
            let co: Vec<String> = req
                .co
                .iter()
                .map(|a| hexfmt::encode(&to_bytes(a)))
                .collect();
            m.insert("co_authorizations".into(), json!(co));
        }
        if let Some((sid, t)) = req.fixed {
            m.insert("submission_id".into(), json!(sid.to_hex()));
            m.insert("max_sequencing_time".into(), json!(t));
        }
        if let Some(l) = req.lane {
            m.insert("lane".into(), json!(l.to_hex()));
        }
        let v = self.json("POST", "/v1/commands", Some(Value::Object(m)))?;
        hex16(&v, "submission_id").ok_or_else(|| bad_reply("submission_id"))
    }

    fn authorize(
        &mut self,
        party: PartyId,
        submission_id: SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Result<Authorization, ApiError> {
        let v = self.json(
            "POST",
            "/v1/authorize",
            Some(json!({
                "party": party.to_hex(),
                "signing_input": {
                    "submission_id": submission_id.to_hex(),
                    "max_sequencing_time": max_sequencing_time,
                    "command_hex": hexfmt::encode(&to_bytes(command)),
                }
            })),
        )?;
        let bytes = v
            .get("authorization_hex")
            .and_then(Value::as_str)
            .and_then(hexfmt::decode)
            .ok_or_else(|| bad_reply("authorization_hex"))?;
        from_bytes(&bytes, u32::MAX).map_err(|_| bad_reply("authorization"))
    }

    fn submission(&mut self, id: SubmissionId) -> Result<SubmissionView, ApiError> {
        let v = self.json("GET", &format!("/v1/submissions/{}", id.to_hex()), None)?;
        let resubmitted_as = hex16(&v, "resubmitted_as");
        match v.get("status").and_then(Value::as_str) {
            Some("pending") => Ok(SubmissionView::Pending { resubmitted_as }),
            Some("done") => Ok(SubmissionView::Done {
                record_time: v
                    .get("record_time")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| bad_reply("record_time"))?,
                outcome: v
                    .get("outcome")
                    .and_then(Value::as_str)
                    .and_then(parse_outcome)
                    .ok_or_else(|| bad_reply("outcome"))?,
                height: v
                    .get("height")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| bad_reply("height"))?,
                resubmitted_as,
            }),
            _ => Err(bad_reply("status")),
        }
    }

    fn contracts(
        &mut self,
        template: Option<&str>,
        party: Option<PartyId>,
    ) -> Result<Vec<ContractView>, ApiError> {
        let mut path = String::from("/v1/contracts?");
        if let Some(t) = template {
            path.push_str(&format!("template={t}&"));
        }
        if let Some(p) = party {
            path.push_str(&format!("party={}", p.to_hex()));
        }
        let v = self.json("GET", &path, None)?;
        let ids = |x: &Value, k: &str| -> Result<Vec<PartyId>, ApiError> {
            x.get(k)
                .and_then(Value::as_array)
                .ok_or_else(|| bad_reply(k))?
                .iter()
                .map(|s| s.as_str().and_then(id32).ok_or_else(|| bad_reply(k)))
                .collect()
        };
        v.as_array()
            .ok_or_else(|| bad_reply("contracts"))?
            .iter()
            .map(|c| {
                Ok(ContractView {
                    id: hex32(c, "id")?,
                    template: c
                        .get("template")
                        .and_then(Value::as_str)
                        .ok_or_else(|| bad_reply("template"))?
                        .to_string(),
                    args: c
                        .get("args_hex")
                        .and_then(Value::as_str)
                        .and_then(hexfmt::decode)
                        .ok_or_else(|| bad_reply("args_hex"))?,
                    signatories: ids(c, "signatories")?,
                    observers: ids(c, "observers")?,
                    created_at: c
                        .get("created_at")
                        .and_then(Value::as_u64)
                        .ok_or_else(|| bad_reply("created_at"))?,
                })
            })
            .collect()
    }

    fn evidence(&mut self, id: SubmissionId) -> Result<Option<Evidence>, ApiError> {
        let (status, bytes) = self.send("GET", &format!("/v1/evidence/{}", id.to_hex()), None)?;
        if status == 404 {
            return Ok(None);
        }
        classify(
            status,
            &serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )?;
        from_bytes(&bytes, u32::MAX)
            .map(Some)
            .map_err(|_| bad_reply("evidence"))
    }

    fn revoke(&mut self, party: PartyId, delegation: DelegationId) -> Result<(), ApiError> {
        self.json(
            "POST",
            &format!("/v1/parties/{}/revoke", party.to_hex()),
            Some(json!({ "delegation_id": delegation.to_hex() })),
        )
        .map(|_| ())
    }

    fn health(&mut self) -> Result<Health, ApiError> {
        let v = self.json("GET", "/v1/health", None)?;
        Ok(Health {
            height: v
                .get("height")
                .and_then(Value::as_u64)
                .ok_or_else(|| bad_reply("height"))?,
            state_digest: hex32::<DigestBytes>(&v, "state_digest")?.0,
        })
    }

    fn held(&mut self) -> Result<Vec<Vec<u8>>, ApiError> {
        let v = self.json("GET", "/debug/held", None)?;
        v.as_array()
            .ok_or_else(|| bad_reply("held"))?
            .iter()
            .map(|x| {
                x.as_str()
                    .and_then(hexfmt::decode)
                    .ok_or_else(|| bad_reply("held entry"))
            })
            .collect()
    }
}

/// A bare 32-byte value, so `hex32` can read the state digest.
struct DigestBytes([u8; 32]);

impl From<[u8; 32]> for DigestBytes {
    fn from(b: [u8; 32]) -> Self {
        DigestBytes(b)
    }
}

// ---- in process ------------------------------------------------------------

/// A participant running in this process (the in-process demo and tests).
#[derive(Clone)]
pub struct LocalParticipant {
    node: Arc<Mutex<Participant>>,
}

impl LocalParticipant {
    pub fn new(node: Arc<Mutex<Participant>>) -> Self {
        LocalParticipant { node }
    }

    pub fn node(&self) -> Arc<Mutex<Participant>> {
        self.node.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Participant> {
        self.node.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn from_submit_error(e: SubmitError) -> ApiError {
    match e {
        SubmitError::Busy => ApiError::Busy,
        SubmitError::UnknownParty | SubmitError::UnknownLane => ApiError::NotFound(e.to_string()),
        SubmitError::Unsupported(m) => ApiError::BadRequest(m),
        SubmitError::Node(n) => ApiError::Server(n.to_string()),
    }
}

impl ParticipantApi for LocalParticipant {
    fn create_party(&mut self, label: &str) -> Result<PartyId, ApiError> {
        self.lock()
            .create_party(label)
            .map_err(|e| ApiError::Server(e.to_string()))
    }

    fn create_lanes(
        &mut self,
        party: PartyId,
        req: &LaneRequest,
    ) -> Result<Vec<DelegationId>, ApiError> {
        self.lock()
            .create_lanes(party, req.clone())
            .map_err(from_submit_error)
    }

    fn lanes(&mut self, party: PartyId) -> Result<LaneListing, ApiError> {
        let info = self.lock().lanes(&party);
        Ok(LaneListing {
            root_signatures: info.root_signatures,
            reanchors: info.reanchors,
            lanes: info
                .lanes
                .iter()
                .map(|l| LaneView {
                    id: l.id,
                    kind: match l.kind {
                        LaneKind::Chain => "chain".into(),
                        LaneKind::Static => "static".into(),
                    },
                    alg: AlgId::name(l.alg).to_string(),
                    status: if !l.accepted {
                        "pending".into()
                    } else {
                        match l.status {
                            LaneStatus::Open => "open".into(),
                            LaneStatus::Closed => "closed".into(),
                            LaneStatus::Revoked => "revoked".into(),
                        }
                    },
                    uses: l.uses,
                    in_flight: l.in_flight as u64,
                    next_index: l.next_index,
                })
                .collect(),
        })
    }

    fn submit_command(&mut self, req: &CommandRequest) -> Result<SubmissionId, ApiError> {
        self.lock()
            .submit_command(
                req.party,
                req.command.clone(),
                req.co.clone(),
                req.fixed,
                req.lane,
            )
            .map_err(from_submit_error)
    }

    fn authorize(
        &mut self,
        party: PartyId,
        submission_id: SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Result<Authorization, ApiError> {
        self.lock()
            .authorize(party, submission_id, max_sequencing_time, command)
            .map_err(from_submit_error)
    }

    fn submission(&mut self, id: SubmissionId) -> Result<SubmissionView, ApiError> {
        let node = self.lock();
        let resubmitted_as = node.resubmitted_as(&id);
        Ok(match node.submission(&id) {
            SubmissionStatus::Pending => SubmissionView::Pending { resubmitted_as },
            SubmissionStatus::Done {
                record_time,
                outcome,
                height,
            } => SubmissionView::Done {
                record_time,
                outcome,
                height,
                resubmitted_as,
            },
        })
    }

    fn contracts(
        &mut self,
        template: Option<&str>,
        party: Option<PartyId>,
    ) -> Result<Vec<ContractView>, ApiError> {
        Ok(self
            .lock()
            .contracts(template, party)
            .into_iter()
            .map(|c| ContractView {
                id: c.id,
                template: c.template,
                args: c.args,
                signatories: c.signatories.into_iter().collect(),
                observers: c.observers.into_iter().collect(),
                created_at: c.created_at,
            })
            .collect())
    }

    fn evidence(&mut self, id: SubmissionId) -> Result<Option<Evidence>, ApiError> {
        Ok(self.lock().evidence(&id))
    }

    fn revoke(&mut self, party: PartyId, delegation: DelegationId) -> Result<(), ApiError> {
        self.lock()
            .revoke(party, delegation)
            .map_err(from_submit_error)
    }

    fn health(&mut self) -> Result<Health, ApiError> {
        let (height, state_digest) = self.lock().health();
        Ok(Health {
            height,
            state_digest,
        })
    }

    fn held(&mut self) -> Result<Vec<Vec<u8>>, ApiError> {
        Ok(self.lock().held())
    }
}
