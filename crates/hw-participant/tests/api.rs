// SPDX-License-Identifier: Apache-2.0

use axum::Router;
use axum::body::{Body, to_bytes as body_bytes};
use axum::http::{Request, StatusCode};
use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::{Attestor, RootScheme};
use hw_ledger::build::{approve_domain_link, new_domain_link};
use hw_ledger::evidence::verify_evidence;
use hw_participant::{ApiState, Domains, InMemoryLink, Participant, parse_domains, router};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::hexfmt;
use hw_types::ids::PartyId;
use hw_types::records::{Authorization, Command, Envelope, Inbound};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
    assert_eq!(
        verify_evidence(&ev, hw_types::alg::V1_ORDERING, &pk),
        Ok(())
    );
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

/// A router over two domains, `east` and `west`, with their sequencers.
fn two_domains() -> (Rig, Arc<Mutex<Sequencer>>) {
    two_domains_with(Config::default())
}

fn two_domains_with(mut config: Config) -> (Rig, Arc<Mutex<Sequencer>>) {
    config.algs.root = "ml-dsa-65".into();
    let clock = Arc::new(TestClock::new(START));
    let governance: Vec<_> = (0..3u8)
        .map(|i| {
            common_root()
                .keygen(&vec![60 + i; common_root().seed_len()])
                .unwrap()
        })
        .collect();
    let seqs: Vec<Arc<Mutex<Sequencer>>> = [(5u8, "east"), (6, "west")]
        .iter()
        .map(|(seed, label)| {
            let mut config = config.clone();
            config.domain.label = (*label).into();
            let attestor = MlDsa65Attestor::from_seed(&[*seed; 32]);
            let seal_keys = seal().keygen(&[7; 96]);
            let genesis = make_genesis(
                &config,
                &attestor.public_key(),
                &seal_keys,
                governance.iter().map(|k| k.pk.clone()).collect(),
                START,
            );
            Arc::new(Mutex::new(Sequencer::new(
                genesis,
                config,
                Box::new(MlDsa65Attestor::from_seed(&[*seed; 32])),
                seal_keys,
                clock.clone(),
            )))
        })
        .collect();
    let specs = parse_domains("east=0,west=1", "0").unwrap();
    let domains = Domains::open(
        &specs,
        &config,
        None,
        clock,
        |spec| {
            let index: usize = spec.url.parse().unwrap();
            Box::new(InMemoryLink::new(seqs[index].clone()))
        },
        entropy,
    )
    .unwrap();
    let domains = Arc::new(Mutex::new(domains));
    let router = router(ApiState {
        domains: domains.clone(),
        debug_held: true,
    });
    let rig = Rig {
        seq: seqs[0].clone(),
        domains,
        router,
    };
    (rig, seqs[1].clone())
}

fn settle_both(rig: &Rig, west: &Arc<Mutex<Sequencer>>) {
    rig.seq.lock().unwrap().tick();
    west.lock().unwrap().tick();
    let mut domains = rig.domains.lock().unwrap();
    for id in domains.ids() {
        domains.node_mut(&id).unwrap().sync(0).unwrap();
    }
}

fn common_root() -> &'static dyn RootScheme {
    root_scheme(AlgId::MlDsa65).unwrap()
}

/// Every route of 0.2, with a body that is well formed enough to reach the domain.
fn old_routes() -> Vec<(&'static str, String, Option<Value>)> {
    let party = "11".repeat(32);
    let sid = "22".repeat(16);
    let command = hexfmt::encode(&to_bytes(&Command::Create {
        template: "Iou".into(),
        args: Vec::new(),
    }));
    vec![
        ("POST", "/v1/parties".into(), Some(json!({"label": "A"}))),
        (
            "POST",
            format!("/v1/parties/{party}/lanes"),
            Some(json!({})),
        ),
        ("GET", format!("/v1/parties/{party}/lanes"), None),
        (
            "POST",
            format!("/v1/parties/{party}/revoke"),
            Some(json!({"delegation_id": party})),
        ),
        (
            "POST",
            "/v1/commands".into(),
            Some(json!({"party": party, "command_hex": command})),
        ),
        (
            "POST",
            "/v1/authorize".into(),
            Some(json!({"party": party, "signing_input": {
                "submission_id": sid, "max_sequencing_time": 1, "command_hex": command}})),
        ),
        ("GET", format!("/v1/submissions/{sid}"), None),
        ("GET", "/v1/contracts".into(), None),
        ("GET", format!("/v1/evidence/{sid}"), None),
        ("GET", "/v1/health".into(), None),
        ("GET", "/debug/held".into(), None),
    ]
}

#[tokio::test]
async fn every_0_2_route_accepts_a_domain_query() {
    let (r, _west) = two_domains();
    for (method, uri, body) in old_routes() {
        let (status, value) = r
            .json(method, &format!("{uri}?domain=west"), body.clone())
            .await;
        // Past domain selection: whatever it answers, it is not the domain error.
        assert!(value.get("domains").is_none(), "{method} {uri}: {value}");
        assert_ne!(status, StatusCode::METHOD_NOT_ALLOWED, "{method} {uri}");
        let (status, value) = r.json(method, &format!("{uri}?domain=north"), body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{method} {uri}: {value}");
        assert_eq!(value["domains"], json!(["east", "west"]), "{method} {uri}");
    }
    // A hex id names a domain as well as its label does.
    let (_, list) = r.json("GET", "/v1/domains", None).await;
    let id = list[1]["domain_id"].as_str().unwrap();
    let (status, _) = r
        .json("GET", &format!("/v1/health?domain={id}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_route_without_domain_on_two_domains_answers_400_with_the_labels() {
    let (r, _west) = two_domains();
    for (method, uri, body) in old_routes() {
        let (status, value) = r.json(method, &uri, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{method} {uri}: {value}");
        assert_eq!(value["domains"], json!(["east", "west"]), "{method} {uri}");
        assert!(value["error"].as_str().unwrap().contains("east, west"));
    }
    for uri in ["/v1/links"] {
        let (status, value) = r.json("GET", uri, None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{value}");
    }
}

#[tokio::test]
async fn domains_route_lists_label_id_height_and_digest() {
    let (r, west) = two_domains();
    let (status, _) = r
        .json(
            "POST",
            "/v1/parties?domain=west",
            Some(json!({"label": "A"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    settle_both(&r, &west);
    let (status, list) = r.json("GET", "/v1/domains", None).await;
    assert_eq!(status, StatusCode::OK);
    let want: Vec<Value> = r
        .domains
        .lock()
        .unwrap()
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
    assert_eq!(list, Value::Array(want));
    assert_eq!(list[0]["label"], "east");
    assert_eq!(list[0]["height"], 0);
    assert_eq!(list[1]["height"], 1);
}

#[tokio::test]
async fn links_route_reports_the_link_state() {
    let (r, west) = two_domains();
    let (_, list) = r.json("GET", "/v1/links?domain=east", None).await;
    assert_eq!(list, json!([]));
    let (east_id, peer) = {
        let domains = r.domains.lock().unwrap();
        let east = domains.resolve(Some("east")).unwrap();
        let west_id = domains.resolve(Some("west")).unwrap();
        (
            east,
            domains
                .node(&west_id)
                .unwrap()
                .domain_genesis()
                .v1()
                .cloned()
                .unwrap(),
        )
    };
    let mut link = new_domain_link(east_id, peer.clone(), Inbound::PqOnly, true, [3; 16]);
    for i in 0..2u8 {
        let keys = common_root()
            .keygen(&vec![60 + i; common_root().seed_len()])
            .unwrap();
        approve_domain_link(&mut link, u32::from(i), &keys);
    }
    r.seq
        .lock()
        .unwrap()
        .submit_bytes(&to_bytes(&Envelope::DomainLink(link)), false)
        .unwrap();
    settle_both(&r, &west);
    let (status, list) = r.json("GET", "/v1/links?domain=east", None).await;
    assert_eq!(status, StatusCode::OK);
    let west_id = r.domains.lock().unwrap().resolve(Some("west")).unwrap();
    assert_eq!(
        list,
        json!([{
            "peer_id": west_id.to_hex(),
            "ordering_pk": hexfmt::encode(&peer.ordering_pk),
            "inbound": "pq-only",
            "active": true,
            "ordering_alg": hw_types::alg::AlgId::OrderingMlDsa65.name(),
        }])
    );
}

#[tokio::test]
async fn registration_export_and_relay_round_trip() {
    let (r, west) = two_domains();
    let (_, made) = r
        .json(
            "POST",
            "/v1/parties?domain=east",
            Some(json!({"label": "A"})),
        )
        .await;
    let party = made["party_id"].as_str().unwrap().to_string();
    let (status, exported) = r
        .json("GET", &format!("/v1/parties/{party}/registration"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{exported}");
    let (status, relayed) = r
        .json(
            "POST",
            "/v1/registrations?domain=west",
            Some(json!({"registration": exported["registration"]})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{relayed}");
    assert_eq!(relayed["party_id"], json!(party));
    assert_eq!(relayed["submission_id"].as_str().unwrap().len(), 32);
    settle_both(&r, &west);
    let bytes: [u8; 32] = hexfmt::decode(&party).unwrap().try_into().unwrap();
    let registered = {
        let domains = r.domains.lock().unwrap();
        let id = domains.resolve(Some("west")).unwrap();
        domains
            .node(&id)
            .unwrap()
            .party_status(&PartyId(bytes))
            .registered
    };
    assert!(registered);
    // What is not a registration is refused, and an unknown party has none to export.
    let (status, _) = r
        .json(
            "POST",
            "/v1/registrations?domain=west",
            Some(json!({"registration": "00ff"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = r
        .json(
            "GET",
            &format!("/v1/parties/{}/registration", "33".repeat(32)),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// One party on both of two linked domains, with an `Iou` of its own on `east`.
async fn ready_to_move(r: &Rig, west: &Arc<Mutex<Sequencer>>) -> (String, String) {
    let (_, made) = r
        .json(
            "POST",
            "/v1/parties?domain=east",
            Some(json!({"label": "A"})),
        )
        .await;
    let party = made["party_id"].as_str().unwrap().to_string();
    let (_, exported) = r
        .json("GET", &format!("/v1/parties/{party}/registration"), None)
        .await;
    r.json(
        "POST",
        "/v1/registrations?domain=west",
        Some(json!({"registration": exported["registration"]})),
    )
    .await;
    settle_both(r, west);
    for domain in ["east", "west"] {
        let (status, v) = r
            .json(
                "POST",
                &format!("/v1/parties/{party}/lanes?domain={domain}"),
                Some(json!({})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{v}");
    }
    settle_both(r, west);
    for (from, to, nonce) in [("east", "west", 1u8), ("west", "east", 2)] {
        link(r, from, to, Inbound::Any, nonce);
    }
    settle_both(r, west);
    let bytes: [u8; 32] = hexfmt::decode(&party).unwrap().try_into().unwrap();
    let command = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: PartyId(bytes),
            owner: PartyId(bytes),
            amount: 5,
        }
        .to_bytes(),
    };
    let (status, v) = r
        .json(
            "POST",
            "/v1/commands?domain=east",
            Some(json!({"party": party, "command_hex": hexfmt::encode(&to_bytes(&command))})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    settle_both(r, west);
    let (_, contracts) = r.json("GET", "/v1/contracts?domain=east", None).await;
    let contract = contracts[0]["id"].as_str().unwrap().to_string();
    (party, contract)
}

fn link(r: &Rig, from: &str, to: &str, inbound: Inbound, nonce: u8) {
    let mut domains = r.domains.lock().unwrap();
    let own = domains.resolve(Some(from)).unwrap();
    let peer = domains.resolve(Some(to)).unwrap();
    let genesis = domains
        .node(&peer)
        .unwrap()
        .domain_genesis()
        .v1()
        .cloned()
        .unwrap();
    let mut record = new_domain_link(own, genesis, inbound, true, [nonce; 16]);
    for i in 0..2u8 {
        let keys = common_root()
            .keygen(&vec![60 + i; common_root().seed_len()])
            .unwrap();
        approve_domain_link(&mut record, u32::from(i), &keys);
    }
    domains
        .node_mut(&own)
        .unwrap()
        .submit_envelope(&Envelope::DomainLink(record))
        .unwrap();
}

/// Keep ordering both domains and running the orchestrator, as the binary's pollers do.
async fn pump(r: &Rig, west: &Arc<Mutex<Sequencer>>) {
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(5)).await;
        settle_both(r, west);
        r.domains.lock().unwrap().step_reassignments().unwrap();
    }
}

fn move_body(contract: &str, party: &str) -> Value {
    json!({"contract_id": contract, "from": "east", "to": "west", "party": party})
}

#[tokio::test]
async fn reassign_route_answers_the_journal_entry() {
    let (r, west) = two_domains();
    let (party, contract) = ready_to_move(&r, &west).await;
    let body = move_body(&contract, &party);
    let ((status, entry), ()) =
        tokio::join!(r.json("POST", "/v1/reassign", Some(body)), pump(&r, &west));
    assert_eq!(status, StatusCode::OK, "{entry}");
    assert_eq!(entry["contract_id"], json!(contract));
    assert_eq!(entry["from"], "east");
    assert_eq!(entry["to"], "west");
    assert_eq!(entry["party"], json!(party));
    assert_ne!(entry["state"], "Started");
    assert_eq!(entry["states"][0], "Started");
    assert_eq!(entry["reassignment_id"].as_str().unwrap().len(), 64);
    // Not on the source any more, so it cannot be moved from there again.
    let (status, v) = r
        .json("POST", "/v1/reassign", Some(move_body(&contract, &party)))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{v}");
}

#[tokio::test]
async fn reassign_route_answers_started_after_wait_ms() {
    let mut config = Config::default();
    config.reassign.wait_ms = 30;
    let (r, west) = two_domains_with(config);
    let (party, contract) = ready_to_move(&r, &west).await;
    // Nothing is ordered while the request waits.
    let (status, entry) = r
        .json("POST", "/v1/reassign", Some(move_body(&contract, &party)))
        .await;
    assert_eq!(status, StatusCode::OK, "{entry}");
    assert_eq!(entry["state"], "Started");
    assert_eq!(entry["reassignment_id"], Value::Null);
    pump(&r, &west).await;
    let (_, v) = r.json("GET", "/v1/reassignments?domain=west", None).await;
    assert_eq!(v["journal"][0]["state"], "Assigned", "{v}");
}

#[tokio::test]
async fn reclaim_route_reclaims_a_refused_reassignment() {
    let (r, west) = two_domains();
    let (party, contract) = ready_to_move(&r, &west).await;
    link(&r, "west", "east", Inbound::PqOnly, 3);
    settle_both(&r, &west);
    let body = move_body(&contract, &party);
    let (_, ()) = tokio::join!(r.json("POST", "/v1/reassign", Some(body)), pump(&r, &west));
    let (_, v) = r.json("GET", "/v1/reassignments?domain=east", None).await;
    assert_eq!(v["journal"][0]["state"], "Refused", "{v}");
    assert_eq!(v["journal"][0]["code"], "E_QUANTUM_DAY");
    let id = v["journal"][0]["reassignment_id"].clone();
    let body = json!({"reassignment_id": id, "party": party});
    let ((status, entry), ()) = tokio::join!(
        r.json("POST", "/v1/reclaim", Some(body.clone())),
        pump(&r, &west)
    );
    assert_eq!(status, StatusCode::OK, "{entry}");
    assert_eq!(entry["state"], "Reclaimed");
    let (status, _) = r.json("POST", "/v1/reclaim", Some(body)).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn reassignments_route_lists_outbound_inbound_and_journal() {
    let (r, west) = two_domains();
    let (party, contract) = ready_to_move(&r, &west).await;
    let (_, before) = r.json("GET", "/v1/reassignments?domain=east", None).await;
    assert_eq!(
        before,
        json!({"outbound": [], "inbound": [], "journal": []})
    );
    let body = move_body(&contract, &party);
    let (_, ()) = tokio::join!(r.json("POST", "/v1/reassign", Some(body)), pump(&r, &west));
    let (_, east) = r.json("GET", "/v1/reassignments?domain=east", None).await;
    let (_, westward) = r.json("GET", "/v1/reassignments?domain=west", None).await;
    let id = east["journal"][0]["reassignment_id"].clone();
    assert_eq!(
        east["outbound"],
        json!([{"reassignment_id": id, "contract_id": contract}])
    );
    assert_eq!(east["inbound"], json!([]));
    assert_eq!(
        westward["inbound"],
        json!([{"reassignment_id": id, "decision": "Assigned"}])
    );
    assert_eq!(westward["outbound"], json!([]));
    assert_eq!(westward["journal"], east["journal"]);
    assert_eq!(
        east["journal"][0]["states"],
        json!(["Started", "Unassigned", "Assigned"])
    );
}

#[tokio::test]
async fn health_reports_algorithms_and_retirements() {
    let r = rig();
    let (s, v) = r.json("GET", "/v1/health", None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    // The 0.3 fields are unchanged.
    assert_eq!(v["height"], 0);
    assert!(v["state_digest"].is_string());
    assert_eq!(v["genesis_version"], 1);
    assert_eq!(
        v["algorithms"]["root"],
        json!(["slh-dsa-sha2-128s", "ml-dsa-65"])
    );
    assert_eq!(v["algorithms"]["chain"], json!(["p256", "ed25519"]));
    assert_eq!(v["algorithms"]["static"], json!(["ml-dsa-44"]));
    assert_eq!(v["algorithms"]["ordering"], "ordering-ml-dsa-65");
    assert_eq!(v["algorithms"]["governance"], "governance-ml-dsa-65");
    assert_eq!(v["algorithms"]["seal"], "x25519+ml-kem-768");
    assert_eq!(v["retirements"], json!([]));
    // A retirement the node holds is listed with its time; it is in force only once the
    // node's last record time has reached it.
    r.on_node(|n| {
        n.state_mut_for_test()
            .retirement
            .insert(hw_types::alg::AlgId::P256, u64::MAX);
    });
    let (_, v) = r.json("GET", "/v1/health", None).await;
    assert_eq!(
        v["retirements"],
        json!([{ "alg": "p256", "at": u64::MAX, "retired": false }])
    );
}

#[tokio::test]
async fn health_reports_quantum_day_effective() {
    use hw_types::alg::AlgId;
    let r = rig();
    let (_, v) = r.json("GET", "/v1/health", None).await;
    assert_eq!(v["quantum_day_effective"], false);
    // Retiring one classical algorithm is not a quantum day; retiring both, at a time the
    // node has reached, is.
    r.on_node(|n| {
        n.state_mut_for_test().retirement.insert(AlgId::P256, 0);
    });
    let (_, v) = r.json("GET", "/v1/health", None).await;
    assert_eq!(v["quantum_day_effective"], false);
    r.on_node(|n| {
        n.state_mut_for_test().retirement.insert(AlgId::Ed25519, 0);
    });
    let (_, v) = r.json("GET", "/v1/health", None).await;
    assert_eq!(v["quantum_day_effective"], true);
}

#[tokio::test]
async fn links_report_the_peer_ordering_alg() {
    use hw_ledger::LinkState;
    let r = rig();
    r.on_node(|n| {
        n.state_mut_for_test().links.insert(
            hw_types::ids::DomainId([9; 32]),
            LinkState {
                ordering_pk: vec![1],
                ordering_alg: hw_types::alg::AlgId::OrderingMlDsa87,
                inbound: hw_types::records::Inbound::Any,
                active: true,
                used_nonces: Default::default(),
            },
        );
    });
    let (s, v) = r.json("GET", "/v1/links", None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v[0]["ordering_alg"], "ordering-ml-dsa-87");
}

#[tokio::test]
async fn create_party_takes_an_optional_root_alg() {
    // The default is `algs.root` (ml-dsa-65 in this rig); `root_alg` is a name resolved in
    // the root role, and a name that is no root algorithm is a 400.
    let r = rig();
    let (s, v) = r
        .json(
            "POST",
            "/v1/parties",
            Some(json!({"label": "A", "root_alg": "slh-dsa-sha2-128s"})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    r.settle();
    let party = hw_types::ids::PartyId::from_hex(v["party_id"].as_str().unwrap()).unwrap();
    let alg = r.on_node(|n| n.state().parties[&party].root_alg);
    assert_eq!(alg, hw_types::alg::AlgId::SlhDsaSha2_128s.to_u8());
    for bad in ["p256", "ml-dsa-44", "nope"] {
        let (s, _) = r
            .json(
                "POST",
                "/v1/parties",
                Some(json!({"label": "B", "root_alg": bad})),
            )
            .await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (s, v) = r
        .json("POST", "/v1/parties", Some(json!({"label": "C"})))
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    r.settle();
    let party = hw_types::ids::PartyId::from_hex(v["party_id"].as_str().unwrap()).unwrap();
    let alg = r.on_node(|n| n.state().parties[&party].root_alg);
    assert_eq!(alg, hw_types::alg::AlgId::MlDsa65.to_u8());
}

#[tokio::test]
async fn bench_e2e_direct_ecdsa_names_a_classical_static_lane() {
    // Found by evidence.sh: the e2e mode `direct-ecdsa` asks for a `Static` lane with a
    // classical row, which the name lookup of 0.4 refused with a 400. Whether the domain
    // accepts it is the ledger's decision.
    let mut config = Config::default();
    config.bench.allow_classical_static = true;
    let r = rig_with(config, false);
    let (s, v) = r
        .json("POST", "/v1/parties", Some(json!({"label": "A"})))
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let party = v["party_id"].as_str().unwrap().to_string();
    let uri = format!("/v1/parties/{party}/lanes");
    let (s, v) = r
        .json(
            "POST",
            &uri,
            Some(json!({"kind": "static", "alg": "p256", "count": 1})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    // A name that is no row of any lane role is still a 400.
    let (s, _) = r
        .json(
            "POST",
            &uri,
            Some(json!({"kind": "static", "alg": "ml-dsa-65-root", "count": 1})),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}
