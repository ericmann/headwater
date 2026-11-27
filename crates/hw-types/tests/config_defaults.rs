// SPDX-License-Identifier: Apache-2.0

use hw_types::config::{Config, ConfigError};

/// SPEC section 5: every key and its default.
const SPEC_TABLE: [(&str, &str); 24] = [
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
    assert_eq!(Config::KEYS.len(), SPEC_TABLE.len() + 1);
    let c = Config::default();
    for (k, _) in SPEC_TABLE {
        assert!(Config::KEYS.contains(&k), "{k}");
    }
    assert!(Config::KEYS.contains(&"bench.allow_classical_static"));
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
