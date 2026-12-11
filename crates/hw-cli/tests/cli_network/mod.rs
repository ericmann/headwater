// SPDX-License-Identifier: Apache-2.0

//! `hw` run in this process, and three sequencers on loopback with their governance
//! directories, for the command tests.

#![allow(dead_code)]

use clap::Parser;
use hw_cli::commands::{Cli, run};
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_sequencer::http::{AppState, router as sequencer_router};
use hw_sequencer::log::BatchLog;
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::config::Config;
use hw_types::records::{DomainLink, Envelope, QuantumDay};
use hw_types::reject::Outcome;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const START: u64 = 5_000_000_000;

pub async fn serve(app: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

/// `hw <args>`, off the runtime's threads: the client blocks.
pub async fn hw(args: &[&str]) -> (bool, String) {
    let args: Vec<String> = std::iter::once("hw")
        .chain(args.iter().copied())
        .map(String::from)
        .collect();
    tokio::task::spawn_blocking(move || {
        let cli = Cli::try_parse_from(&args).unwrap_or_else(|e| panic!("{args:?}: {e}"));
        let mut out = Vec::new();
        let result = run(&cli, &mut out);
        let mut text = String::from_utf8(out).unwrap();
        if let Err(e) = &result {
            text.push_str(&e.to_string());
        }
        (result.is_ok(), text)
    })
    .await
    .unwrap()
}

/// Three sequencers on loopback with their governance directories, ordering as they go.
pub struct Network {
    pub config: Config,
    pub urls: Vec<String>,
    pub seqs: Vec<Arc<Mutex<Sequencer>>>,
    pub dir: tempfile::TempDir,
}

pub const LABELS: [&str; 3] = ["coop", "bank", "main"];

pub async fn network() -> Network {
    let mut config = Config::default();
    config.algs.root = "ml-dsa-65".into();
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(TestClock::new(START));
    let (mut urls, mut seqs) = (Vec::new(), Vec::new());
    for (i, label) in LABELS.iter().enumerate() {
        let mut config = config.clone();
        config.domain.label = (*label).into();
        let members = dir.path().join(label);
        let mut seed = 11 * (i as u8 + 1);
        hw_cli::governance::init(
            &config,
            None,
            None,
            &members,
            false,
            &mut |b: &mut [u8]| {
                for x in b.iter_mut() {
                    seed = seed.wrapping_mul(31).wrapping_add(17);
                    *x = seed;
                }
            },
            &mut Vec::new(),
        )
        .unwrap();
        let pks = hw_cli::governance::load_members(&members)
            .unwrap()
            .into_iter()
            .map(|k| k.pk)
            .collect();
        let seed = [i as u8 + 1; 32];
        let attestor = MlDsa65Attestor::from_seed(&seed);
        let seal_keys = seal().keygen(&[7; 96]);
        let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, pks, START);
        let seq = Sequencer::new(
            genesis,
            config,
            Box::new(MlDsa65Attestor::from_seed(&seed)),
            seal_keys,
            clock.clone(),
        );
        let log = BatchLog::open(&dir.path().join(format!("{label}.log"))).unwrap();
        let app = AppState::new(seq, log, false);
        urls.push(serve(sequencer_router(app.clone())).await);
        seqs.push(app.seq.clone());
        let clock = clock.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(5)).await;
                clock.advance(5000);
                let app = app.clone();
                let _ = tokio::task::spawn_blocking(move || app.tick()).await;
            }
        });
    }
    Network {
        config,
        urls,
        seqs,
        dir,
    }
}

impl Network {
    pub fn map(&self) -> String {
        LABELS
            .iter()
            .zip(&self.urls)
            .map(|(l, u)| format!("{l}={u}"))
            .collect::<Vec<_>>()
            .join(",")
    }

    pub async fn link(&self, args: &[&str]) -> (bool, String) {
        let map = self.map();
        let dir = self.dir.path().to_str().unwrap().to_string();
        let mut all = vec!["link", "--network", &map, "--governance", &dir];
        all.extend(args);
        hw(&all).await
    }

    /// The `DomainLink` records one domain has ordered.
    pub fn links(&self, d: usize) -> Vec<(DomainLink, Outcome)> {
        self.seqs[d]
            .lock()
            .unwrap()
            .batches_from(1)
            .iter()
            .flat_map(|b| b.entries.clone())
            .filter_map(|e| match &e.envelope {
                Envelope::DomainLink(l) => Some((l.clone(), e.outcome().unwrap())),
                _ => None,
            })
            .collect()
    }

    /// The `DomainLink2` records one domain has ordered.
    pub fn links2(&self, d: usize) -> Vec<(hw_types::records::DomainLink2, Outcome)> {
        self.seqs[d]
            .lock()
            .unwrap()
            .batches_from(1)
            .iter()
            .flat_map(|b| b.entries.clone())
            .filter_map(|e| match &e.envelope {
                Envelope::DomainLink2(l) => Some((l.clone(), e.outcome().unwrap())),
                _ => None,
            })
            .collect()
    }

    pub fn genesis(&self, d: usize) -> hw_types::genesis::Genesis {
        self.seqs[d]
            .lock()
            .unwrap()
            .domain_genesis()
            .v1()
            .cloned()
            .unwrap()
    }

    /// The `QuantumDay` records one domain has ordered.
    pub fn quantum_days(&self, d: usize) -> Vec<(QuantumDay, Outcome)> {
        self.seqs[d]
            .lock()
            .unwrap()
            .batches_from(1)
            .iter()
            .flat_map(|b| b.entries.clone())
            .filter_map(|e| match &e.envelope {
                Envelope::QuantumDay(q) => Some((q.clone(), e.outcome().unwrap())),
                _ => None,
            })
            .collect()
    }
}
