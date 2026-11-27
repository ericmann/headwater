// SPDX-License-Identifier: Apache-2.0

use clap::Parser;
use hw_cli::client::{LocalParticipant, ParticipantApi};
use hw_cli::commands::{
    Cli, CliError, Waiting, evidence_fetch, iou_issue, iou_transfer, lane_create, party_create,
    status,
};
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{InMemoryLink, LaneKind, Participant};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::config::Config;
use hw_types::ids::{ContractId, PartyId};
use hw_types::reject::{Outcome, Reject};
use std::process::Command;
use std::sync::{Arc, Mutex};

const START: u64 = 6_000_000_000;

struct Rig {
    seq: Arc<Mutex<Sequencer>>,
    nodes: Vec<Arc<Mutex<Participant>>>,
}

fn entropy(seed: u64) -> hw_participant::Entropy {
    let mut state = seed;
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

fn rig(participants: u64) -> Rig {
    let mut config = Config::default();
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
    let nodes = (1..=participants)
        .map(|i| {
            Arc::new(Mutex::new(
                Participant::new(
                    Box::new(InMemoryLink::new(seq.clone())),
                    config.clone(),
                    None,
                    clock.clone(),
                    entropy(i),
                )
                .unwrap(),
            ))
        })
        .collect();
    Rig { seq, nodes }
}

impl Rig {
    fn api(&self, i: usize) -> LocalParticipant {
        LocalParticipant::new(self.nodes[i].clone())
    }

    /// One batch, then every participant verifies it.
    fn settle(&self) {
        self.seq.lock().unwrap().tick();
        for n in &self.nodes {
            n.lock().unwrap().sync(0).unwrap();
        }
    }
}

fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    let mut v = vec!["hw"];
    v.extend_from_slice(args);
    Cli::try_parse_from(v)
}

#[test]
fn parses_every_phase_2_subcommand() {
    let p = "http://localhost:7100";
    let id = "ab".repeat(32);
    let sid = "cd".repeat(16);
    let forms: Vec<Vec<&str>> = vec![
        vec!["party", "create", "--participant", p, "--label", "A"],
        vec!["lane", "create", "--participant", p, "--party", &id],
        vec![
            "lane",
            "create",
            "--participant",
            p,
            "--party",
            &id,
            "--kind",
            "chain",
            "--count",
            "3",
        ],
        vec![
            "lane",
            "create",
            "--participant",
            p,
            "--party",
            &id,
            "--kind",
            "static",
        ],
        vec![
            "iou",
            "issue",
            "--participant",
            p,
            "--issuer",
            &id,
            "--owner",
            &id,
            "--amount",
            "5",
        ],
        vec![
            "iou",
            "transfer",
            "--participant",
            p,
            "--owner",
            &id,
            "--contract",
            &id,
            "--to",
            &id,
        ],
        vec![
            "iou",
            "redeem",
            "--participant",
            p,
            "--owner",
            &id,
            "--contract",
            &id,
        ],
        vec![
            "evidence",
            "fetch",
            &sid,
            "--participant",
            p,
            "-o",
            "out.bin",
        ],
        vec!["evidence", "verify", "out.bin", "--ordering-pk", "pk.bin"],
        vec!["status", "--participant", p],
    ];
    for form in forms {
        parse(&form).unwrap_or_else(|e| panic!("{form:?}: {e}"));
    }
    // Missing or malformed arguments are errors.
    assert!(parse(&["iou", "issue", "--participant", p]).is_err());
    assert!(
        parse(&[
            "lane",
            "create",
            "--participant",
            p,
            "--party",
            &id,
            "--kind",
            "other"
        ])
        .is_err()
    );
}

#[test]
fn unknown_subcommand_is_an_error() {
    assert!(parse(&["frobnicate"]).is_err());
    assert!(parse(&["party", "explode"]).is_err());
    assert!(parse(&[]).is_err());
}

fn text(out: &[u8]) -> String {
    String::from_utf8(out.to_vec()).unwrap()
}

#[test]
fn iou_issue_and_transfer_through_local_participant() {
    let rig = rig(2);
    let mut a = rig.api(0);
    let mut b = rig.api(1);
    let mut out = Vec::new();
    let pa = party_create(&mut a, "A", &mut out).unwrap();
    let pb = party_create(&mut b, "B", &mut out).unwrap();
    lane_create(&mut a, pa, LaneKind::Chain, 2, &mut out).unwrap();
    lane_create(&mut b, pb, LaneKind::Chain, 2, &mut out).unwrap();
    rig.settle();
    assert_eq!(text(&out).matches("lane=").count(), 4);

    let mut pause = || rig.settle();
    let mut waiting = Waiting {
        pause: &mut pause,
        polls: 10,
    };
    out.clear();
    iou_issue(&mut a, pa, pb, 100, &mut waiting, &mut out).unwrap();
    let line = text(&out);
    assert!(line.starts_with(&Outcome::Accepted.to_string()), "{line}");
    assert!(
        line.contains("record_time=") && line.contains("height="),
        "{line}"
    );

    let contract: ContractId = b.contracts(Some("Iou"), Some(pb)).unwrap()[0].id;
    // The owner transfers; the new Iou keeps the issuer.
    out.clear();
    iou_transfer(
        &mut b,
        pb,
        contract,
        PartyId([7; 32]),
        &mut waiting,
        &mut out,
    )
    .unwrap();
    assert!(text(&out).starts_with(&Outcome::Accepted.to_string()));
    let after = a.contracts(Some("Iou"), Some(pa)).unwrap();
    assert_eq!(after.len(), 1);
    assert_ne!(after[0].id, contract);

    // A non-owner's transfer is rejected: the outcome is printed and the call fails.
    out.clear();
    let err = iou_transfer(&mut a, pa, after[0].id, pa, &mut waiting, &mut out).unwrap_err();
    assert!(matches!(
        err,
        CliError::Rejected(Outcome::Rejected(Reject::Authorization))
    ));
    assert!(text(&out).starts_with(&Reject::Authorization.to_string()));
}

/// Order one Iou create, fetch its evidence into a temp directory, and write the
/// ordering public key beside it.
fn evidence_files() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let rig = rig(1);
    let mut a = rig.api(0);
    let mut out = Vec::new();
    let pa = party_create(&mut a, "A", &mut out).unwrap();
    lane_create(&mut a, pa, LaneKind::Chain, 1, &mut out).unwrap();
    rig.settle();
    let mut pause = || rig.settle();
    let mut waiting = Waiting {
        pause: &mut pause,
        polls: 10,
    };
    let sid = iou_issue(&mut a, pa, PartyId([9; 32]), 5, &mut waiting, &mut out).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("evidence.bin");
    evidence_fetch(&mut a, sid, &file, &mut out).unwrap();
    let pk = dir.path().join("ordering.pk");
    std::fs::write(&pk, MlDsa65Attestor::from_seed(&[5; 32]).public_key()).unwrap();
    (dir, file, pk)
}

#[test]
fn evidence_verify_succeeds_on_genuine_file_and_prints_fields() {
    let (_dir, file, pk) = evidence_files();
    let out = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["evidence", "verify"])
        .arg(&file)
        .arg("--ordering-pk")
        .arg(&pk)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("verified record_time="), "{stdout}");
    assert!(
        stdout.contains(&format!("outcome={}", Outcome::Accepted)),
        "{stdout}"
    );
    assert!(stdout.contains("height="), "{stdout}");
}

#[test]
fn evidence_verify_fails_on_tampered_file_with_nonzero_exit() {
    let (_dir, file, pk) = evidence_files();
    let mut bytes = std::fs::read(&file).unwrap();
    // The attestation is the last field of the bundle.
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(&file, &bytes).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["evidence", "verify"])
        .arg(&file)
        .arg("--ordering-pk")
        .arg(&pk)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("does not verify"), "{stderr}");
    assert!(stderr.contains("attestation"), "{stderr}");
    assert!(out.stdout.is_empty());
}

#[test]
fn status_prints_height_and_digest() {
    let rig = rig(1);
    let mut a = rig.api(0);
    let mut out = Vec::new();
    party_create(&mut a, "A", &mut out).unwrap();
    rig.settle();
    out.clear();
    status(&mut a, &mut out).unwrap();
    let line = text(&out);
    let h = a.health().unwrap();
    assert_eq!(
        line.trim(),
        format!(
            "height=1 state_digest={}",
            hw_types::hexfmt::encode(&h.state_digest)
        )
    );
}

#[test]
fn sequencer_status_timeout_follows_max_scenario_secs() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let router = axum::Router::new().route(
                "/v1/health",
                axum::routing::get(|| async {
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    axum::Json(serde_json::json!({"height": 7}))
                }),
            );
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(listener.local_addr().unwrap()).unwrap();
            axum::serve(listener, router).await.unwrap();
        });
    });
    let url = format!("http://{}", rx.recv().unwrap());
    let run = |secs: &str| {
        Command::new(env!("CARGO_BIN_EXE_hw"))
            .args(["status", "--sequencer", &url])
            .env("HW_DEMO_MAX_SCENARIO_SECS", secs)
            .output()
            .unwrap()
    };
    let short = run("1");
    assert!(!short.status.success());
    let long = run("5");
    assert!(
        long.status.success(),
        "{}",
        String::from_utf8_lossy(&long.stderr)
    );
    let stdout = String::from_utf8_lossy(&long.stdout);
    assert!(stdout.contains("height=7"), "{stdout}");
}
