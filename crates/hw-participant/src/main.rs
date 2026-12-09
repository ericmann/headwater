// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The participant service: HTTP control API, a background poller that verifies
//! and replays every batch, and the keystore.

use hw_crypto::random::os_random;
use hw_participant::{
    ApiState, DebugHooks, Domains, HttpLink, SequencerLink, parse_domains, parse_reassign_pause,
    router,
};
use hw_sequencer::SystemClock;
use hw_sequencer::boot::{data_dir, load_config};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::signal::unix::{SignalKind, signal};

/// The exit status of a participant paused by `HW_DEBUG_REASSIGN_PAUSE`: a temporary
/// failure, which a restart policy of `on-failure` answers with a restart.
const PAUSED_STATUS: i32 = 75;

/// Where the participant API listens unless `HW_LISTEN` says otherwise.
const DEFAULT_LISTEN: &str = "0.0.0.0:7100";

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

fn listen_addr() -> String {
    std::env::var("HW_LISTEN")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_LISTEN.to_string())
}

async fn run() -> Result<(), String> {
    let config = load_config()?;
    let retry = Duration::from_millis(config.batch.interval_ms.max(1).saturating_mul(4));
    // One long poll lasts as long as a submission may wait to be sequenced.
    let poll_ms = config.submit.max_sequencing_ms.max(1);
    let specs = parse_domains(&config.participant.domains, &HttpLink::url_from_env())?;
    let timeout = Duration::from_millis(poll_ms.saturating_mul(4));

    // Wait for every sequencer, then fetch each genesis and build the nodes.
    let hooks_spec = std::env::var("HW_DEBUG_DROP")
        .ok()
        .filter(|v| !v.is_empty());
    let hooks = DebugHooks::parse(hooks_spec.as_deref())?;
    let debug_held = hooks_spec.is_some();
    let mut domains = loop {
        let built = Domains::open(
            &specs,
            &config,
            Some(data_dir()),
            Arc::new(SystemClock),
            |spec| Box::new(HttpLink::new(&spec.url, timeout)),
            || Box::new(|buf: &mut [u8]| os_random(buf)),
        );
        match built {
            Ok(d) => break d,
            Err(e) => {
                eprintln!("hw-participant: waiting for the sequencer: {e}");
                tokio::time::sleep(retry).await;
            }
        }
    };
    // Which sequencer each domain came from, for its poller.
    let mut urls = Vec::new();
    for spec in &specs {
        let name = (!spec.label.is_empty()).then_some(spec.label.as_str());
        let id = domains.resolve(name)?;
        if let Some(node) = domains.node_mut(&id) {
            node.set_debug_hooks(hooks.clone());
        }
        urls.push((id, spec.url.clone()));
    }
    let pause = std::env::var("HW_DEBUG_REASSIGN_PAUSE").ok();
    if parse_reassign_pause(pause.as_deref())? {
        domains.set_reassign_pause(Box::new(|| {
            println!("hw-participant: paused by HW_DEBUG_REASSIGN_PAUSE after the unassign");
            std::process::exit(PAUSED_STATUS);
        }));
    }
    // Catch up, which replaces the lanes a restart stopped, then pick up what the
    // journal left unfinished.
    for id in domains.ids() {
        if let Some(node) = domains.node_mut(&id)
            && let Err(e) = node.sync(0)
        {
            eprintln!("hw-participant: {e}");
        }
    }
    if let Err(e) = domains.resume_reassignments() {
        eprintln!("hw-participant: reassignment: {e}");
    }
    let domains = Arc::new(Mutex::new(domains));

    // One poller per domain: it long-polls on its own link, outside the lock, then
    // applies.
    for (id, url) in urls {
        let shared = domains.clone();
        std::thread::spawn(move || {
            let mut link = HttpLink::new(&url, timeout);
            loop {
                let from = match shared.lock() {
                    Ok(d) => match d.node(&id) {
                        Some(n) => n.height() + 1,
                        None => return,
                    },
                    Err(_) => return,
                };
                match link.batches(from, poll_ms) {
                    Ok(batches) => {
                        let Ok(mut d) = shared.lock() else { return };
                        let Some(n) = d.node_mut(&id) else { return };
                        if let Err(e) = n.apply_batches(batches) {
                            eprintln!("hw-participant: {e}");
                            if matches!(
                                e,
                                hw_participant::NodeError::Halted(_)
                                    | hw_participant::NodeError::Divergence(_)
                            ) {
                                return;
                            }
                        }
                        // Failed commands may now have capacity somewhere.
                        n.pump_resubmissions();
                        if let Err(e) = d.step_reassignments() {
                            eprintln!("hw-participant: reassignment: {e}");
                        }
                    }
                    Err(e) => {
                        eprintln!("hw-participant: batch feed: {e}");
                        std::thread::sleep(retry);
                    }
                }
            }
        });
    }

    let app = router(ApiState {
        domains,
        debug_held,
    });
    let listener = tokio::net::TcpListener::bind(listen_addr())
        .await
        .map_err(|e| format!("bind: {e}"))?;
    let local = listener.local_addr().map_err(|e| e.to_string())?;
    println!("hw-participant listening on {local}");
    tokio::select! {
        served = axum::serve(listener, app) => served.map_err(|e| e.to_string()),
        () = shutdown_signal() => Ok(()),
    }
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("hw-participant: {e}");
        std::process::exit(1);
    }
}
