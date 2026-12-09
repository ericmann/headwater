// SPDX-License-Identifier: Apache-2.0

//! The network environment over HTTP, against servers on loopback.

mod cli_network;

use cli_network::{LABELS, network, serve};
use hw_cli::demo::env::Who;
use hw_cli::demo::net_env::{Domain, NetEnv, establish_links};
use hw_cli::demo::net_http_env::NetHttpEnv;
use hw_types::config::Config;
use hw_types::reject::Outcome;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

fn urls(url: &str) -> [String; 3] {
    [url.to_string(), url.to_string(), url.to_string()]
}

fn map(sequencers: &[String]) -> String {
    LABELS
        .iter()
        .zip(sequencers)
        .map(|(l, u)| format!("{l}={u}"))
        .collect::<Vec<_>>()
        .join(",")
}

#[tokio::test(flavor = "multi_thread")]
async fn settles_when_every_participant_reaches_every_followed_head() {
    // Three sequencers at height 3, and a participant that catches up one batch per
    // question.
    let mut sequencers = Vec::new();
    for _ in 0..3 {
        let app = axum::Router::new().route(
            "/v1/health",
            axum::routing::get(|| async { json!({ "height": 3 }).to_string() }),
        );
        sequencers.push(serve(app).await);
    }
    let asked = Arc::new(AtomicU64::new(0));
    let count = asked.clone();
    let participant = axum::Router::new().route(
        "/v1/domains",
        axum::routing::get(move || {
            let height = count.fetch_add(1, Ordering::SeqCst).min(3);
            async move {
                let domain = json!({
                    "label": "main",
                    "domain_id": "11".repeat(32),
                    "height": height,
                    "state_digest": "22".repeat(32),
                });
                json!([domain]).to_string()
            }
        }),
    );
    let participant = serve(participant).await;
    let mut config = Config::default();
    config.batch.interval_ms = 5;
    let mut env = NetHttpEnv::new(
        config,
        urls(&participant),
        &map(&sequencers),
        PathBuf::from("."),
        None,
    )
    .unwrap();
    tokio::task::spawn_blocking(move || env.settle())
        .await
        .unwrap();
    // It went on asking until the participant was at the head, and then some.
    assert!(asked.load(Ordering::SeqCst) >= 6);
}

#[test]
fn reads_the_network_map() {
    let sequencers = [
        "http://127.0.0.1:1",
        "http://127.0.0.1:2",
        "http://127.0.0.1:3",
    ]
    .map(String::from);
    let env = NetHttpEnv::new(
        Config::default(),
        urls("http://127.0.0.1:4"),
        &map(&sequencers),
        PathBuf::from("."),
        None,
    )
    .unwrap();
    for (domain, url) in Domain::ALL.iter().zip(&sequencers) {
        assert_eq!(env.url(*domain), url);
    }
    let short = NetHttpEnv::new(
        Config::default(),
        urls("http://127.0.0.1:4"),
        "coop=http://127.0.0.1:1,bank=http://127.0.0.1:2",
        PathBuf::from("."),
        None,
    );
    assert!(short.err().is_some_and(|e| e.contains("main")));
    assert_eq!(
        hw_cli::envnames::DEFAULT_NETWORK
            .split(',')
            .map(|p| p.split('=').next().unwrap())
            .collect::<Vec<_>>(),
        LABELS
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn signs_links_with_the_domain_governance_directory() {
    let n = network().await;
    // No participant here: `settle` only needs the sequencers to have ordered, so one
    // that reports every head stands in for all three.
    let heads = n.seqs.clone();
    let stand_in = axum::Router::new().route(
        "/v1/domains",
        axum::routing::get(move || {
            let list: Vec<_> = LABELS
                .iter()
                .zip(&heads)
                .map(|(label, seq)| {
                    json!({
                        "label": label,
                        "domain_id": "11".repeat(32),
                        "height": seq.lock().unwrap().height(),
                        "state_digest": "22".repeat(32),
                    })
                })
                .collect();
            async move { json!(list).to_string() }
        }),
    );
    let participant = serve(stand_in).await;
    let mut config = n.config.clone();
    config.batch.interval_ms = 20;
    let mut env = NetHttpEnv::new(
        config,
        urls(&participant),
        &n.map(),
        n.dir.path().to_path_buf(),
        None,
    )
    .unwrap();
    let genesis = [n.genesis(0), n.genesis(1), n.genesis(2)];
    tokio::task::spawn_blocking(move || {
        for (domain, genesis) in Domain::ALL.iter().zip(&genesis) {
            let pks: Vec<Vec<u8>> = env
                .governance_keys(*domain)
                .into_iter()
                .map(|k| k.pk)
                .collect();
            assert_eq!(pks, genesis.governance, "{}", domain.label());
        }
        // The ledger accepts them: each was signed by its own domain's members.
        establish_links(&mut env).unwrap();
        let _ = env.participant(Who::A);
    })
    .await
    .unwrap();
    for (d, peers) in [(0usize, 1usize), (1, 1), (2, 2)] {
        let links = n.links(d);
        assert_eq!(links.len(), peers);
        assert!(links.iter().all(|(_, o)| *o == Outcome::Accepted));
    }
}
