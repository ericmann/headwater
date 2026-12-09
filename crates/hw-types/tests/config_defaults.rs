// SPDX-License-Identifier: Apache-2.0

use hw_types::config::{Config, ConfigError};

/// SPEC section 5: every key and its default.
const SPEC_TABLE: [(&str, &str); 45] = [
    ("algs.root", "slh-dsa-sha2-128s"),
    ("algs.lane", "p256"),
    ("algs.static_lane", "ml-dsa-44"),
    ("batch.interval_ms", "50"),
    ("batch.max_entries", "2000"),
    ("lane.pipeline_depth", "8"),
    ("lane.max_uses", "10000"),
    ("lane.ttl_secs", "3600"),
    ("lane.lanes_per_party", "4"),
    ("submit.max_sequencing_ms", "2000"),
    ("submit.sealed", "true"),
    ("governance.members", "3"),
    ("governance.threshold", "2"),
    ("quantum_day.min_notice_ms", "1000"),
    ("limits.max_record_bytes", "65536"),
    ("limits.max_authorizations", "8"),
    ("demo.max_scenario_secs", "60"),
    ("adversary.tau_ms", "200"),
    ("adversary.escrow", "false"),
    ("bench.duration_secs", "30"),
    ("bench.warmup_secs", "5"),
    ("bench.parties", "3"),
    ("bench.lane_sweep", "1,2,4,8,16"),
    ("bench.target_tps", "10000"),
    ("bench.allow_classical_static", "false"),
    ("bench.floor_ratio_ppm", "250000"),
    ("sim.steps", "2000"),
    ("sim.parties", "4"),
    ("sim.fault_rate_ppm", "20000"),
    ("sim.soak_seeds", "10"),
    ("domain.label", "headwater"),
    ("participant.domains", ""),
    ("link.inbound", "any"),
    ("reassign.wait_ms", "5000"),
    ("bench.domain_sweep", "1,2,3"),
    ("bench.reassign_count", "400"),
    ("sim.domains", "3"),
    ("algs.profile", "default"),
    ("algs.ordering", "ml-dsa-65"),
    ("algs.governance", "ml-dsa-65"),
    ("algs.seal", "x25519+ml-kem-768"),
    ("genesis.version", "1"),
    ("genesis.root_algs", "slh-dsa-sha2-128s,ml-dsa-65"),
    ("genesis.chain_algs", "p256,ed25519"),
    ("genesis.static_algs", "ml-dsa-44"),
];

#[test]
fn every_section_5_key_exists_with_its_default() {
    let c = Config::default();
    for (k, v) in SPEC_TABLE {
        assert_eq!(c.get(k).as_deref(), Some(v), "{k}");
    }
}

#[test]
fn keys_list_is_complete() {
    assert_eq!(Config::KEYS.len(), SPEC_TABLE.len());
    let c = Config::default();
    for (k, _) in SPEC_TABLE {
        assert!(Config::KEYS.contains(&k), "{k}");
    }
    for k in Config::KEYS {
        assert!(
            SPEC_TABLE.iter().any(|(t, _)| t == k),
            "{k} is not in the table"
        );
    }
    for k in Config::KEYS {
        assert!(c.get(k).is_some(), "{k}");
    }
    assert_eq!(c.get("nope.nothing"), None);
}

#[test]
fn toml_overrides_one_key_and_keeps_the_rest() {
    let c =
        Config::from_toml_str("[batch]\ninterval_ms = 7\n[algs]\nroot = \"ml-dsa-65\"\n").unwrap();
    assert_eq!(c.get("batch.interval_ms").as_deref(), Some("7"));
    assert_eq!(c.get("algs.root").as_deref(), Some("ml-dsa-65"));
    let d = Config::default();
    for (k, _) in SPEC_TABLE {
        if k != "batch.interval_ms" && k != "algs.root" {
            assert_eq!(c.get(k), d.get(k), "{k}");
        }
    }
    assert_eq!(Config::from_toml_str("").unwrap(), d);
}

#[test]
fn unknown_toml_key_is_an_error() {
    assert!(matches!(
        Config::from_toml_str("[batch]\nnope = 1\n"),
        Err(ConfigError::Toml(_))
    ));
    assert!(matches!(
        Config::from_toml_str("[nope]\nx = 1\n"),
        Err(ConfigError::Toml(_))
    ));
    assert!(Config::from_toml_str("[batch]\ninterval_ms = \"x\"\n").is_err());
}

#[test]
fn env_name_mapping() {
    assert_eq!(
        Config::env_name("batch.interval_ms"),
        "HW_BATCH_INTERVAL_MS"
    );
    assert_eq!(Config::env_name("algs.static_lane"), "HW_ALGS_STATIC_LANE");
    assert_eq!(
        Config::env_name("quantum_day.min_notice_ms"),
        "HW_QUANTUM_DAY_MIN_NOTICE_MS"
    );
}

#[test]
fn overrides_apply_and_ignore_unknown_and_empty() {
    let mut c = Config::default();
    let pairs = vec![
        ("HW_BATCH_INTERVAL_MS".to_string(), "11".to_string()),
        ("HW_CONFIG".to_string(), "/x".to_string()),
        ("HW_DEBUG_QUEUE".to_string(), "1".to_string()),
        ("HW_LANE_MAX_USES".to_string(), String::new()),
        ("HW_SUBMIT_SEALED".to_string(), "false".to_string()),
        ("UNRELATED".to_string(), "1".to_string()),
    ];
    c.apply_overrides(pairs.into_iter()).unwrap();
    assert_eq!(c.get("batch.interval_ms").as_deref(), Some("11"));
    assert_eq!(c.get("lane.max_uses").as_deref(), Some("10000"));
    assert_eq!(c.get("submit.sealed").as_deref(), Some("false"));
    // Empty values are Ok; bad ones are errors.
    assert_eq!(c.set("batch.max_entries", ""), Ok(()));
    assert!(matches!(
        c.set("batch.max_entries", "abc"),
        Err(ConfigError::BadValue { .. })
    ));
    assert!(matches!(
        c.set("no.such", "1"),
        Err(ConfigError::UnknownKey(_))
    ));
}

#[test]
fn lane_sweep_parses_from_comma_list() {
    let mut c = Config::default();
    c.set("bench.lane_sweep", "3,5, 9").unwrap();
    assert_eq!(c.bench.lane_sweep, vec![3, 5, 9]);
    assert_eq!(c.get("bench.lane_sweep").as_deref(), Some("3,5,9"));
    assert!(c.set("bench.lane_sweep", "1,x").is_err());
    let t = Config::from_toml_str("[bench]\nlane_sweep = [2, 4]\n").unwrap();
    assert_eq!(t.bench.lane_sweep, vec![2, 4]);
}

#[test]
fn allow_classical_static_defaults_false() {
    let c = Config::default();
    assert_eq!(
        c.get("bench.allow_classical_static").as_deref(),
        Some("false")
    );
    assert!(!c.bench.allow_classical_static);
    let mut c = c;
    c.set("bench.allow_classical_static", "true").unwrap();
    assert!(c.bench.allow_classical_static);
}

/// The five keys SPEC section 5 adds in 0.2, each with a non-default value.
const NEW_KEYS: [(&str, &str, &str); 5] = [
    ("sim.steps", "17", "[sim]\nsteps = 17\n"),
    ("sim.parties", "6", "[sim]\nparties = 6\n"),
    (
        "sim.fault_rate_ppm",
        "12345",
        "[sim]\nfault_rate_ppm = 12345\n",
    ),
    ("sim.soak_seeds", "9", "[sim]\nsoak_seeds = 9\n"),
    (
        "bench.floor_ratio_ppm",
        "375000",
        "[bench]\nfloor_ratio_ppm = 375000\n",
    ),
];

#[test]
fn new_keys_parse_from_toml_and_overrides() {
    let d = Config::default();
    for (key, value, toml) in NEW_KEYS {
        // Through TOML.
        let c = Config::from_toml_str(toml).unwrap();
        assert_eq!(c.get(key).as_deref(), Some(value), "{key} from toml");
        // Through its HW_* name.
        assert_eq!(
            Config::env_name(key),
            format!("HW_{}", key.to_uppercase().replace('.', "_"))
        );
        let mut c = Config::default();
        c.apply_overrides(vec![(Config::env_name(key), value.to_string())].into_iter())
            .unwrap();
        assert_eq!(c.get(key).as_deref(), Some(value), "{key} from env");
        // Nothing else moved.
        for (other, _) in SPEC_TABLE {
            if other != key {
                assert_eq!(c.get(other), d.get(other), "{other} moved with {key}");
            }
        }
    }
    assert_eq!(
        Config::env_name("sim.fault_rate_ppm"),
        "HW_SIM_FAULT_RATE_PPM"
    );
}

#[test]
fn ppm_keys_reject_non_numeric_values() {
    let mut c = Config::default();
    for key in ["sim.fault_rate_ppm", "bench.floor_ratio_ppm"] {
        for bad in ["abc", "-1", "1.5", "5000000000"] {
            assert!(
                matches!(c.set(key, bad), Err(ConfigError::BadValue { .. })),
                "{key} accepted {bad}"
            );
        }
        assert_eq!(c.get(key), Config::default().get(key), "{key} changed");
    }
    assert!(Config::from_toml_str("[sim]\nfault_rate_ppm = \"x\"\n").is_err());
}

#[test]
fn the_0_3_keys_have_their_env_names_and_take_overrides() {
    for (key, env, value) in [
        ("domain.label", "HW_DOMAIN_LABEL", "coop"),
        (
            "participant.domains",
            "HW_PARTICIPANT_DOMAINS",
            "coop=http://sequencer-coop:7000",
        ),
        ("link.inbound", "HW_LINK_INBOUND", "pq-only"),
        ("reassign.wait_ms", "HW_REASSIGN_WAIT_MS", "9"),
        ("bench.domain_sweep", "HW_BENCH_DOMAIN_SWEEP", "1,2"),
        ("bench.reassign_count", "HW_BENCH_REASSIGN_COUNT", "7"),
        ("sim.domains", "HW_SIM_DOMAINS", "2"),
    ] {
        assert_eq!(Config::env_name(key), env);
        let mut c = Config::default();
        c.apply_overrides(vec![(env.to_string(), value.to_string())].into_iter())
            .unwrap();
        assert_eq!(c.get(key).as_deref(), Some(value), "{key}");
    }
}

#[test]
fn link_inbound_refuses_other_values() {
    let mut c = Config::default();
    for bad in ["all", "PqOnly", "pq_only", " any"] {
        assert!(
            matches!(
                c.set("link.inbound", bad),
                Err(ConfigError::BadValue { .. })
            ),
            "{bad}"
        );
    }
    assert_eq!(c.link.inbound, "any");
    assert!(Config::from_toml_str("[link]\ninbound = \"nothing\"\n").is_err());
    let t = Config::from_toml_str("[link]\ninbound = \"pq-only\"\n").unwrap();
    assert_eq!(t.link.inbound, "pq-only");
}

#[test]
fn bench_domain_sweep_parses_a_list() {
    let mut c = Config::default();
    c.set("bench.domain_sweep", "2, 3").unwrap();
    assert_eq!(c.bench.domain_sweep, vec![2, 3]);
    assert_eq!(c.get("bench.domain_sweep").as_deref(), Some("2,3"));
    assert!(c.set("bench.domain_sweep", "1,x").is_err());
    let t = Config::from_toml_str("[bench]\ndomain_sweep = [1]\n").unwrap();
    assert_eq!(t.bench.domain_sweep, vec![1]);
}

#[test]
fn the_0_4_keys_have_their_env_names_and_take_overrides() {
    let pairs = [
        ("algs.profile", "HW_ALGS_PROFILE", "cnsa"),
        ("algs.ordering", "HW_ALGS_ORDERING", "ml-dsa-87"),
        ("algs.governance", "HW_ALGS_GOVERNANCE", "ml-dsa-87"),
        ("algs.seal", "HW_ALGS_SEAL", "p384+ml-kem-1024"),
        ("genesis.version", "HW_GENESIS_VERSION", "2"),
        (
            "genesis.root_algs",
            "HW_GENESIS_ROOT_ALGS",
            "ml-dsa-65,ml-dsa-87",
        ),
        ("genesis.chain_algs", "HW_GENESIS_CHAIN_ALGS", "p256,p384"),
        ("genesis.static_algs", "HW_GENESIS_STATIC_ALGS", "ml-dsa-65"),
    ];
    for (key, env, value) in pairs {
        assert_eq!(Config::env_name(key), env);
        let mut c = Config::default();
        c.apply_overrides([(env.to_string(), value.to_string())].into_iter())
            .unwrap();
        assert_eq!(c.get(key).as_deref(), Some(value), "{key}");
    }
}

#[test]
fn profile_refuses_other_values() {
    let mut c = Config::default();
    for bad in ["", "fips", "CNSA", "default,cnsa"] {
        let r = c.set("algs.profile", bad);
        if bad.is_empty() {
            assert_eq!(r, Ok(()), "an empty value is ignored");
        } else {
            assert_eq!(
                r,
                Err(ConfigError::BadValue {
                    key: "algs.profile".into(),
                    value: bad.into()
                })
            );
        }
    }
    assert_eq!(c.get("algs.profile").as_deref(), Some("default"));
    assert!(c.set("genesis.version", "3").is_err());
    assert!(c.set("genesis.version", "0").is_err());
    assert!(c.set("algs.ordering", "x25519+ml-kem-768").is_err());
    assert!(c.set("algs.seal", "ml-dsa-65").is_err());
}

#[test]
fn cnsa_profile_sets_every_algorithm_key() {
    use hw_types::alg::Profile;
    let c = Config::with_profile(Profile::Cnsa);
    let want = [
        ("algs.profile", "cnsa"),
        ("algs.root", "ml-dsa-87"),
        ("algs.lane", "p384"),
        ("algs.static_lane", "ml-dsa-87"),
        ("algs.ordering", "ml-dsa-87"),
        ("algs.governance", "ml-dsa-87"),
        ("algs.seal", "p384+ml-kem-1024"),
        ("genesis.version", "2"),
        ("genesis.root_algs", "ml-dsa-87"),
        ("genesis.chain_algs", "p384"),
        ("genesis.static_algs", "ml-dsa-87"),
    ];
    for (k, v) in want {
        assert_eq!(c.get(k).as_deref(), Some(v), "{k}");
    }
    // Every other key keeps its default, and the default profile is `Config::default()`.
    let mut rest = c.clone();
    for (k, _) in want {
        rest.set(k, Config::default().get(k).unwrap().as_str())
            .unwrap();
    }
    assert_eq!(rest, Config::default());
    assert_eq!(Config::with_profile(Profile::Default), Config::default());
}

#[test]
fn list_keys_resolve_names_in_their_role() {
    let mut c = Config::default();
    // `ml-dsa-65` is a root and a static lane; each key resolves it in its own role.
    c.set("genesis.root_algs", "ml-dsa-65").unwrap();
    c.set("genesis.static_algs", "ml-dsa-65, ml-dsa-87")
        .unwrap();
    c.set("genesis.chain_algs", "p384").unwrap();
    // A name of another role, or no name, is refused and names the key.
    for (key, bad) in [
        ("genesis.root_algs", "p256"),
        ("genesis.chain_algs", "ml-dsa-87"),
        ("genesis.static_algs", "slh-dsa-sha2-128s"),
        ("genesis.root_algs", "ml-dsa-65,nope"),
    ] {
        assert_eq!(
            c.set(key, bad),
            Err(ConfigError::BadValue {
                key: key.into(),
                value: bad.into()
            })
        );
    }
}

#[test]
fn layering_applies_the_profile_then_the_file_then_the_environment() {
    let vars = |kv: &[(&str, &str)]| -> Vec<(String, String)> {
        kv.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    };
    let file = "[algs]\nprofile = \"cnsa\"\nlane = \"p256\"\n[genesis]\nchain_algs = \"\"\n";
    let c = Config::layered(Some(file), vars(&[]).into_iter()).unwrap();
    // The file's profile applies; the file's own keys win over it, an empty list included.
    assert_eq!(c.get("algs.root").as_deref(), Some("ml-dsa-87"));
    assert_eq!(c.get("algs.lane").as_deref(), Some("p256"));
    assert_eq!(c.get("genesis.chain_algs").as_deref(), Some(""));
    assert_eq!(c.get("genesis.version").as_deref(), Some("2"));
    // The environment's profile wins over the file's, and its keys over both.
    let c = Config::layered(
        Some(file),
        vars(&[
            ("HW_ALGS_PROFILE", "default"),
            ("HW_ALGS_ROOT", "ml-dsa-65"),
        ])
        .into_iter(),
    )
    .unwrap();
    assert_eq!(c.get("algs.profile").as_deref(), Some("default"));
    assert_eq!(c.get("algs.root").as_deref(), Some("ml-dsa-65"));
    assert_eq!(c.get("algs.seal").as_deref(), Some("x25519+ml-kem-768"));
    assert_eq!(c.get("genesis.version").as_deref(), Some("1"));
    // No file and no variables is the default profile.
    assert_eq!(
        Config::layered(None, vars(&[]).into_iter()).unwrap(),
        Config::default()
    );
    assert!(Config::layered(None, vars(&[("HW_ALGS_PROFILE", "other")]).into_iter()).is_err());
}
