// SPDX-License-Identifier: Apache-2.0

use clap::Parser;
use hw_cli::client::{
    ApiError, CommandRequest, ContractView, Health, LaneListing, LocalParticipant, ParticipantApi,
    SubmissionView,
};
use hw_cli::commands::{
    Cli, CliError, Waiting, batches_list, contracts_list, evidence_fetch, iou_issue, iou_transfer,
    issue_request, lane_create, party_create, status, submission_show, submit_no_wait,
};
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::Attestor;
use hw_ledger::build::{approve_domain_link, new_domain_link, unassign_command};
use hw_ledger::hashes::domain_id;
use hw_participant::{InMemoryLink, LaneKind, LaneRequest, Participant};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::ids::{ContractId, DelegationId, PartyId, SubmissionId};
use hw_types::records::{Envelope, Inbound};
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
    // The 0.3 line comes first and is unchanged; the algorithm facts follow it.
    assert_eq!(
        line.lines().next().unwrap(),
        format!(
            "height=1 state_digest={}",
            hw_types::hexfmt::encode(&h.state_digest)
        )
    );
}

#[test]
fn status_prints_algorithms_and_retirements() {
    use hw_types::alg::AlgId;
    let rig = rig(1);
    let mut a = rig.api(0);
    let mut out = Vec::new();
    status(&mut a, &mut out).unwrap();
    let t = text(&out);
    let want = [
        "genesis_version=1".to_string(),
        format!(
            "root_algs={},{}",
            AlgId::SlhDsaSha2_128s.name(),
            AlgId::MlDsa65.name()
        ),
        format!(
            "chain_algs={},{}",
            AlgId::P256.name(),
            AlgId::Ed25519.name()
        ),
        format!("static_algs={}", AlgId::MlDsa44.name()),
        format!("ordering_alg={}", AlgId::OrderingMlDsa65.name()),
        format!("governance_alg={}", AlgId::GovernanceMlDsa65.name()),
        format!("seal_alg={}", AlgId::HybridSeal.name()),
        "quantum_day_effective=false".to_string(),
    ];
    let lines: Vec<&str> = t.lines().skip(1).collect();
    assert_eq!(
        lines,
        want.iter().map(String::as_str).collect::<Vec<_>>(),
        "{t}"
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

#[test]
fn parses_the_new_subcommands() {
    let p = "http://localhost:7100";
    let id = "ab".repeat(32);
    let sid = "cd".repeat(16);
    let forms: Vec<Vec<&str>> = vec![
        vec!["contracts", "--participant", p],
        vec![
            "contracts",
            "--participant",
            p,
            "--template",
            "Iou",
            "--party",
            &id,
        ],
        vec!["batches", "--sequencer", p],
        vec!["batches", "--sequencer", p, "--from", "4"],
        vec!["submission", "--participant", p, &sid],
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
            "--no-wait",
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
            "--no-wait",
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
            "--no-wait",
        ],
    ];
    for form in forms {
        parse(&form).unwrap_or_else(|e| panic!("{form:?}: {e}"));
    }
    assert!(parse(&["contracts"]).is_err());
    assert!(parse(&["batches", "--sequencer", p, "--from", "x"]).is_err());
    assert!(parse(&["submission", "--participant", p]).is_err());
}

#[test]
fn contracts_lists_active_contracts_with_filters() {
    let rig = rig(2);
    let mut a = rig.api(0);
    let mut b = rig.api(1);
    let mut out = Vec::new();
    let pa = party_create(&mut a, "A", &mut out).unwrap();
    let pb = party_create(&mut b, "B", &mut out).unwrap();
    lane_create(&mut a, pa, LaneKind::Chain, 2, &mut out).unwrap();
    rig.settle();
    let mut pause = || rig.settle();
    let mut waiting = Waiting {
        pause: &mut pause,
        polls: 10,
    };
    // A's Iou to B and A's Iou to A.
    iou_issue(&mut a, pa, pb, 100, &mut waiting, &mut out).unwrap();
    iou_issue(&mut a, pa, pa, 7, &mut waiting, &mut out).unwrap();

    let mut lines = |template: Option<&str>, party: Option<PartyId>| -> Vec<String> {
        let mut o = Vec::new();
        contracts_list(&mut b, template, party, &mut o).unwrap();
        text(&o).lines().map(str::to_string).collect()
    };
    let all = lines(None, None);
    assert_eq!(all.len(), 2, "{all:?}");
    for l in &all {
        let parts: Vec<&str> = l.split(' ').collect();
        assert_eq!(parts.len(), 3, "{l}");
        assert!(
            parts[0].starts_with("id=") && parts[0].len() == 3 + 64,
            "{l}"
        );
        assert_eq!(parts[1], "template=Iou", "{l}");
        let args = hw_types::hexfmt::decode(parts[2].strip_prefix("args=").unwrap()).unwrap();
        let decoded: hw_contracts::iou::IouArgs =
            hw_types::canon::from_bytes(&args, u32::MAX).unwrap();
        assert_eq!(decoded.issuer, pa);
    }
    // The party filter keeps the contracts B can see: one is B's, the other only A's.
    let only_b = lines(Some("Iou"), Some(pb));
    assert_eq!(only_b.len(), 1, "{only_b:?}");
    assert!(only_b[0].starts_with("id="));
    assert!(all.contains(&only_b[0]));
    // A template with no contracts prints nothing at all.
    assert!(lines(Some("Treasury"), None).is_empty());
    let mut o = Vec::new();
    contracts_list(&mut b, Some("Treasury"), None, &mut o).unwrap();
    assert!(o.is_empty());
}

#[test]
fn batches_prints_one_line_per_batch_with_its_digest() {
    let rig = rig(1);
    let mut a = rig.api(0);
    let mut out = Vec::new();
    party_create(&mut a, "A", &mut out).unwrap();
    rig.settle();
    let pa = party_create(&mut a, "B", &mut out).unwrap();
    rig.settle();
    lane_create(&mut a, pa, LaneKind::Chain, 1, &mut out).unwrap();
    rig.settle();
    let batches = rig.seq.lock().unwrap().batches_from(1);
    assert_eq!(batches.len(), 3);

    // A stand-in for GET /v1/batches?from=<height>.
    let served = batches.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let router = axum::Router::new().route(
                "/v1/batches",
                axum::routing::get(
                    move |axum::extract::Query(q): axum::extract::Query<
                        std::collections::HashMap<String, String>,
                    >| {
                        let from: u64 = q.get("from").and_then(|v| v.parse().ok()).unwrap_or(1);
                        let body = hw_types::batch::encode_batches(
                            &served
                                .iter()
                                .filter(|b| b.header.height >= from)
                                .cloned()
                                .collect::<Vec<_>>(),
                        );
                        async move { body }
                    },
                ),
            );
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(listener.local_addr().unwrap()).unwrap();
            axum::serve(listener, router).await.unwrap();
        });
    });
    let url = format!("http://{}", rx.recv().unwrap());

    let mut o = Vec::new();
    batches_list(&url, None, &mut o).unwrap();
    let got: Vec<String> = text(&o).lines().map(str::to_string).collect();
    assert_eq!(got.len(), 3);
    for (line, b) in got.iter().zip(&batches) {
        let h = &b.header;
        assert_eq!(
            *line,
            format!(
                "height={} count={} first_time={} last_time={} state_digest={}",
                h.height,
                h.count,
                h.first_time,
                h.last_time,
                hw_types::hexfmt::encode(&h.state_digest)
            )
        );
    }
    // The participant reports the digest of the last batch.
    assert!(got[2].ends_with(&hw_types::hexfmt::encode(&a.health().unwrap().state_digest)));
    // --from starts at that height.
    let mut o = Vec::new();
    batches_list(&url, Some(3), &mut o).unwrap();
    assert_eq!(text(&o).lines().count(), 1);
    assert!(text(&o).starts_with("height=3 "));
    let mut o = Vec::new();
    batches_list(&url, Some(9), &mut o).unwrap();
    assert!(o.is_empty(), "an empty answer prints nothing");

    // The binary exits non-zero on a transport error and prints nothing on stdout.
    let out = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["batches", "--sequencer", "http://127.0.0.1:1"])
        .env("HW_DEMO_MAX_SCENARIO_SECS", "1")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let out = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["contracts", "--participant", "http://127.0.0.1:1"])
        .env("HW_DEMO_MAX_SCENARIO_SECS", "1")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
}

#[test]
fn submission_prints_pending_then_the_outcome() {
    let rig = rig(1);
    let mut a = rig.api(0);
    let mut out = Vec::new();
    let pa = party_create(&mut a, "A", &mut out).unwrap();
    lane_create(&mut a, pa, LaneKind::Chain, 1, &mut out).unwrap();
    rig.settle();
    out.clear();
    let sid = submit_no_wait(&mut a, &issue_request(pa, pa, 5), &mut out).unwrap();
    out.clear();
    submission_show(&mut a, sid, &mut out).unwrap();
    assert_eq!(text(&out).trim(), "pending");
    rig.settle();
    out.clear();
    submission_show(&mut a, sid, &mut out).unwrap();
    let line = text(&out);
    let line = line.trim();
    let (record_time, height) = match a.submission(sid).unwrap() {
        SubmissionView::Done {
            record_time,
            height,
            ..
        } => (record_time, height),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        line,
        format!(
            "{} record_time={record_time} height={height} submission={}",
            Outcome::Accepted,
            sid.to_hex()
        )
    );
}

/// A participant that only answers `submission`.
struct Scripted(SubmissionView);

impl ParticipantApi for Scripted {
    fn create_party(&mut self, _: &str) -> Result<PartyId, ApiError> {
        Err(ApiError::Server("unused".into()))
    }
    fn create_lanes(&mut self, _: PartyId, _: &LaneRequest) -> Result<Vec<DelegationId>, ApiError> {
        Err(ApiError::Server("unused".into()))
    }
    fn lanes(&mut self, _: PartyId) -> Result<LaneListing, ApiError> {
        Err(ApiError::Server("unused".into()))
    }
    fn submit_command(&mut self, _: &CommandRequest) -> Result<SubmissionId, ApiError> {
        Err(ApiError::Server("unused".into()))
    }
    fn authorize(
        &mut self,
        _: PartyId,
        _: SubmissionId,
        _: u64,
        _: &hw_types::records::Command,
    ) -> Result<hw_types::records::Authorization, ApiError> {
        Err(ApiError::Server("unused".into()))
    }
    fn submission(&mut self, _: SubmissionId) -> Result<SubmissionView, ApiError> {
        Ok(self.0.clone())
    }
    fn contracts(
        &mut self,
        _: Option<&str>,
        _: Option<PartyId>,
    ) -> Result<Vec<ContractView>, ApiError> {
        Err(ApiError::Server("unused".into()))
    }
    fn evidence(&mut self, _: SubmissionId) -> Result<Option<hw_types::batch::Evidence>, ApiError> {
        Err(ApiError::Server("unused".into()))
    }
    fn revoke(&mut self, _: PartyId, _: DelegationId) -> Result<(), ApiError> {
        Err(ApiError::Server("unused".into()))
    }
    fn health(&mut self) -> Result<Health, ApiError> {
        Err(ApiError::Server("unused".into()))
    }
    fn held(&mut self) -> Result<Vec<Vec<u8>>, ApiError> {
        Err(ApiError::Server("unused".into()))
    }
}

#[test]
fn submission_prints_resubmitted_as_when_resigned() {
    let sid = SubmissionId([1; 16]);
    let next = SubmissionId([2; 16]);
    let mut out = Vec::new();
    // Sent again before it was sequenced.
    let mut pending = Scripted(SubmissionView::Pending {
        resubmitted_as: Some(next),
    });
    submission_show(&mut pending, sid, &mut out).unwrap();
    assert_eq!(
        text(&out).trim(),
        format!("pending resubmitted_as={}", next.to_hex())
    );
    // Rejected for its lane, then sent again.
    out.clear();
    let mut done = Scripted(SubmissionView::Done {
        record_time: 77,
        outcome: Outcome::Rejected(Reject::CommitmentMismatch),
        height: 4,
        resubmitted_as: Some(next),
    });
    submission_show(&mut done, sid, &mut out).unwrap();
    assert_eq!(
        text(&out).trim(),
        format!(
            "{} record_time=77 height=4 submission={} resubmitted_as={}",
            Outcome::Rejected(Reject::CommitmentMismatch),
            sid.to_hex(),
            next.to_hex()
        )
    );
    // Not sent again: no such field.
    out.clear();
    let mut plain = Scripted(SubmissionView::Pending {
        resubmitted_as: None,
    });
    submission_show(&mut plain, sid, &mut out).unwrap();
    assert!(!text(&out).contains("resubmitted_as"));
}

#[test]
fn no_wait_prints_the_submission_id_and_returns() {
    let rig = rig(1);
    let mut a = rig.api(0);
    let mut out = Vec::new();
    let pa = party_create(&mut a, "A", &mut out).unwrap();
    lane_create(&mut a, pa, LaneKind::Chain, 1, &mut out).unwrap();
    rig.settle();
    out.clear();
    // Nothing orders the batch while the command runs: it must not poll.
    let sid = submit_no_wait(&mut a, &issue_request(pa, pa, 5), &mut out).unwrap();
    assert_eq!(text(&out), format!("submission={}\n", sid.to_hex()));
    assert!(matches!(
        a.submission(sid).unwrap(),
        SubmissionView::Pending { .. }
    ));
    // The command is real: it is ordered at the next batch.
    rig.settle();
    assert!(matches!(
        a.submission(sid).unwrap(),
        SubmissionView::Done {
            outcome: Outcome::Accepted,
            ..
        }
    ));
}

#[test]
fn evidence_verify_accepts_an_unassign_bundle_with_only_the_ordering_key() {
    let mut config = Config::default();
    config.algs.root = "ml-dsa-65".into();
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let governance: Vec<_> = (0..3u8)
        .map(|i| scheme.keygen(&vec![60 + i; scheme.seed_len()]).unwrap())
        .collect();
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis_of = |seed: u8| {
        make_genesis(
            &config,
            &MlDsa65Attestor::from_seed(&[seed; 32]).public_key(),
            &seal().keygen(&[7; 96]),
            governance.iter().map(|k| k.pk.clone()).collect(),
            START,
        )
    };
    let (here, peer) = (genesis_of(5), genesis_of(6));
    let seq = Arc::new(Mutex::new(Sequencer::new(
        here.clone(),
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        Arc::new(TestClock::new(START)),
    )));
    let mut node = Participant::new(
        Box::new(InMemoryLink::new(seq.clone())),
        config,
        None,
        Arc::new(TestClock::new(START)),
        entropy(1),
    )
    .unwrap();
    let party = node.create_party("M").unwrap();
    let lane = LaneRequest {
        count: 1,
        ..LaneRequest::default()
    };
    let mut link = new_domain_link(domain_id(&here), peer.clone(), Inbound::Any, true, [1; 16]);
    for i in 0..2u32 {
        approve_domain_link(&mut link, i, &governance[i as usize]);
    }
    let settle = |node: &mut Participant| {
        seq.lock().unwrap().tick();
        node.sync(0).unwrap();
    };
    settle(&mut node);
    node.create_lanes(party, lane).unwrap();
    node.submit_envelope(&Envelope::DomainLink(link)).unwrap();
    settle(&mut node);
    node.submit_command(
        party,
        issue_request(party, party, 5).command,
        Vec::new(),
        None,
        None,
    )
    .unwrap();
    settle(&mut node);
    let contract = node.contracts(None, None)[0].clone();
    let command = unassign_command(&contract, domain_id(&peer));
    let sid = node
        .submit_command(party, command, Vec::new(), None, None)
        .unwrap();
    settle(&mut node);

    // All the verifier is given: the bundle and the source's ordering key.
    let dir = tempfile::tempdir().unwrap();
    let bundle = dir.path().join("unassign.bin");
    std::fs::write(&bundle, to_bytes(&node.evidence(&sid).unwrap())).unwrap();
    let key = dir.path().join("coop.pk");
    std::fs::write(&key, &here.ordering_pk).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hw"))
        .env_clear()
        .args(["evidence", "verify"])
        .arg(&bundle)
        .arg("--ordering-pk")
        .arg(&key)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&format!("outcome={}", Outcome::Accepted)),
        "{stdout}"
    );
    // The target's key does not vouch for it.
    std::fs::write(&key, &peer.ordering_pk).unwrap();
    let other = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["evidence", "verify"])
        .arg(&bundle)
        .arg("--ordering-pk")
        .arg(&key)
        .output()
        .unwrap();
    assert!(!other.status.success());
}

/// An evidence bundle for one entry, attested by `attestor`, and the file of its key.
fn evidence_attested_by(
    attestor: &dyn hw_crypto::traits::Attestor,
) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    use hw_types::records::Envelope;
    let state_domain = hw_types::ids::DomainId([1; 32]);
    let envelope = Envelope::Revocation(hw_types::records::Revocation {
        party: PartyId([2; 32]),
        delegation_id: hw_types::ids::DelegationId([3; 32]),
        root_sig: vec![4; 4],
    });
    let entry = hw_types::batch::Entry {
        record_time: 10,
        envelope,
        outcome: 0,
    };
    let header = hw_types::batch::BatchHeader {
        domain: state_domain,
        height: 1,
        prev_hash: [0; 32],
        first_time: 10,
        last_time: 10,
        entry_root: hw_ledger::merkle::merkle_root(&[hw_ledger::hashes::leaf_hash(&entry)])
            .unwrap(),
        state_digest: [0; 32],
        count: 1,
    };
    let attestation = attestor.attest(&hw_ledger::hashes::batch_hash(&header));
    let batch = hw_types::batch::Batch {
        header,
        entries: vec![entry],
        attestation,
    };
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("evidence.bin");
    std::fs::write(&file, to_bytes(&hw_ledger::evidence::evidence(&batch, 0))).unwrap();
    let pk = dir.path().join("ordering.pk");
    std::fs::write(&pk, attestor.public_key()).unwrap();
    (dir, file, pk)
}

fn verify(file: &std::path::Path, pk: &std::path::Path, alg: Option<&str>) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_hw"));
    cmd.args(["evidence", "verify"])
        .arg(file)
        .arg("--ordering-pk")
        .arg(pk);
    if let Some(a) = alg {
        cmd.args(["--ordering-alg", a]);
    }
    cmd.output().unwrap()
}

#[test]
fn evidence_verify_infers_ml_dsa_65_from_the_key_length() {
    let (_d, file, pk) = evidence_attested_by(&MlDsa65Attestor::from_seed(&[5; 32]));
    assert_eq!(std::fs::read(&pk).unwrap().len(), 1952);
    let out = verify(&file, &pk, None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn evidence_verify_infers_ml_dsa_87_from_the_key_length() {
    let (_d, file, pk) =
        evidence_attested_by(&hw_crypto::mldsa::MlDsa87Attestor::from_seed(&[5; 32]));
    assert_eq!(std::fs::read(&pk).unwrap().len(), 2592);
    let out = verify(&file, &pk, None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn evidence_verify_ordering_alg_overrides() {
    // A key of the 87 length verified as the 65 row does not verify: the flag is obeyed.
    let (_d, file, pk) =
        evidence_attested_by(&hw_crypto::mldsa::MlDsa87Attestor::from_seed(&[5; 32]));
    let out = verify(&file, &pk, Some("ml-dsa-65"));
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not verify"));
    let out = verify(&file, &pk, Some("ml-dsa-87"));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bad = verify(&file, &pk, Some("p256"));
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn evidence_verify_rejects_a_key_of_unknown_length() {
    let (_d, file, pk) = evidence_attested_by(&MlDsa65Attestor::from_seed(&[5; 32]));
    std::fs::write(&pk, [1u8; 33]).unwrap();
    let out = verify(&file, &pk, None);
    assert_eq!(
        out.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("--ordering-alg"));
}
