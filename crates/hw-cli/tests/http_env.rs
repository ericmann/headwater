// SPDX-License-Identifier: Apache-2.0

//! The network environment against real HTTP servers started in this process, and
//! checks on the compose file.

use hw_cli::demo::env::{DemoEnv, Who};
use hw_cli::demo::http_env::HttpEnv;
use hw_cli::demo::{run_scenarios_in, s01};
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::random::os_random;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{ApiState, HttpLink, Participant, SequencerLink};
use hw_sequencer::http::{AppState, router as sequencer_router};
use hw_sequencer::log::BatchLog;
use hw_sequencer::{Sequencer, SystemClock, make_genesis};
use hw_types::config::Config;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

struct Stack {
    config: Config,
    sequencer_url: String,
    participant_urls: [String; 3],
    stop: Arc<AtomicBool>,
    _dir: tempfile::TempDir,
}

impl Drop for Stack {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

async fn serve(router: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    format!("http://{addr}")
}

async fn start_stack() -> Stack {
    let mut config = Config::default();
    config.algs.root = "ml-dsa-65".into();
    let dir = tempfile::tempdir().unwrap();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], 1);
    let seq = Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        Arc::new(SystemClock),
    );
    let log = BatchLog::open(&dir.path().join("batches.log")).unwrap();
    let app = AppState::new(seq, log, false);
    let sequencer_url = serve(sequencer_router(app.clone())).await;

    let period = Duration::from_millis(config.batch.interval_ms);
    let stop = Arc::new(AtomicBool::new(false));
    let ticker_stop = stop.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(period);
        while !ticker_stop.load(Ordering::SeqCst) {
            interval.tick().await;
            let app = app.clone();
            let _ = tokio::task::spawn_blocking(move || app.tick()).await;
        }
    });

    let mut urls = Vec::new();
    for _ in 0..3 {
        let (url, cfg, stop) = (sequencer_url.clone(), config.clone(), stop.clone());
        let node = tokio::task::spawn_blocking(move || {
            Participant::new(
                Box::new(HttpLink::new(&url, Duration::from_secs(10))),
                cfg,
                None,
                Arc::new(SystemClock),
                Box::new(|b: &mut [u8]| os_random(b)),
            )
            .unwrap()
        })
        .await
        .unwrap();
        let state = ApiState::single(node, false);
        // The poller long-polls on its own link, outside the lock.
        let poller = state.domains.clone();
        let poll_url = sequencer_url.clone();
        let poll_stop = stop.clone();
        std::thread::spawn(move || {
            let mut link = HttpLink::new(&poll_url, Duration::from_secs(10));
            let id = poller.lock().unwrap().resolve(None).unwrap();
            while !poll_stop.load(Ordering::SeqCst) {
                let from = poller.lock().unwrap().node(&id).unwrap().height() + 1;
                if let Ok(batches) = link.batches(from, 100) {
                    let mut domains = poller.lock().unwrap();
                    let n = domains.node_mut(&id).unwrap();
                    let _ = n.apply_batches(batches);
                    n.pump_resubmissions();
                }
            }
        });
        urls.push(serve(hw_participant::router(state)).await);
    }
    let participant_urls = <[String; 3]>::try_from(urls).unwrap();
    Stack {
        config,
        sequencer_url,
        participant_urls,
        stop,
        _dir: dir,
    }
}

impl Stack {
    fn env(&self) -> HttpEnv {
        HttpEnv::new(
            self.config.clone(),
            self.participant_urls.clone(),
            self.sequencer_url.clone(),
            None,
        )
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_env_runs_s1_against_local_axum_servers() {
    let stack = start_stack().await;
    let summary = tokio::task::spawn_blocking(move || {
        let make_stack = &stack;
        run_scenarios_in(&[s01::scenario()], None, &mut |_| {
            Ok(Box::new(make_stack.env()))
        })
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!(summary.run, 1);
    assert!(summary.all_passed(), "{summary:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn settle_waits_for_all_participants() {
    let stack = start_stack().await;
    tokio::task::spawn_blocking(move || {
        let mut env = stack.env();
        env.participant(Who::A).create_party("A").unwrap();
        env.participant(Who::B).create_party("B").unwrap();
        env.settle();
        let sequencer_height = env.batches(1).last().map_or(0, |b| b.header.height);
        assert!(sequencer_height >= 1);
        for who in [Who::A, Who::B, Who::C] {
            let h = env.participant(who).health().unwrap();
            assert_eq!(h.height, sequencer_height, "{who:?}");
        }
        // Same state everywhere once settled.
        let digests: Vec<_> = [Who::A, Who::B, Who::C]
            .into_iter()
            .map(|w| env.participant(w).health().unwrap().state_digest)
            .collect();
        assert!(digests.windows(2).all(|p| p[0] == p[1]));
        drop(stack);
    })
    .await
    .unwrap();
}

fn compose_text() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/compose.yaml");
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn compose_file_forwards_every_config_key() {
    let text = compose_text();
    for key in Config::KEYS {
        let name = Config::env_name(key);
        assert!(text.contains(&name), "compose.yaml does not forward {name}");
    }
    for name in ["HW_DEBUG_DROP", "HW_DEBUG_QUEUE"] {
        assert!(text.contains(name), "compose.yaml does not forward {name}");
    }
}

#[test]
fn compose_file_contains_no_literal_tunable() {
    for (n, line) in compose_text().lines().enumerate() {
        let mut rest = line;
        while let Some(at) = rest.find("HW_") {
            let tail = &rest[at..];
            let name_len = tail
                .find(|c: char| !(c.is_ascii_uppercase() || c == '_'))
                .unwrap_or(tail.len());
            let after = tail[name_len..].trim_start_matches(':').trim_start();
            let after = if tail[name_len..].starts_with(':') {
                after
            } else {
                ""
            };
            let after = after.trim_start_matches(['"', '\'']);
            assert!(
                !after.starts_with(|c: char| c.is_ascii_digit()),
                "line {} writes a number for {}: {line}",
                n + 1,
                &tail[..name_len]
            );
            rest = &tail[name_len..];
        }
    }
}

#[test]
fn http_adversary_observe_window_follows_config() {
    use hw_cli::demo::adversary_api::{http_timeout, observe_pause, observe_retries};
    let mut a = Config::default();
    a.batch.interval_ms = 50;
    a.demo.max_scenario_secs = 60;
    let mut b = a.clone();
    b.batch.interval_ms = 200;
    b.demo.max_scenario_secs = 30;
    assert_eq!(observe_pause(&a), Duration::from_millis(50));
    assert_eq!(observe_pause(&b), Duration::from_millis(200));
    assert_eq!(http_timeout(&a), Duration::from_secs(60));
    assert_eq!(http_timeout(&b), Duration::from_secs(30));
    assert_eq!(observe_retries(&a), 1200);
    assert_eq!(observe_retries(&b), 150);
}

async fn flaky_adversary(
    not_observed_calls: usize,
) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
    use axum::Json;
    use axum::http::StatusCode;
    use axum::routing::post;
    use std::sync::atomic::AtomicUsize;
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let router = axum::Router::new().route(
        "/v1/forge/delegation",
        post(move || {
            let n = seen.fetch_add(1, Ordering::SeqCst);
            async move {
                if n < not_observed_calls {
                    (
                        StatusCode::NOT_FOUND,
                        Json(serde_json::json!({"error": "not observed"})),
                    )
                } else {
                    (
                        StatusCode::OK,
                        Json(serde_json::json!({"envelope_hex": "00"})),
                    )
                }
            }
        }),
    );
    (serve(router).await, calls)
}

#[tokio::test(flavor = "multi_thread")]
async fn http_adversary_retries_404_within_its_config_window() {
    use hw_cli::demo::adversary_api::{AdversaryApi, HttpAdversary, observe_retries};
    use hw_types::ids::PartyId;
    const K: usize = 3;

    // Case 1: the window is wide enough; the call succeeds after K misses, pausing
    // one batch interval between them.
    let mut config = Config::default();
    config.batch.interval_ms = 40;
    config.demo.max_scenario_secs = 1;
    assert!(observe_retries(&config) >= K as u64);
    let (url, calls) = flaky_adversary(K).await;
    let cfg = config.clone();
    let (result, elapsed) = tokio::task::spawn_blocking(move || {
        let mut adv = HttpAdversary::new(&url, &cfg);
        let start = std::time::Instant::now();
        let r = adv.forge_delegation(&[1], PartyId([2; 32]), None);
        (r, start.elapsed())
    })
    .await
    .unwrap();
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(calls.load(Ordering::SeqCst), K + 1);
    assert!(
        elapsed >= Duration::from_millis(K as u64 * 40),
        "{elapsed:?}"
    );

    // Case 2: the window is too narrow; the call gives up after the derived retries.
    let mut narrow = Config::default();
    narrow.batch.interval_ms = 500;
    narrow.demo.max_scenario_secs = 1;
    assert!(observe_retries(&narrow) < K as u64);
    let (url, calls) = flaky_adversary(K).await;
    let cfg = narrow.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mut adv = HttpAdversary::new(&url, &cfg);
        adv.forge_delegation(&[1], PartyId([2; 32]), None)
    })
    .await
    .unwrap();
    assert!(result.is_err());
    assert_eq!(
        calls.load(Ordering::SeqCst) as u64,
        observe_retries(&narrow) + 1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn http_adversary_last_attempt_returns_the_404_text() {
    use hw_cli::demo::adversary_api::{
        AdversaryApi, HttpAdversary, observe_pause, observe_retries,
    };
    use hw_types::ids::PartyId;

    let mut config = Config::default();
    config.batch.interval_ms = 500;
    config.demo.max_scenario_secs = 1;
    let retries = observe_retries(&config);
    let pause = observe_pause(&config);
    assert!(retries >= 1);
    // The stub never stops answering 404.
    let (url, calls) = flaky_adversary(usize::MAX).await;
    let (result, elapsed) = tokio::task::spawn_blocking(move || {
        let mut adv = HttpAdversary::new(&url, &config);
        let start = std::time::Instant::now();
        let r = adv.forge_delegation(&[1], PartyId([2; 32]), None);
        (r, start.elapsed())
    })
    .await
    .unwrap();
    let err = result.unwrap_err();
    assert!(err.contains("status 404"), "{err}");
    assert_eq!(calls.load(Ordering::SeqCst) as u64, retries + 1);
    assert!(
        elapsed < pause * (retries as u32 + 1),
        "{elapsed:?} for {retries} pauses of {pause:?}"
    );
}

#[test]
fn timeout_formula_appears_once_in_the_source_tree() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut count = 0;
    let mut stack = vec![];
    for entry in std::fs::read_dir(&crates).unwrap() {
        let src = entry.unwrap().path().join("src");
        if src.is_dir() {
            stack.push(src);
        }
    }
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                count += text
                    .lines()
                    .filter(|l| l.contains("max_scenario_secs.max(1)"))
                    .count();
            }
        }
    }
    assert_eq!(count, 1);
}
