// SPDX-License-Identifier: Apache-2.0

use axum::Router;
use axum::body::{Body, to_bytes as body_bytes};
use axum::http::{Request, StatusCode, header};
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::Attestor;
use hw_ledger::build::new_registration;
use hw_sequencer::http::{AppState, router};
use hw_sequencer::log::BatchLog;
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::batch::decode_batches;
use hw_types::canon::{Reader, from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::records::Envelope;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

struct Rig {
    app: AppState,
    router: Router,
    seal_keys: hw_crypto::traits::SealKeyPair,
    _dir: tempfile::TempDir,
}

fn rig(debug: bool) -> Rig {
    let config = Config::default();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], 1);
    let seq = Sequencer::new(
        genesis,
        config,
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys.clone(),
        Arc::new(TestClock::new(1_000)),
    );
    let dir = tempfile::tempdir().unwrap();
    let log = BatchLog::open(&dir.path().join("batches.log")).unwrap();
    let app = AppState::new(seq, log, debug);
    Rig {
        router: router(app.clone()),
        app,
        seal_keys,
        _dir: dir,
    }
}

fn reg(n: u8) -> Envelope {
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let keys = scheme.keygen(&vec![n; scheme.seed_len()]).unwrap();
    Envelope::PartyRegistration(new_registration(scheme, &keys, "p"))
}

async fn call(router: &Router, req: Request<Body>) -> (StatusCode, Vec<u8>) {
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let body = body_bytes(resp.into_body(), usize::MAX).await.unwrap();
    (status, body.to_vec())
}

fn get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

fn post(uri: &str, content_type: &str, body: Vec<u8>) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body))
        .unwrap()
}

#[tokio::test]
async fn genesis_is_served_as_canonical_bytes() {
    let r = rig(false);
    let resp = r.router.clone().oneshot(get("/v1/genesis")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/octet-stream"
    );
    let bytes = body_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let g: Genesis = from_bytes(&bytes, u32::MAX).unwrap();
    assert_eq!(&g, r.app.seq.lock().unwrap().domain_genesis().v1().unwrap());
}

#[tokio::test]
async fn submit_returns_202_and_receipt() {
    let r = rig(false);
    let (s1, b1) = call(
        &r.router,
        post("/v1/submit", "application/octet-stream", to_bytes(&reg(1))),
    )
    .await;
    let (s2, b2) = call(
        &r.router,
        post("/v1/submit", "application/octet-stream", to_bytes(&reg(2))),
    )
    .await;
    assert_eq!((s1, s2), (StatusCode::ACCEPTED, StatusCode::ACCEPTED));
    assert_eq!(b1.len(), 16);
    assert_eq!(u128::from_be_bytes(b1.try_into().unwrap()), 1);
    assert_eq!(u128::from_be_bytes(b2.try_into().unwrap()), 2);
}

#[tokio::test]
async fn submit_undecodable_returns_400_e_malformed() {
    let r = rig(false);
    let (s, b) = call(
        &r.router,
        post("/v1/submit", "application/octet-stream", vec![1, 2, 3]),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(b, b"E_MALFORMED");
    let (s, b) = call(
        &r.router,
        post("/v1/submit", "application/x-hw-sealed", to_bytes(&reg(1))),
    )
    .await;
    assert_eq!(
        (s, b.as_slice()),
        (StatusCode::BAD_REQUEST, b"E_MALFORMED".as_slice())
    );
}

#[tokio::test]
async fn sealed_submit_is_accepted_with_sealed_content_type() {
    let r = rig(false);
    let k = &r.seal_keys;
    let sealed = seal()
        .seal(
            &k.x25519_pk,
            &k.mlkem_pk,
            &to_bytes(&reg(1)),
            &[3; 32],
            &[4; 32],
            &[5; 12],
        )
        .unwrap();
    let (s, _) = call(
        &r.router,
        post("/v1/submit", "application/x-hw-sealed", to_bytes(&sealed)),
    )
    .await;
    assert_eq!(s, StatusCode::ACCEPTED);
    let batch = r.app.tick().unwrap().unwrap();
    assert_eq!(batch.entries[0].envelope, reg(1));
}

#[tokio::test]
async fn batches_returns_length_prefixed_batches_from_height() {
    let r = rig(false);
    for n in 1..=3 {
        call(
            &r.router,
            post("/v1/submit", "application/octet-stream", to_bytes(&reg(n))),
        )
        .await;
        r.app.tick().unwrap().unwrap();
    }
    let (s, b) = call(&r.router, get("/v1/batches?from=2")).await;
    assert_eq!(s, StatusCode::OK);
    let got = decode_batches(&b, u32::MAX).unwrap();
    assert_eq!(
        got.iter().map(|x| x.header.height).collect::<Vec<_>>(),
        vec![2, 3]
    );
    let (_, all) = call(&r.router, get("/v1/batches?from=1")).await;
    assert_eq!(decode_batches(&all, u32::MAX).unwrap().len(), 3);
    // The log on disk holds the same batches.
    let on_disk = BatchLog::open(&r._dir.path().join("batches.log"))
        .unwrap()
        .read_all()
        .unwrap();
    assert_eq!(on_disk, decode_batches(&all, u32::MAX).unwrap());
}

#[tokio::test]
async fn batches_long_poll_returns_empty_after_wait_ms() {
    let r = rig(false);
    // The poll really waits: it is still pending after 100 ms of a 300 ms wait.
    let early = tokio::time::timeout(
        Duration::from_millis(100),
        call(&r.router, get("/v1/batches?from=1&wait_ms=300")),
    )
    .await;
    assert!(early.is_err());
    // And it ends on its own with an empty body.
    let (s, b) = tokio::time::timeout(
        Duration::from_secs(5),
        call(&r.router, get("/v1/batches?from=1&wait_ms=150")),
    )
    .await
    .unwrap();
    assert_eq!(s, StatusCode::OK);
    assert!(b.is_empty());
    // No wait means no delay.
    let (_, b) = tokio::time::timeout(
        Duration::from_millis(100),
        call(&r.router, get("/v1/batches?from=1")),
    )
    .await
    .unwrap();
    assert!(b.is_empty());
}

#[tokio::test]
async fn batches_long_poll_wakes_on_new_batch() {
    let r = rig(false);
    call(
        &r.router,
        post("/v1/submit", "application/octet-stream", to_bytes(&reg(1))),
    )
    .await;
    let router = r.router.clone();
    let poll =
        tokio::spawn(async move { call(&router, get("/v1/batches?from=1&wait_ms=10000")).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    r.app.tick().unwrap().unwrap();
    // The wait was ten seconds; waking inside five proves the notification.
    let (s, b) = tokio::time::timeout(Duration::from_secs(5), poll)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(s, StatusCode::OK);
    assert_eq!(decode_batches(&b, u32::MAX).unwrap().len(), 1);
}

#[tokio::test]
async fn health_reports_height() {
    let r = rig(false);
    let (s, b) = call(&r.router, get("/v1/health")).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(String::from_utf8(b).unwrap(), "{\"height\":0}");
    call(
        &r.router,
        post("/v1/submit", "application/octet-stream", to_bytes(&reg(1))),
    )
    .await;
    r.app.tick().unwrap().unwrap();
    let (_, b) = call(&r.router, get("/v1/health")).await;
    assert_eq!(String::from_utf8(b).unwrap(), "{\"height\":1}");
}

#[tokio::test]
async fn debug_endpoints_are_404_without_hw_debug_queue() {
    let r = rig(false);
    let (s, _) = call(&r.router, get("/debug/queue")).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = call(
        &r.router,
        post(
            "/debug/insert-front",
            "application/octet-stream",
            to_bytes(&reg(1)),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert!(r.app.seq.lock().unwrap().queue_snapshot().is_empty());
}

#[tokio::test]
async fn debug_queue_and_insert_front_work_when_enabled() {
    let r = rig(true);
    call(
        &r.router,
        post("/v1/submit", "application/octet-stream", to_bytes(&reg(1))),
    )
    .await;
    let (s, _) = call(
        &r.router,
        post(
            "/debug/insert-front",
            "application/octet-stream",
            to_bytes(&reg(2)),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::ACCEPTED);
    let (s, _) = call(
        &r.router,
        post("/debug/insert-front", "application/octet-stream", vec![9]),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, b) = call(&r.router, get("/debug/queue")).await;
    assert_eq!(s, StatusCode::OK);
    let mut rd = Reader::new(&b, u32::MAX);
    let mut got = Vec::new();
    while rd.remaining() > 0 {
        got.push(from_bytes::<Envelope>(rd.bytes().unwrap(), u32::MAX).unwrap());
    }
    assert_eq!(got, vec![reg(2), reg(1)]);
    // The inserted envelope is ordered first.
    let batch = r.app.tick().unwrap().unwrap();
    assert_eq!(batch.entries[0].envelope, reg(2));
}

fn v2_rig() -> (Router, hw_types::genesis::Genesis2) {
    use hw_sequencer::SealKeys;
    use hw_types::alg::Profile;
    let config = Config::with_profile(Profile::Cnsa);
    let (ordering, seal_row) = hw_sequencer::key_rows(&config).unwrap();
    let attestor = hw_crypto::registry::attestor(ordering, &[5; 32]).unwrap();
    let s2 = hw_crypto::registry::seal2(seal_row).unwrap();
    let keys = SealKeys::V2(s2.keygen(&vec![7; s2.seed_len()]).unwrap());
    let genesis =
        hw_sequencer::make_domain_genesis(&config, &attestor.public_key(), &keys, vec![], 1)
            .unwrap();
    let g2 = genesis.v2().unwrap().clone();
    let seq = Sequencer::with_domain(
        genesis,
        config,
        attestor,
        keys,
        Arc::new(TestClock::new(1_000)),
        Arc::new(hw_ledger::Canonical),
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let log = BatchLog::open(&dir.path().join("batches.log")).unwrap();
    // The log directory lives as long as the process; the test is short.
    std::mem::forget(dir);
    let app = AppState::new(seq, log, false);
    (router(app), g2)
}

#[tokio::test]
async fn genesis_route_serves_v1_and_404s_on_v2() {
    let r = rig(false);
    let (status, bytes) = call(&r.router, get("/v1/genesis")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(from_bytes::<Genesis>(&bytes, u32::MAX).is_ok());
    let (router, _) = v2_rig();
    let (status, _) = call(&router, get("/v1/genesis")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn genesis2_route_serves_v2_and_404s_on_v1() {
    let (router, want) = v2_rig();
    let (status, bytes) = call(&router, get("/v1/genesis2")).await;
    assert_eq!(status, StatusCode::OK);
    let got: hw_types::genesis::Genesis2 = from_bytes(&bytes, u32::MAX).unwrap();
    assert_eq!(got, want);
    let r = rig(false);
    let (status, _) = call(&r.router, get("/v1/genesis2")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn content_types_are_matched_exactly() {
    use hw_types::canon::to_bytes as enc;
    let r = rig(false);
    let sealed = {
        let plain = enc(&reg(1));
        let s = seal()
            .seal(
                r.seal_keys.classical_pk(),
                r.seal_keys.kem_pk(),
                &plain,
                &[3; 32],
                &[4; 32],
                &[5; 12],
            )
            .unwrap();
        enc(&s)
    };
    // The exact `Sealed` type opens it; a longer type (a prefix match would accept) is read
    // as a plain envelope, which these bytes are not.
    let (ok, _) = call(
        &r.router,
        post("/v1/submit", "application/x-hw-sealed", sealed.clone()),
    )
    .await;
    assert_eq!(ok, StatusCode::ACCEPTED);
    for other in [
        "application/x-hw-sealed-extra",
        "application/x-hw-sealed; q=1",
    ] {
        let (status, body) = call(&r.router, post("/v1/submit", other, sealed.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{other}");
        assert_eq!(body, b"E_MALFORMED", "{other}");
    }
    // A `Sealed2` type on a version-1 domain is the wrong form.
    let (status, body) = call(
        &r.router,
        post("/v1/submit", "application/x-hw-sealed2", sealed),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body, b"E_ALGORITHM");
}
