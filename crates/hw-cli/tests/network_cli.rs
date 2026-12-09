// SPDX-License-Identifier: Apache-2.0

//! The `hw` commands for several domains, against a participant router on loopback.

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{root_scheme, seal};
use hw_crypto::traits::Attestor;
use hw_ledger::build::{approve_domain_link, new_domain_link};
use hw_participant::{ApiState, Domains, InMemoryLink, LaneRequest, parse_domains, router};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::ids::PartyId;
use hw_types::records::{Envelope, Inbound};
use hw_types::reject::Outcome;
use std::sync::{Arc, Mutex};

mod cli_network;

use cli_network::{hw, network, serve};

const START: u64 = 5_000_000_000;

struct Stack {
    url: String,
    seqs: Vec<Arc<Mutex<Sequencer>>>,
    domains: Arc<Mutex<Domains>>,
}

impl Stack {
    fn settle(&self) {
        for seq in &self.seqs {
            seq.lock().unwrap().tick();
        }
        let mut domains = self.domains.lock().unwrap();
        for id in domains.ids() {
            domains.node_mut(&id).unwrap().sync(0).unwrap();
        }
        domains.step_reassignments().unwrap();
    }

    fn id(&self, label: &str) -> String {
        self.domains
            .lock()
            .unwrap()
            .resolve(Some(label))
            .unwrap()
            .to_hex()
    }

    /// A party made on `east`, with the registration it was made by.
    async fn party(&self) -> PartyId {
        let (ok, text) = hw(&[
            "party",
            "create",
            "--participant",
            &self.url,
            "--domain",
            "east",
            "--label",
            "A",
        ])
        .await;
        assert!(ok, "{text}");
        let hex = text.trim().strip_prefix("party_id=").unwrap();
        PartyId(hw_types::hexfmt::decode(hex).unwrap().try_into().unwrap())
    }

    fn link(&self, from: &str, to: &str, inbound: Inbound) {
        let mut domains = self.domains.lock().unwrap();
        let own = domains.resolve(Some(from)).unwrap();
        let peer = domains.resolve(Some(to)).unwrap();
        let genesis = domains
            .node(&peer)
            .unwrap()
            .domain_genesis()
            .v1()
            .cloned()
            .unwrap();
        let mut record = new_domain_link(own, genesis, inbound, true, [own.0[0]; 16]);
        let scheme = root_scheme(AlgId::MlDsa65).unwrap();
        for i in 0..2u8 {
            let keys = scheme.keygen(&vec![60 + i; scheme.seed_len()]).unwrap();
            approve_domain_link(&mut record, u32::from(i), &keys);
        }
        domains
            .node_mut(&own)
            .unwrap()
            .submit_envelope(&Envelope::DomainLink(record))
            .unwrap();
    }
}

/// A participant following `east` and `west`.
async fn stack() -> Stack {
    let mut config = Config::default();
    config.algs.root = "ml-dsa-65".into();
    let clock = Arc::new(TestClock::new(START));
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let governance: Vec<Vec<u8>> = (0..3u8)
        .map(|i| scheme.keygen(&vec![60 + i; scheme.seed_len()]).unwrap().pk)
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
                governance.clone(),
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
    let mut seed = 1u8;
    let domains = Domains::open(
        &specs,
        &config,
        None,
        clock,
        |spec| {
            let index: usize = spec.url.parse().unwrap();
            Box::new(InMemoryLink::new(seqs[index].clone()))
        },
        move || {
            seed = seed.wrapping_add(97);
            let mut byte = seed;
            Box::new(move |buf: &mut [u8]| {
                for b in buf.iter_mut() {
                    byte = byte.wrapping_mul(31).wrapping_add(17);
                    *b = byte;
                }
            })
        },
    )
    .unwrap();
    let domains = Arc::new(Mutex::new(domains));
    let url = serve(router(ApiState {
        domains: domains.clone(),
        debug_held: false,
    }))
    .await;
    Stack { url, seqs, domains }
}

#[tokio::test(flavor = "multi_thread")]
async fn domain_flag_reaches_every_participant_route() {
    // A participant that only writes down what it is asked.
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = asked.clone();
    let url = serve(axum::Router::new().fallback(move |uri: axum::http::Uri| {
        log.lock().unwrap().push(uri.to_string());
        async { (axum::http::StatusCode::NOT_FOUND, "{}") }
    }))
    .await;
    let id = "11".repeat(32);
    let sid = "22".repeat(16);
    let member = format!("{id}@{url}");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("f");
    std::fs::write(&file, [1u8]).unwrap();
    let file = file.to_str().unwrap();
    let commands: Vec<Vec<&str>> = vec![
        vec!["party", "create", "--label", "A"],
        vec!["lane", "create", "--party", &id],
        vec![
            "iou", "issue", "--issuer", &id, "--owner", &id, "--amount", "1",
        ],
        vec![
            "iou",
            "transfer",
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
            "--owner",
            &id,
            "--contract",
            &id,
            "--no-wait",
        ],
        vec!["evidence", "fetch", &sid, "-o", file],
        vec![
            "treasury",
            "create",
            "--treasury-party",
            &id,
            "--member",
            &member,
            "--threshold",
            "1",
            "--label",
            "t",
        ],
        vec![
            "treasury",
            "propose",
            "--treasury",
            &id,
            "--member",
            &id,
            "--issue-iou",
            &member,
            "--expires-at",
            "+1",
        ],
        vec!["treasury", "approve", "--proposal", &id, "--member", &id],
        vec!["treasury", "execute", "--proposal", &id, "--member", &id],
        vec!["treasury", "expire", "--proposal", &id, "--member", &id],
        vec!["contracts"],
        vec!["submission", &sid],
        vec!["status"],
        vec!["links"],
        vec!["reassignments"],
        vec!["register", "--relay", file],
    ];
    let issue_iou = format!("{id}:1");
    for mut args in commands {
        if let Some(at) = args.iter().position(|a| *a == "--issue-iou") {
            args[at + 1] = &issue_iou;
        }
        args.extend(["--participant", &url, "--domain", "we st"]);
        asked.lock().unwrap().clear();
        let (ok, text) = hw(&args).await;
        assert!(!ok, "{args:?}: {text}");
        let seen = asked.lock().unwrap().clone();
        assert!(!seen.is_empty(), "{args:?} asked nothing: {text}");
        for uri in seen {
            // `links` asks for the labels too, which needs no domain and ignores one.
            assert!(uri.contains("domain=we%20st"), "{args:?}: {uri}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn domains_prints_one_line_per_domain() {
    let s = stack().await;
    s.party().await;
    s.settle();
    let (ok, text) = hw(&["domains", "--participant", &s.url]).await;
    assert!(ok, "{text}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(
        lines[0].starts_with(&format!("label=east domain_id={} height=1 ", s.id("east"))),
        "{text}"
    );
    assert!(
        lines[1].starts_with(&format!("label=west domain_id={} height=0 ", s.id("west"))),
        "{text}"
    );
    assert!(lines[0].split("state_digest=").nth(1).unwrap().len() == 64);
    // A command that needs a domain and is given none says which there are.
    let (ok, text) = hw(&["status", "--participant", &s.url]).await;
    assert!(!ok && text.contains("east, west"), "{text}");
}

#[tokio::test(flavor = "multi_thread")]
async fn links_prints_the_link_state() {
    let s = stack().await;
    let args = ["links", "--participant", &s.url, "--domain", "east"];
    let (ok, text) = hw(&args).await;
    assert!(ok && text.is_empty(), "{text}");
    s.link("east", "west", Inbound::PqOnly);
    s.settle();
    let (ok, text) = hw(&args).await;
    assert!(ok, "{text}");
    assert!(
        text.starts_with(&format!(
            "peer=west peer_id={} inbound=pq-only active=true ordering_pk=",
            s.id("west")
        )),
        "{text}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn links_print_the_ordering_algorithm() {
    let s = stack().await;
    s.link("east", "west", Inbound::Any);
    s.settle();
    let (ok, text) = hw(&["links", "--participant", &s.url, "--domain", "east"]).await;
    assert!(ok, "{text}");
    // The ordering algorithm is the last column, named by the table.
    let want = format!(
        "ordering_alg={}",
        hw_types::alg::AlgId::OrderingMlDsa65.name()
    );
    assert!(text.trim_end().ends_with(&want), "{text}");
}

#[tokio::test(flavor = "multi_thread")]
async fn reassignments_prints_outbound_inbound_and_journal() {
    let s = stack().await;
    let party = s.party().await;
    s.settle();
    let (contract, from, to) = {
        let mut domains = s.domains.lock().unwrap();
        let from = domains.resolve(Some("east")).unwrap();
        let to = domains.resolve(Some("west")).unwrap();
        let bytes = domains.keystore().registration(&party).unwrap();
        domains
            .node_mut(&to)
            .unwrap()
            .relay_registration(&bytes)
            .unwrap();
        drop(domains);
        s.settle();
        let mut domains = s.domains.lock().unwrap();
        for id in [from, to] {
            let request = LaneRequest {
                count: 1,
                ..LaneRequest::default()
            };
            domains
                .node_mut(&id)
                .unwrap()
                .create_lanes(party, request)
                .unwrap();
        }
        drop(domains);
        s.link("east", "west", Inbound::Any);
        s.link("west", "east", Inbound::Any);
        s.settle();
        let command = hw_cli::commands::issue_request(party, party, 5).command;
        let mut domains = s.domains.lock().unwrap();
        domains
            .node_mut(&from)
            .unwrap()
            .submit_command(party, command, Vec::new(), None, None)
            .unwrap();
        drop(domains);
        s.settle();
        let domains = s.domains.lock().unwrap();
        let contract = domains.node(&from).unwrap().contracts(None, None)[0].id;
        (contract, from, to)
    };
    s.domains
        .lock()
        .unwrap()
        .start_reassignment(contract, from, to, party)
        .unwrap();
    for _ in 0..4 {
        s.settle();
    }
    let (ok, east) = hw(&["reassignments", "--participant", &s.url, "--domain", "east"]).await;
    assert!(ok, "{east}");
    let (ok, west) = hw(&["reassignments", "--participant", &s.url, "--domain", "west"]).await;
    assert!(ok, "{west}");
    let contract = contract.to_hex();
    assert!(east.starts_with("outbound reassignment="), "{east}");
    assert!(east.contains(&format!("contract={contract}")));
    assert!(west.starts_with("inbound reassignment="), "{west}");
    assert!(west.contains(" decision=Assigned"));
    for text in [east, west] {
        let journal = text.lines().find(|l| l.starts_with("journal ")).unwrap();
        assert!(
            journal.ends_with("state=Assigned code=- states=Started,Unassigned,Assigned"),
            "{journal}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn register_relay_submits_the_exported_file_unchanged() {
    let s = stack().await;
    let party = s.party().await;
    s.settle();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("registration.bin");
    let (ok, text) = hw(&[
        "party",
        "registration",
        "--participant",
        &s.url,
        "--party",
        &party.to_hex(),
        "--out",
        file.to_str().unwrap(),
    ])
    .await;
    assert!(ok, "{text}");
    let exported = std::fs::read(&file).unwrap();
    assert_eq!(
        Some(exported.clone()),
        s.domains.lock().unwrap().keystore().registration(&party)
    );
    let (ok, text) = hw(&[
        "register",
        "--participant",
        &s.url,
        "--domain",
        "west",
        "--relay",
        file.to_str().unwrap(),
    ])
    .await;
    assert!(ok, "{text}");
    assert!(
        text.starts_with(&format!("party_id={} submission=", party.to_hex())),
        "{text}"
    );
    s.settle();
    // The record `west` ordered is the file, byte for byte.
    let ordered = s.seqs[1].lock().unwrap().batches_from(1)[0].entries[0]
        .envelope
        .clone();
    assert_eq!(hw_types::canon::to_bytes(&ordered), exported);
}

#[tokio::test(flavor = "multi_thread")]
async fn link_collects_threshold_approvals_from_the_domain_directory() {
    let n = network().await;
    let (ok, text) = n.link(&["--domain", "coop", "--peer", "main"]).await;
    assert!(ok, "{text}");
    assert!(
        text.starts_with("link coop -> main: Accepted height="),
        "{text}"
    );
    let (record, outcome) = n.links(0).pop().unwrap();
    assert_eq!(outcome, Outcome::Accepted);
    let members: Vec<u32> = record.approvals.iter().map(|a| a.member).collect();
    let threshold = n.config.governance.threshold;
    assert_eq!(members, (0..threshold).collect::<Vec<_>>());
    assert_eq!(record.peer_genesis, n.genesis(2));
    // One approval short, by naming a single member: refused, and a nonzero exit.
    let (ok, text) = n
        .link(&["--domain", "coop", "--peer", "bank", "--sign", "0"])
        .await;
    assert!(!ok, "{text}");
    assert!(
        text.starts_with("link coop -> bank: E_GOVERNANCE height="),
        "{text}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn link_unlink_sends_active_false() {
    let n = network().await;
    let nonce = "07".repeat(16);
    let args = ["--domain", "coop", "--peer", "main", "--nonce", &nonce];
    let (ok, text) = n.link(&args).await;
    assert!(ok, "{text}");
    // The same record again: only what follows counts, and it is a duplicate.
    let (ok, text) = n.link(&args).await;
    assert!(!ok && text.contains("E_DUPLICATE"), "{text}");
    let (ok, text) = n
        .link(&["--domain", "coop", "--peer", "main", "--unlink"])
        .await;
    assert!(ok, "{text}");
    let records = n.links(0);
    assert!(records[0].0.active);
    assert_eq!(records[0].0.nonce, [7; 16]);
    assert!(!records[2].0.active);
    assert_ne!(records[2].0.nonce, records[0].0.nonce);
}

#[tokio::test(flavor = "multi_thread")]
async fn link_peer_from_a_genesis_file_a_url_or_a_label() {
    let n = network().await;
    let file = n.dir.path().join("main.genesis");
    std::fs::write(&file, hw_types::canon::to_bytes(&n.genesis(2))).unwrap();
    let url = n.urls[2].clone();
    for peer in [file.to_str().unwrap(), &url, "main"] {
        let (ok, text) = n.link(&["--domain", "coop", "--peer", peer]).await;
        assert!(ok, "{peer}: {text}");
        assert!(text.starts_with("link coop -> main: Accepted"), "{text}");
    }
    assert!(
        n.links(0)
            .iter()
            .all(|(l, _)| l.peer_genesis == n.genesis(2))
    );
    let (ok, text) = n.link(&["--domain", "coop", "--peer", "nowhere"]).await;
    assert!(!ok && text.contains("nowhere"), "{text}");
}

#[tokio::test(flavor = "multi_thread")]
async fn link_to_a_v2_peer_writes_a_domain_link2() {
    let n = network().await;
    // A version-2 genesis is read from a file whose name ends in `genesis2.bin` (D11).
    let peer = hw_types::genesis::Genesis2 {
        domain_label: "tributary".into(),
        ordering_alg: hw_types::alg::AlgId::OrderingMlDsa87.to_u8(),
        ordering_pk: vec![1; 8],
        seal_alg: hw_types::alg::AlgId::HybridSealP384.to_u8(),
        seal_classical_pk: vec![2; 49],
        seal_kem_pk: vec![3; 8],
        governance_alg: hw_types::alg::AlgId::GovernanceMlDsa87.to_u8(),
        governance: vec![vec![4; 8]],
        threshold: 1,
        root_algs: vec![hw_types::alg::AlgId::MlDsa87.to_u8()],
        chain_algs: vec![],
        static_algs: vec![hw_types::alg::AlgId::StaticMlDsa87.to_u8()],
        created_at: 1,
    };
    let file = n.dir.path().join("peer.genesis2.bin");
    std::fs::write(&file, hw_types::canon::to_bytes(&peer)).unwrap();
    let (ok, text) = n
        .link(&["--domain", "coop", "--peer", file.to_str().unwrap()])
        .await;
    assert!(ok, "{text}");
    assert!(
        text.starts_with("link coop -> tributary: Accepted"),
        "{text}"
    );
    let records = n.links2(0);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].0.peer_genesis, peer);
    assert!(n.links(0).is_empty(), "no version-1 record was written");
}

#[tokio::test(flavor = "multi_thread")]
async fn link_to_a_v1_peer_writes_a_domain_link() {
    let n = network().await;
    let (ok, text) = n.link(&["--domain", "coop", "--peer", "main"]).await;
    assert!(ok, "{text}");
    assert_eq!(n.links(0).len(), 1);
    assert!(n.links2(0).is_empty(), "no version-2 record was written");
}

#[tokio::test(flavor = "multi_thread")]
async fn link_inbound_defaults_to_the_config_key() {
    let n = network().await;
    assert_eq!(n.config.link.inbound, "any");
    let (ok, text) = n.link(&["--domain", "coop", "--peer", "main"]).await;
    assert!(ok, "{text}");
    let (ok, text) = n
        .link(&["--domain", "coop", "--peer", "bank", "--inbound", "pq-only"])
        .await;
    assert!(ok, "{text}");
    let records = n.links(0);
    assert_eq!(records[0].0.inbound, Inbound::Any);
    assert_eq!(records[1].0.inbound, Inbound::PqOnly);
}
