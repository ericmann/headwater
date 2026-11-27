// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The ordering service: HTTP intake, a fixed-period batching ticker, an
//! append-only batch log.

use hw_crypto::random::os_random;
use hw_sequencer::SystemClock;
use hw_sequencer::boot::{
    data_dir, governance_dir, listen_addr, load_config, open_or_init, read_governance_dir,
};
use hw_sequencer::http::{AppState, router};
use hw_sequencer::log::BatchLog;
use std::sync::Arc;
use std::time::Duration;
use tokio::signal::unix::{SignalKind, signal};

async fn shutdown_signal() {
    let (Ok(mut term), Ok(mut int)) = (
        signal(SignalKind::terminate()),
        signal(SignalKind::interrupt()),
    ) else {
        // No signal handlers: wait forever and let the OS default apply.
        std::future::pending::<()>().await;
        return;
    };
    tokio::select! {
        _ = term.recv() => {}
        _ = int.recv() => {}
    }
}

async fn run() -> Result<(), String> {
    let config = load_config()?;
    let dir = data_dir();
    let governance = read_governance_dir(&governance_dir());
    let seq = open_or_init(
        &dir,
        &config,
        Arc::new(SystemClock),
        &mut |buf: &mut [u8]| os_random(buf),
        governance,
    )?;
    let log = BatchLog::open(&dir.join("batches.log"))?;
    let debug_queue = std::env::var("HW_DEBUG_QUEUE").is_ok_and(|v| v == "1");
    let app = AppState::new(seq, log, debug_queue);

    let listener = tokio::net::TcpListener::bind(listen_addr())
        .await
        .map_err(|e| format!("bind: {e}"))?;
    let local = listener.local_addr().map_err(|e| e.to_string())?;
    println!("hw-sequencer listening on {local}");

    let ticker = app.clone();
    let period = Duration::from_millis(config.batch.interval_ms.max(1));
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(period);
        loop {
            interval.tick().await;
            let state = ticker.clone();
            match tokio::task::spawn_blocking(move || state.tick()).await {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => {
                    eprintln!("hw-sequencer: batch log failed: {e}");
                    std::process::exit(1);
                }
                Err(e) => {
                    eprintln!("hw-sequencer: ticker failed: {e}");
                    std::process::exit(1);
                }
            }
        }
    });

    tokio::select! {
        served = axum::serve(listener, router(app)) => served.map_err(|e| e.to_string()),
        () = shutdown_signal() => Ok(()),
    }
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("hw-sequencer: {e}");
        std::process::exit(1);
    }
}
