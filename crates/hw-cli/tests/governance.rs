// SPDX-License-Identifier: Apache-2.0

mod cli_network;

use cli_network::{LABELS, Network, hw, network};
use hw_cli::demo::env::DemoEnv;
use hw_cli::demo::inproc::InProcEnv;
use hw_cli::governance::{THRESHOLD_FILE, init, parse_at};
use hw_types::config::Config;
use hw_types::reject::{Outcome, Reject};
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

const SECOND: u64 = 1_000_000;

fn entropy(seed: u64) -> impl FnMut(&mut [u8]) {
    let mut state = seed;
    move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *b = ((z ^ (z >> 31)) >> 24) as u8;
        }
    }
}

fn run_init(
    dir: &std::path::Path,
    config: &Config,
    if_missing: bool,
    seed: u64,
) -> Result<Vec<u8>, hw_cli::commands::CliError> {
    let mut out = Vec::new();
    init(
        config,
        None,
        None,
        dir,
        if_missing,
        &mut entropy(seed),
        &mut out,
    )?;
    Ok(out)
}

#[test]
fn init_writes_n_key_pairs_with_private_mode_0600() {
    let dir = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    init(
        &Config::default(),
        Some(4),
        Some(3),
        dir.path(),
        false,
        &mut entropy(1),
        &mut out,
    )
    .unwrap();
    for i in 0..4 {
        let key = dir.path().join(format!("member-{i}.key"));
        let public = dir.path().join(format!("member-{i}.pub"));
        let mode = std::fs::metadata(&key).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(std::fs::read(&key).unwrap().len(), 32);
        assert!(!std::fs::read(&public).unwrap().is_empty());
    }
    assert!(!dir.path().join("member-4.key").exists());
    let t = std::fs::read_to_string(dir.path().join(THRESHOLD_FILE)).unwrap();
    assert_eq!(t.trim(), "3");
    // The published key is the one the seed makes.
    let seed = std::fs::read(dir.path().join("member-0.key")).unwrap();
    let keys = hw_cli::governance::member_keypair(&seed).unwrap();
    assert_eq!(
        keys.pk,
        std::fs::read(dir.path().join("member-0.pub")).unwrap()
    );
}

#[test]
fn init_if_missing_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let config = Config::default();
    run_init(dir.path(), &config, true, 1).unwrap();
    let first = std::fs::read(dir.path().join("member-0.key")).unwrap();
    let again = run_init(dir.path(), &config, true, 2).unwrap();
    assert!(again.is_empty(), "nothing is done and nothing printed");
    assert_eq!(
        std::fs::read(dir.path().join("member-0.key")).unwrap(),
        first
    );
    // Without the flag an existing key is never overwritten.
    assert!(run_init(dir.path(), &config, false, 3).is_err());
    assert_eq!(
        std::fs::read(dir.path().join("member-0.key")).unwrap(),
        first
    );
}

#[test]
fn init_defaults_come_from_config() {
    let dir = tempfile::tempdir().unwrap();
    run_init(dir.path(), &Config::default(), false, 1).unwrap();
    let defaults = Config::default();
    for i in 0..defaults.governance.members {
        assert!(dir.path().join(format!("member-{i}.pub")).exists());
    }
    assert!(
        !dir.path()
            .join(format!("member-{}.pub", defaults.governance.members))
            .exists()
    );
    let t = std::fs::read_to_string(dir.path().join(THRESHOLD_FILE)).unwrap();
    assert_eq!(t.trim(), defaults.governance.threshold.to_string());

    // The binary reads the same keys from its environment.
    let other = tempfile::tempdir().unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["governance", "init", "--out"])
        .arg(other.path())
        .env("HW_GOVERNANCE_MEMBERS", "5")
        .env("HW_GOVERNANCE_THRESHOLD", "4")
        .status()
        .unwrap();
    assert!(status.success());
    assert!(other.path().join("member-4.key").exists());
    assert!(!other.path().join("member-5.key").exists());
    let t = std::fs::read_to_string(other.path().join(THRESHOLD_FILE)).unwrap();
    assert_eq!(t.trim(), "4");
}

#[test]
fn schedule_parses_absolute_and_relative_times() {
    assert_eq!(
        parse_at("1764612000000000", 5).unwrap(),
        1_764_612_000_000_000
    );
    assert_eq!(parse_at("+3000", 10 * SECOND).unwrap(), 13 * SECOND);
    assert_eq!(parse_at("+0", 7).unwrap(), 7);
    assert!(parse_at("soon", 0).is_err());
    assert!(parse_at("+x", 0).is_err());
}

fn effective_for(env: &mut InProcEnv) -> u64 {
    let notice = env.config().quantum_day.min_notice_ms * 1000;
    env.now_micros() + notice + SECOND
}

#[test]
fn two_signers_schedule_accepted_in_process() {
    let mut env = InProcEnv::new(&[]).unwrap();
    let at = effective_for(&mut env);
    assert_eq!(env.schedule_quantum_day(at, &[0, 2]), Outcome::Accepted);
}

#[test]
fn one_signer_is_governance_failure_in_process() {
    let mut env = InProcEnv::new(&[]).unwrap();
    let at = effective_for(&mut env);
    assert_eq!(
        env.schedule_quantum_day(at, &[1]),
        Outcome::Rejected(Reject::Governance)
    );
}

#[test]
fn in_process_genesis_carries_governance_keys_and_threshold() {
    let mut env = InProcEnv::new(&[]).unwrap();
    let g = env.genesis();
    let defaults = Config::default();
    assert_eq!(g.governance.len() as u32, defaults.governance.members);
    assert_eq!(g.threshold, defaults.governance.threshold);
    assert!(g.governance.iter().all(|k| !k.is_empty()));
    let distinct: std::collections::BTreeSet<&Vec<u8>> = g.governance.iter().collect();
    assert_eq!(distinct.len(), g.governance.len());
    let mut env = InProcEnv::new(&[("HW_GOVERNANCE_MEMBERS".into(), "4".into())]).unwrap();
    assert_eq!(env.genesis().governance.len(), 4);
}

async fn quantum_day(n: &Network, domains: &str, effective: &str, sign: &[&str]) -> (bool, String) {
    let map = n.map();
    let dir = n.dir.path().to_str().unwrap().to_string();
    let mut args = vec![
        "governance",
        "quantum-day",
        "--network",
        &map,
        "--governance",
        &dir,
        "--domains",
        domains,
        "--effective",
        effective,
    ];
    if !sign.is_empty() {
        args.push("--sign");
        args.extend(sign);
    }
    hw(&args).await
}

#[tokio::test(flavor = "multi_thread")]
async fn quantum_day_domains_submits_one_record_per_domain_signed_by_its_members() {
    let n = network().await;
    // The sequencers' clock is a test clock; any later record time will do.
    let effective = "9000000000000000";
    let (ok, text) = quantum_day(&n, "coop,bank", effective, &[]).await;
    assert!(ok, "{text}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    for (line, label) in lines.iter().zip(["coop", "bank"]) {
        assert!(
            line.starts_with(&format!("{label}: Accepted effective={effective} height=")),
            "{text}"
        );
    }
    let mut seen = Vec::new();
    for (d, label) in LABELS.iter().enumerate().take(2) {
        let records = n.quantum_days(d);
        assert_eq!(records.len(), 1, "{label}");
        let (record, outcome) = &records[0];
        assert_eq!(*outcome, Outcome::Accepted);
        assert_eq!(record.effective_record_time.to_string(), effective);
        assert_eq!(record.domain, hw_ledger::hashes::domain_id(&n.genesis(d)));
        assert_eq!(record.approvals.len() as u32, n.config.governance.threshold);
        seen.push(record.clone());
    }
    // Different members, so different signatures and nonces.
    assert_ne!(seen[0].approvals[0].sig, seen[1].approvals[0].sig);
    assert_ne!(seen[0].nonce, seen[1].nonce);
    assert!(n.quantum_days(2).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn quantum_day_domains_exits_nonzero_if_any_record_is_rejected() {
    let n = network().await;
    // `coop` takes the day; a second command that includes it again with one approval
    // is refused there while `bank` is still tried.
    let (ok, text) = quantum_day(&n, "coop", "9000000000000000", &[]).await;
    assert!(ok, "{text}");
    let (ok, text) = quantum_day(&n, "coop,bank", "9000000000000001", &["0"]).await;
    assert!(!ok, "{text}");
    assert!(text.contains("coop: E_GOVERNANCE"), "{text}");
    assert!(text.contains("bank: E_GOVERNANCE"), "{text}");
    assert_eq!(n.quantum_days(1).len(), 1);
    // A `+ms` time is read once: every domain gets the same one.
    let (_, text) = quantum_day(&n, "bank,main", "+600000", &[]).await;
    let times: Vec<&str> = text
        .lines()
        .filter_map(|l| l.split("effective=").nth(1)?.split(' ').next())
        .collect();
    assert_eq!(times.len(), 2, "{text}");
    assert_eq!(times[0], times[1]);
}

fn v2_genesis(chain: Vec<u8>, governance: Vec<Vec<u8>>) -> hw_types::genesis::Genesis2 {
    hw_types::genesis::Genesis2 {
        domain_label: "v2".into(),
        ordering_alg: 13,
        ordering_pk: vec![1],
        seal_alg: 15,
        seal_classical_pk: vec![2; 49],
        seal_kem_pk: vec![3],
        governance_alg: 14,
        governance,
        threshold: 1,
        root_algs: vec![9],
        chain_algs: chain,
        static_algs: vec![12],
        created_at: 0,
    }
}

#[test]
fn algs_defaults_to_the_domain_classical_algorithms() {
    use hw_cli::governance::default_affected;
    use hw_types::alg::AlgId;
    use hw_types::genesis::DomainGenesis;
    // The classical algorithms among those the domain accepts, in table order.
    let g = DomainGenesis::V2(v2_genesis(vec![2, 10], vec![]));
    assert_eq!(
        default_affected(&g).unwrap(),
        vec![AlgId::P256.to_u8(), AlgId::P384.to_u8()]
    );
    let only_384 = DomainGenesis::V2(v2_genesis(vec![10], vec![]));
    assert_eq!(
        default_affected(&only_384).unwrap(),
        vec![AlgId::P384.to_u8()]
    );
    // A domain that accepts none has nothing to retire.
    let none = DomainGenesis::V2(v2_genesis(vec![], vec![]));
    assert!(default_affected(&none).unwrap().is_empty());
}

#[test]
fn algs_on_a_v1_domain_default_is_p256_and_ed25519() {
    use hw_cli::governance::{default_affected, quantum_day_envelope};
    use hw_types::alg::AlgId;
    use hw_types::genesis::DomainGenesis;
    use hw_types::records::Envelope;
    let mut env = InProcEnv::new(&[]).unwrap();
    let want = vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()];
    assert_eq!(
        default_affected(&DomainGenesis::V1(env.genesis())).unwrap(),
        want
    );
    let keys = hw_cli::governance::load_members(&std::path::PathBuf::from("/nonexistent"))
        .unwrap_or_default();
    let Ok(Envelope::QuantumDay(q)) = quantum_day_envelope(&mut env, &keys, 1, &[], [0; 16]) else {
        panic!("a quantum-day record");
    };
    assert_eq!(q.affected, want);
}

#[test]
fn algs_accepts_names_and_identifiers() {
    use hw_cli::governance::parse_algs;
    assert_eq!(parse_algs("p256,ed25519").unwrap(), vec![2, 3]);
    assert_eq!(parse_algs("p384").unwrap(), vec![10]);
    assert_eq!(parse_algs("2, 10").unwrap(), vec![2, 10]);
    assert_eq!(parse_algs("p256,10").unwrap(), vec![2, 10]);
    // A name of another role, or no name, is a usage error.
    for bad in ["ml-dsa-87", "nope", "", "p256,,p384"] {
        assert!(parse_algs(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn approvals_use_the_domain_governance_algorithm() {
    use hw_cli::governance::{member_keypair_for, quantum_day_record_for};
    use hw_ledger::apply;
    use hw_ledger::hashes::domain_id_v2;
    use hw_ledger::state::genesis_state_of;
    use hw_types::alg::AlgId;
    use hw_types::genesis::DomainGenesis;
    use hw_types::records::Envelope;
    // Two members under the 87 governance row; the domain's genesis carries their keys.
    let keys: Vec<_> = (0..2u8)
        .map(|i| member_keypair_for(AlgId::GovernanceMlDsa87, &[i + 1; 32]).unwrap())
        .collect();
    let genesis = v2_genesis(vec![10], keys.iter().map(|k| k.pk.clone()).collect());
    let id = domain_id_v2(&genesis);
    let config = Config::default();
    let mut state = genesis_state_of(&DomainGenesis::V2(genesis), &config).unwrap();
    let t = 100;
    let effective = t + config.quantum_day.min_notice_ms * 1000 + 1;
    let Envelope::QuantumDay(q) = quantum_day_record_for(
        id,
        &keys,
        effective,
        &[0],
        [1; 16],
        vec![AlgId::P384.to_u8()],
    )
    .unwrap() else {
        panic!("a quantum-day record");
    };
    // The approval is an ml-dsa-87 signature: the ledger accepts it under the genesis row.
    assert_eq!(
        q.approvals[0].sig.len(),
        AlgId::GovernanceMlDsa87.sig_len().unwrap()
    );
    assert_eq!(
        apply(&mut state, t, &Envelope::QuantumDay(q)),
        hw_types::reject::Outcome::Accepted
    );
    assert_eq!(state.retirement.get(&AlgId::P384), Some(&effective));
}
