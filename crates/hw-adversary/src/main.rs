// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The adversary service: a network tap, the control API, and a background follower
//! of the sequencer's batch feed. Keys come only from the escrow file.

use hw_adversary::{ApiState, EscrowReader, HttpUpstream, Observed, Tap, router};
use hw_sequencer::boot::load_config;
use hw_types::batch::decode_batches;
use hw_types::canon::from_bytes;
use hw_types::genesis::Genesis;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::signal::unix::{SignalKind, signal};

const DEFAULT_LISTEN: &str = "0.0.0.0:7200";
const DEFAULT_TAP_LISTEN: &str = "0.0.0.0:7001";
const DEFAULT_SEQUENCER_URL: &str = "http://sequencer:7000";
const DEFAULT_ESCROW_PATH: &str = "/escrow/escrow.jsonl";
/// How long one poll of the batch feed waits for a new batch.
const FEED_WAIT_MS: u64 = 1_000;
/// How long the feed poll may take before it is abandoned.
const FEED_TIMEOUT: Duration = Duration::from_secs(10);

fn var_or(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

async fn shutdown_signal() {
    let (Ok(mut term), Ok(mut int)) = (
        signal(SignalKind::terminate()),
        signal(SignalKind::interrupt()),
    ) else {
        std::future::pending::<()>().await;
        return;
    };
    tokio::select! {
        _ = term.recv() => {}
        _ = int.recv() => {}
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(FEED_TIMEOUT))
        .http_status_as_error(false)
        .build()
        .into()
}

/// The sequencer's genesis, retried until it answers.
fn fetch_genesis(base: &str) -> Genesis {
    let agent = agent();
    loop {
        let fetched = agent
            .get(format!("{base}/v1/genesis"))
            .call()
            .ok()
            .and_then(|mut r| {
                r.body_mut()
                    .with_config()
                    .limit(u64::MAX)
                    .read_to_vec()
                    .ok()
            })
            .and_then(|b| from_bytes::<Genesis>(&b, u32::MAX).ok());
        match fetched {
            Some(g) => return g,
            None => std::thread::sleep(Duration::from_millis(500)),
        }
    }
}

/// Follow the batch feed, noting every revealed key as it is published.
fn follow(base: String, observed: Arc<Mutex<Observed>>, height: Arc<AtomicU64>) {
    let agent = agent();
    let mut next = 1u64;
    loop {
        let url = format!("{base}/v1/batches?from={next}&wait_ms={FEED_WAIT_MS}");
        let body = agent.get(&url).call().ok().and_then(|mut r| {
            r.body_mut()
                .with_config()
                .limit(u64::MAX)
                .read_to_vec()
                .ok()
        });
        let Some(batches) = body.and_then(|b| decode_batches(&b, u32::MAX).ok()) else {
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        for batch in batches {
            if batch.header.height < next {
                continue;
            }
            if let Ok(mut o) = observed.lock() {
                o.observe_batch(&batch);
            }
            next = batch.header.height + 1;
            height.store(batch.header.height, Ordering::SeqCst);
        }
    }
}

async fn run() -> Result<(), String> {
    let config = load_config()?;
    let sequencer = var_or("HW_SEQUENCER_URL", DEFAULT_SEQUENCER_URL);
    let escrow_path = var_or("HW_ESCROW_PATH", DEFAULT_ESCROW_PATH);
    let observed = Arc::new(Mutex::new(Observed::new()));
    let height = Arc::new(AtomicU64::new(0));

    let genesis_url = sequencer.clone();
    let genesis = tokio::task::spawn_blocking(move || fetch_genesis(&genesis_url))
        .await
        .map_err(|e| e.to_string())?;
    let domain = hw_ledger::hashes::domain_id(&genesis);

    let (feed_url, feed_observed, feed_height) =
        (sequencer.clone(), observed.clone(), height.clone());
    std::thread::spawn(move || follow(feed_url, feed_observed, feed_height));

    let state = ApiState {
        config,
        escrow: EscrowReader::from_file(escrow_path),
        observed: observed.clone(),
        upstream: Arc::new(HttpUpstream::new(&sequencer)),
        domain,
        sleeper: Arc::new(|ms| std::thread::sleep(Duration::from_millis(ms))),
        height,
    };
    let tap = Tap::new(&sequencer, observed);

    let api_listener = tokio::net::TcpListener::bind(var_or("HW_LISTEN", DEFAULT_LISTEN))
        .await
        .map_err(|e| format!("bind: {e}"))?;
    let tap_listener =
        tokio::net::TcpListener::bind(var_or("HW_ADVERSARY_TAP_LISTEN", DEFAULT_TAP_LISTEN))
            .await
            .map_err(|e| format!("bind tap: {e}"))?;
    println!(
        "hw-adversary listening on {} (tap {})",
        api_listener.local_addr().map_err(|e| e.to_string())?,
        tap_listener.local_addr().map_err(|e| e.to_string())?
    );
    tokio::select! {
        r = axum::serve(api_listener, router(state)) => r.map_err(|e| e.to_string()),
        r = axum::serve(tap_listener, tap.router()) => r.map_err(|e| e.to_string()),
        () = shutdown_signal() => Ok(()),
    }
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("hw-adversary: {e}");
        std::process::exit(1);
    }
}
