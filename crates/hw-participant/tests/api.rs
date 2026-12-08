// SPDX-License-Identifier: Apache-2.0

use axum::Router;
use axum::body::{Body, to_bytes as body_bytes};
use axum::http::{Request, StatusCode};
use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_ledger::evidence::verify_evidence;
use hw_participant::{ApiState, Domains, InMemoryLink, Participant, router};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::batch::Evidence;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::hexfmt;
use hw_types::ids::PartyId;
use hw_types::records::{Authorization, Command};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const START: u64 = 5_000_000_000;

struct Rig {
    seq: Arc<Mutex<Sequencer>>,
    domains: Arc<Mutex<Domains>>,
    router: Router,
}

fn entropy() -> hw_participant::Entropy {
    let mut state = 0x9E37_79B9u64;
    Box::new(move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *b = ((z ^ (z >> 31)) >> 24) as u8;
        }
    })
}

fn rig_with(mut config: Config, debug_held: bool) -> Rig {
    config.algs.root = "ml-dsa-65".into();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], START);
    let clock = Arc::new(TestClock::new(START));
    let seq = Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        clock.clone(),
    )));
    let node = Participant::new(
        Box::new(InMemoryLink::new(seq.clone())),
        config,
        None,
        clock,
        entropy(),
    )
    .unwrap();
    let state = ApiState::single(node, debug_held);
    let domains = state.domains.clone();
    let router = router(state);
    Rig {
        seq,
        domains,
        router,
    }
}

fn rig() -> Rig {
    rig_with(Config::default(), false)
}

impl Rig {
    async fn call(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Vec<u8>) {
        let req = Request::builder().method(method).uri(uri);
        let req = match body {
            Some(v) => req
                .header("content-type", "application/json")
                .body(Body::from(v.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let resp = self.router.clone().oneshot_for_test(req).await;
        let status = resp.status();
        let bytes = body_bytes(resp.into_body(), usize::MAX).await.unwrap();
        (status, bytes.to_vec())
    }

    async fn json(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let (s, b) = self.call(method, uri, body).await;
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    fn on_node<T>(&self, f: impl FnOnce(&mut Participant) -> T) -> T {
        let mut domains = self.domains.lock().unwrap();
        let id = domains.resolve(None).unwrap();
        f(domains.node_mut(&id).unwrap())
    }

    /// Order what is queued and let the node verify it.
    fn settle(&self) {
        self.seq.lock().unwrap().tick();
        self.on_node(|n| n.sync(0).unwrap());
    }

    async fn party_with_lanes(&self, lanes: u64) -> String {
        let (s, v) = self
            .json("POST", "/v1/parties", Some(json!({"label": "A"})))
            .await;
        assert_eq!(s, StatusCode::OK, "{v}");
        let party = v["party_id"].as_str().unwrap().to_string();
        let (s, v) = self
            .json(
                "POST",
                &format!("/v1/parties/{party}/lanes"),
                Some(json!({"kind": "chain", "count": lanes})),
            )
            .await;
        assert_eq!(s, StatusCode::OK, "{v}");
        assert_eq!(v["lanes"].as_array().unwrap().len() as u64, lanes);
        self.settle();
        party
    }
}

trait OneShot {
    async fn oneshot_for_test(self, req: Request<Body>) -> axum::response::Response;
}

impl OneShot for Router {
    async fn oneshot_for_test(self, req: Request<Body>) -> axum::response::Response {
        use tower::ServiceExt;
        self.oneshot(req).await.unwrap()
    }
}

fn iou_hex(party: &str, amount: u64) -> String {
    let p = PartyId::from_hex(party).unwrap();
    let cmd = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: p,
            owner: PartyId([3; 32]),
            amount,
        }
        .to_bytes(),
    };
    hexfmt::encode(&to_bytes(&cmd))
}

#[tokio::test]
async fn create_party_then_lanes_then_command_roundtrip() {
    let r = rig();
    let party = r.party_with_lanes(2).await;
    let (s, v) = r
        .json(
            "POST",
            "/v1/commands",
            Some(json!({"party": party, "command_hex": iou_hex(&party, 5)})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let sid = v["submission_id"].as_str().unwrap().to_string();
    assert_eq!(sid.len(), 32);
    r.settle();
    let (s, v) = r.json("GET", &format!("/v1/submissions/{sid}"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["status"], "done");
    assert_eq!(v["outcome"], "Accepted");
}

#[tokio::test]
async fn submission_status_goes_from_pending_to_done_with_outcome_string() {
    let r = rig();
    let party = r.party_with_lanes(1).await;
    let (_, v) = r
        .json(
            "POST",
            "/v1/commands",
            Some(json!({"party": party, "command_hex": iou_hex(&party, 1)})),
        )
        .await;
    let sid = v["submission_id"].as_str().unwrap().to_string();
    let (_, v) = r.json("GET", &format!("/v1/submissions/{sid}"), None).await;
    assert_eq!(v, json!({"status": "pending"}));
    r.settle();
    let (_, v) = r.json("GET", &format!("/v1/submissions/{sid}"), None).await;
    assert_eq!(v["status"], "done");
    assert!(v["record_time"].as_u64().unwrap() >= START);
    assert_eq!(v["height"], 2);
    // A rejected one carries the rejection code as its outcome string.
    let (_, v) = r
        .json(
            "POST",
            "/v1/commands",
            Some(
                json!({"party": party, "command_hex": hexfmt::encode(&to_bytes(&Command::Create {
                template: "Nope".into(), args: vec![] }))}),
            ),
        )
        .await;
    let bad = v["submission_id"].as_str().unwrap().to_string();
    r.settle();
    let (_, v) = r.json("GET", &format!("/v1/submissions/{bad}"), None).await;
    assert_eq!(v["outcome"], "E_UNKNOWN_TEMPLATE");
}

#[tokio::test]
async fn busy_is_429() {
    let mut cfg = Config::default();
    cfg.lane.pipeline_depth = 1;
    let r = rig_with(cfg, false);
    let party = r.party_with_lanes(1).await;
    let body = |n| json!({"party": party, "command_hex": iou_hex(&party, n)});
    let (s, _) = r.json("POST", "/v1/commands", Some(body(1))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, v) = r.json("POST", "/v1/commands", Some(body(2))).await;
    assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(v, json!({"error": "busy"}));
}

#[tokio::test]
async fn authorize_returns_decodable_authorization() {
    let r = rig();
    let party = r.party_with_lanes(1).await;
    let (s, v) = r
        .json(
            "POST",
            "/v1/authorize",
            Some(json!({"party": party, "signing_input": {
                "submission_id": "42".repeat(16),
                "max_sequencing_time": START + 1_000,
                "command_hex": iou_hex(&party, 5),
            }})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let bytes = hexfmt::decode(v["authorization_hex"].as_str().unwrap()).unwrap();
    let auth: Authorization = from_bytes(&bytes, u32::MAX).unwrap();
    assert_eq!(auth.party.to_hex(), party);
    assert_eq!(auth.index, 1);
    assert!(!auth.sig.is_empty());
}

#[tokio::test]
async fn contracts_endpoint_lists_created_iou() {
    let r = rig();
    let party = r.party_with_lanes(1).await;
    r.json(
        "POST",
        "/v1/commands",
        Some(json!({"party": party, "command_hex": iou_hex(&party, 5)})),
    )
    .await;
    r.settle();
    let (s, v) = r
        .json(
            "GET",
            &format!("/v1/contracts?template=Iou&party={party}"),
            None,
        )
        .await;
    assert_eq!(s, StatusCode::OK);
    let list = v.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["template"], "Iou");
    assert_eq!(list[0]["signatories"], json!([party]));
    let (_, none) = r.json("GET", "/v1/contracts?template=Treasury", None).await;
    assert_eq!(none, json!([]));
    let (_, all) = r.json("GET", "/v1/contracts", None).await;
    assert_eq!(all.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn evidence_endpoint_returns_verifiable_bundle() {
    let r = rig();
    let party = r.party_with_lanes(1).await;
    let (_, v) = r
        .json(
            "POST",
            "/v1/commands",
            Some(json!({"party": party, "command_hex": iou_hex(&party, 5)})),
        )
        .await;
    let sid = v["submission_id"].as_str().unwrap().to_string();
    r.settle();
    let (s, bytes) = r.call("GET", &format!("/v1/evidence/{sid}"), None).await;
    assert_eq!(s, StatusCode::OK);
    let ev: Evidence = from_bytes(&bytes, u32::MAX).unwrap();
    let pk = MlDsa65Attestor::from_seed(&[5; 32]).public_key();
    assert_eq!(verify_evidence(&ev, &pk), Ok(()));
}

#[tokio::test]
async fn unknown_evidence_is_404() {
    let r = rig();
    let (s, v) = r
        .json("GET", &format!("/v1/evidence/{}", "00".repeat(16)), None)
        .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert!(v["error"].is_string());
}

#[tokio::test]
async fn health_reports_height_and_digest() {
    let r = rig();
    let (s, v) = r.json("GET", "/v1/health", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["height"], 0);
    assert_eq!(v["state_digest"].as_str().unwrap().len(), 64);
    r.party_with_lanes(1).await;
    let (_, v2) = r.json("GET", "/v1/health", None).await;
    assert_eq!(v2["height"], 1);
    let want = hexfmt::encode(&r.on_node(|n| n.health().1));
    assert_eq!(v2["state_digest"], want);
}

#[tokio::test]
async fn bad_hex_is_400() {
    let r = rig();
    let party = r.party_with_lanes(1).await;
    for (uri, body) in [
        ("/v1/parties/zz/lanes", json!({"count": 1})),
        ("/v1/commands", json!({"party": "xyz", "command_hex": "00"})),
        (
            "/v1/commands",
            json!({"party": party, "command_hex": "not hex"}),
        ),
        ("/v1/commands", json!({"party": party, "command_hex": "00"})),
        (
            "/v1/authorize",
            json!({"party": party, "signing_input": {"submission_id": "zz"}}),
        ),
        ("/v1/parties", json!({"no_label": true})),
    ] {
        let (s, v) = r.json("POST", uri, Some(body)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{uri} {v}");
        assert!(v["error"].is_string());
    }
    let (s, _) = r.call("POST", "/v1/parties", None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = r.call("GET", "/v1/submissions/short", None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn debug_held_is_404_without_hook() {
    let r = rig();
    let (s, _) = r.call("GET", "/debug/held", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let on = rig_with(Config::default(), true);
    let (s, v) = on.json("GET", "/debug/held", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v, json!([]));
}

#[tokio::test]
async fn lanes_listing_reports_root_signatures_and_reanchors() {
    let r = rig();
    let party = r.party_with_lanes(2).await;
    let (s, v) = r
        .json("GET", &format!("/v1/parties/{party}/lanes"), None)
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["root_signatures"], 3);
    assert_eq!(v["reanchors"], 0);
    let lanes = v["lanes"].as_array().unwrap();
    assert_eq!(lanes.len(), 2);
    for l in lanes {
        assert_eq!(l["kind"], "chain");
        assert_eq!(l["alg"], "p256");
        assert_eq!(l["status"], "open");
        assert_eq!(l["uses"], 0);
        assert_eq!(l["in_flight"], 0);
        assert_eq!(l["next_index"], 1);
    }
    // Revoking one through the API shows up once sequenced.
    let first = lanes[0]["id"].as_str().unwrap().to_string();
    let (s, _) = r
        .json(
            "POST",
            &format!("/v1/parties/{party}/revoke"),
            Some(json!({"delegation_id": first})),
        )
        .await;
    assert_eq!(s, StatusCode::OK);
    r.settle();
    let (_, v) = r
        .json("GET", &format!("/v1/parties/{party}/lanes"), None)
        .await;
    assert_eq!(v["root_signatures"], 4);
    let revoked = v["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["status"] == "revoked")
        .count();
    assert_eq!(revoked, 1);
}
