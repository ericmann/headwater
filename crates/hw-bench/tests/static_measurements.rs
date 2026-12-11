// SPDX-License-Identifier: Apache-2.0

use hw_bench::model::{MODE_DIRECT_FALCON512, MODE_HEADWATER_P256, MODES, Results, StorageRow};
use hw_bench::sweeps::{self, FULL, QUICK};
use hw_bench::{machine, run_static};
use hw_crypto::falcon::Falcon512;
use hw_types::config::Config;
use std::collections::BTreeSet;
use std::process::Command;
use std::sync::OnceLock;

/// One quick run shared by every test.
fn quick() -> &'static Results {
    static RESULTS: OnceLock<Results> = OnceLock::new();
    RESULTS.get_or_init(|| {
        run_static(Results::default(), &Config::default(), true).expect("quick static run")
    })
}

const SCHEMES: [&str; 8] = [
    "slh-dsa-sha2-128s",
    "ml-dsa-65",
    "ml-dsa-87",
    "ml-dsa-44",
    "p256",
    "ed25519",
    "p384",
    "falcon-512",
];

#[test]
fn results_json_roundtrips() {
    let mut r = quick().clone();
    // A section from another run survives the trip as well.
    r.storage = Some(vec![StorageRow {
        mode: MODE_HEADWATER_P256.into(),
        envelope_bytes: 1,
        target_tps: 2,
        bytes_per_day: 3,
        kind: "arithmetic".into(),
    }]);
    let text = r.to_json().unwrap();
    assert_eq!(Results::from_json(&text).unwrap(), r);
    // A file with only some sections reads back with the rest absent.
    let partial = Results::from_json(r#"{"machine":{"cpu_model":"x","cores":1,"memory_bytes":1,"kernel":"k","container_cpu_limit":"c","container_memory_limit":"m","commit":"unknown"},"config":{}}"#).unwrap();
    assert!(partial.sizes.is_none() && partial.merkle.is_none());
}

#[test]
fn sizes_cover_all_five_modes() {
    let rows = quick().sizes.as_ref().unwrap();
    let modes: BTreeSet<&str> = rows.iter().map(|r| r.mode.as_str()).collect();
    assert_eq!(modes, MODES.iter().copied().collect());
    assert_eq!(rows.len(), 5);
    for r in rows {
        assert!(r.authorization_bytes > r.core_bytes, "{}", r.mode);
        assert!(r.envelope_bytes > r.authorization_bytes, "{}", r.mode);
    }
    let size = |m: &str| rows.iter().find(|r| r.mode == m).unwrap().envelope_bytes;
    // A post-quantum signature costs far more than the classical lane's.
    assert!(size("direct-mldsa44") > size("headwater-p256"));
}

#[test]
fn headwater_p256_authorization_core_is_129_bytes() {
    let rows = quick().sizes.as_ref().unwrap();
    let p256 = rows.iter().find(|r| r.mode == MODE_HEADWATER_P256).unwrap();
    // 33 (compressed key) + 64 (signature) + 32 (next commitment).
    assert_eq!(p256.core_bytes, 33 + 64 + 32);
}

#[test]
fn falcon_row_is_flagged_not_wired() {
    let rows = quick().sizes.as_ref().unwrap();
    for r in rows {
        assert_eq!(
            r.not_wired_into_ledger,
            r.mode == MODE_DIRECT_FALCON512,
            "{}",
            r.mode
        );
    }
    let falcon = rows
        .iter()
        .find(|r| r.mode == MODE_DIRECT_FALCON512)
        .unwrap();
    // The signature in the row is the real one, and the public key is empty.
    assert_eq!(
        falcon.core_bytes as usize,
        Falcon512.sig_len() + 32,
        "empty pk, a real signature, a 32-byte commitment"
    );
}

#[test]
fn primitive_timings_report_median_and_p99_for_every_scheme() {
    let rows = quick().primitives.as_ref().unwrap();
    assert_eq!(rows.len(), 2 * SCHEMES.len());
    for scheme in SCHEMES {
        for op in ["sign", "verify"] {
            let r = rows
                .iter()
                .find(|r| r.scheme == scheme && r.operation == op)
                .unwrap_or_else(|| panic!("no {op} row for {scheme}"));
            assert!(r.count > 0);
            assert!(r.median_ns > 0, "{scheme} {op}");
            assert!(r.p99_ns >= r.median_ns, "{scheme} {op}");
        }
    }
    let slh_sign = rows
        .iter()
        .find(|r| r.scheme == "slh-dsa-sha2-128s" && r.operation == "sign")
        .unwrap();
    assert_eq!(slh_sign.count as usize, QUICK.slh_sign_ops);
}

#[test]
fn full_run_counts_meet_spec_minimums() {
    const {
        assert!(FULL.ops >= 10_000);
        assert!(FULL.slh_sign_ops >= 1_000);
        assert!(FULL.derivations > 0);
        assert!(QUICK.ops < FULL.ops);
    }
    assert_eq!(sweeps::counts(false), FULL);
    assert_eq!(sweeps::counts(true), QUICK);
}

#[test]
fn derivation_rate_reported_for_every_chain_lane_algorithm() {
    let rows = quick().derivation.as_ref().unwrap();
    let algs: BTreeSet<&str> = rows.iter().map(|r| r.alg.as_str()).collect();
    assert_eq!(algs, BTreeSet::from(["p256", "ed25519", "p384"]));
    for r in rows {
        assert!(r.keys_per_second > 0.0, "{}", r.alg);
        assert_eq!(r.count as usize, QUICK.derivations);
    }
}

#[test]
fn delegation_cost_reported_for_every_root_algorithm() {
    let rows = quick().delegations.as_ref().unwrap();
    let algs: BTreeSet<&str> = rows.iter().map(|r| r.root_alg.as_str()).collect();
    assert_eq!(
        algs,
        BTreeSet::from(["slh-dsa-sha2-128s", "ml-dsa-65", "ml-dsa-87"])
    );
    for r in rows {
        assert!(r.delegation_bytes > 0 && r.verify_median_ns > 0);
        assert!(r.verify_p99_ns >= r.verify_median_ns);
    }
    // SLH-DSA signatures are larger than ML-DSA-65's.
    let bytes = |a: &str| {
        rows.iter()
            .find(|r| r.root_alg == a)
            .unwrap()
            .delegation_bytes
    };
    assert!(bytes("slh-dsa-sha2-128s") > bytes("ml-dsa-65"));
    // And ML-DSA-87's are larger than ML-DSA-65's.
    assert!(bytes("ml-dsa-87") > bytes("ml-dsa-65"));
}

#[test]
fn machine_description_has_every_field() {
    let m = machine::describe();
    for (name, value) in [
        ("cpu_model", &m.cpu_model),
        ("kernel", &m.kernel),
        ("container_cpu_limit", &m.container_cpu_limit),
        ("container_memory_limit", &m.container_memory_limit),
        ("commit", &m.commit),
    ] {
        assert!(!value.is_empty(), "{name} is empty");
    }
    assert!(m.cores >= 1);
    assert!(m.memory_bytes > 0);
    assert_eq!(quick().machine.cores, m.cores);
}

#[test]
fn static_command_merges_into_existing_results() {
    let dir = tempfile::tempdir().unwrap();
    let seeded = Results {
        storage: Some(vec![StorageRow {
            mode: MODE_HEADWATER_P256.into(),
            envelope_bytes: 10,
            target_tps: 20,
            bytes_per_day: 30,
            kind: "arithmetic".into(),
        }]),
        ..Results::default()
    };
    std::fs::write(dir.path().join("results.json"), seeded.to_json().unwrap()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .args(["static", "--quick", "--out"])
        .arg(dir.path())
        .env("HW_GIT_COMMIT", "abc1234")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let written =
        Results::from_json(&std::fs::read_to_string(dir.path().join("results.json")).unwrap())
            .unwrap();
    assert_eq!(written.machine.commit, "abc1234");
    assert!(written.quick);
    assert_eq!(written.sizes.as_ref().unwrap().len(), 5);
    assert_eq!(
        written.storage, seeded.storage,
        "other measurements are kept"
    );
    assert_eq!(
        written.config.get("bench.target_tps").map(String::as_str),
        Some("10000")
    );
}

#[test]
fn scheme_sizes_match_the_protocol_table() {
    let rows = quick().schemes.as_ref().unwrap();
    // PROTO section 3: public key and signature sizes, and the Falcon-512 baseline from
    // the scheme `hw-crypto` exposes.
    let falcon = Falcon512;
    let want: [(&str, u64, u64); 8] = [
        ("slh-dsa-sha2-128s", 32, 7856),
        ("ml-dsa-65", 1952, 3309),
        ("p256", 33, 64),
        ("ed25519", 32, 64),
        ("ml-dsa-44", 1312, 2420),
        ("ml-dsa-87", 2592, 4627),
        ("p384", 49, 96),
        (
            "falcon-512",
            falcon.pk_len() as u64,
            falcon.sig_len() as u64,
        ),
    ];
    assert_eq!(rows.len(), want.len());
    for (name, pk, sig) in want {
        let r = rows
            .iter()
            .find(|r| r.scheme == name)
            .unwrap_or_else(|| panic!("no row for {name}"));
        assert_eq!((r.pk_bytes, r.sig_bytes), (pk, sig), "{name}");
    }
    // The lane rows agree with the measured authorizations: a Chain lane's core is its
    // key, signature and a 32-byte commitment.
    let p256 = rows.iter().find(|r| r.scheme == "p256").unwrap();
    let size = quick()
        .sizes
        .as_ref()
        .unwrap()
        .iter()
        .find(|r| r.mode == MODE_HEADWATER_P256)
        .unwrap();
    assert_eq!(size.core_bytes, p256.pk_bytes + p256.sig_bytes + 32);
}

#[test]
fn machine_description_carries_the_docker_version() {
    // The version comes from HW_DOCKER_VERSION, passed to the binary here.
    let dir = tempfile::tempdir().unwrap();
    let run = |version: Option<&str>| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hw-bench"));
        cmd.args(["static", "--quick", "--out"])
            .arg(dir.path())
            .env_remove("HW_DOCKER_VERSION");
        if let Some(v) = version {
            cmd.env("HW_DOCKER_VERSION", v);
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Results::from_json(&std::fs::read_to_string(dir.path().join("results.json")).unwrap())
            .unwrap()
            .machine
            .docker_server_version
    };
    assert_eq!(run(Some("27.3.1")), "27.3.1");
    // Unset or empty is `unknown`, never an empty string.
    assert_eq!(run(None), "unknown");
    assert_eq!(run(Some("")), "unknown");
}

#[test]
fn old_results_without_new_fields_still_load() {
    // A file from before `schemes` and `docker_server_version` existed.
    let old = r#"{
        "machine": {"cpu_model":"x","cores":2,"memory_bytes":3,"kernel":"k",
                    "container_cpu_limit":"c","container_memory_limit":"m","commit":"abc"},
        "config": {"bench.parties": "3"},
        "quick": true,
        "sizes": [{"mode":"headwater-p256","authorization_bytes":1,"core_bytes":1,
                   "envelope_bytes":1,"not_wired_into_ledger":false}]
    }"#;
    let r = Results::from_json(old).unwrap();
    assert_eq!(r.machine.docker_server_version, "unknown");
    assert!(r.schemes.is_none());
    assert_eq!(r.sizes.as_ref().unwrap().len(), 1);
    // And it can be written again with the new fields in place.
    let again = Results::from_json(&r.to_json().unwrap()).unwrap();
    assert_eq!(again, r);
}

#[test]
fn machine_description_prefers_the_host_cpu_variable() {
    let dir = tempfile::tempdir().unwrap();
    let run = |cpu: Option<&str>| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_hw-bench"));
        cmd.args(["static", "--quick", "--out"])
            .arg(dir.path())
            .env_remove("HW_BENCH_HOST_CPU");
        if let Some(v) = cpu {
            cmd.env("HW_BENCH_HOST_CPU", v);
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Results::from_json(&std::fs::read_to_string(dir.path().join("results.json")).unwrap())
            .unwrap()
            .machine
            .cpu_model
    };
    assert_eq!(run(Some("Test CPU 9000")), "Test CPU 9000");
    // Empty means unset: the machine's own answer, which is never empty.
    let own = run(None);
    assert!(!own.is_empty());
    assert_eq!(run(Some("   ")), own);
}
