// SPDX-License-Identifier: Apache-2.0

use hw_sequencer::boot::{http_timeout, load_config_from};
use hw_types::config::Config;
use std::time::Duration;

#[test]
fn http_timeout_is_the_scenario_budget_in_seconds() {
    let mut c = Config::default();
    c.demo.max_scenario_secs = 37;
    assert_eq!(http_timeout(&c), Duration::from_secs(37));
    c.demo.max_scenario_secs = 5;
    assert_eq!(http_timeout(&c), Duration::from_secs(5));
}

#[test]
fn http_timeout_is_at_least_one_second() {
    let mut c = Config::default();
    c.demo.max_scenario_secs = 0;
    assert_eq!(http_timeout(&c), Duration::from_secs(1));
}

fn pairs(kv: &[(&str, &str)]) -> Vec<(String, String)> {
    kv.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn config_file(text: &str) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("c.toml");
    std::fs::write(&path, text).unwrap();
    let p = path.to_str().unwrap().to_string();
    (dir, p)
}

#[test]
fn profile_is_applied_before_explicit_keys() {
    let c = load_config_from(&pairs(&[
        ("HW_ALGS_PROFILE", "cnsa"),
        ("HW_ALGS_LANE", "p256"),
    ]))
    .unwrap();
    assert_eq!(c.algs.root, "ml-dsa-87");
    assert_eq!(c.algs.ordering, "ml-dsa-87");
    assert_eq!(c.algs.seal, "p384+ml-kem-1024");
    assert_eq!(c.genesis.version, 2);
    // A key set explicitly wins over the profile.
    assert_eq!(c.algs.lane, "p256");
}

#[test]
fn env_profile_wins_over_file_profile() {
    let (_dir, path) = config_file("[algs]\nprofile = \"cnsa\"\n");
    let from_file = load_config_from(&pairs(&[("HW_CONFIG", &path)])).unwrap();
    assert_eq!(from_file.algs.profile, "cnsa");
    assert_eq!(from_file.genesis.version, 2);
    let c = load_config_from(&pairs(&[
        ("HW_CONFIG", &path),
        ("HW_ALGS_PROFILE", "default"),
    ]))
    .unwrap();
    assert_eq!(c.algs.profile, "default");
    assert_eq!(c.genesis.version, 1);
    assert_eq!(c.algs.root, "slh-dsa-sha2-128s");
}

#[test]
fn file_key_wins_over_the_profile() {
    let (_dir, path) =
        config_file("[algs]\nprofile = \"cnsa\"\nroot = \"ml-dsa-65\"\n[genesis]\nversion = 1\n");
    let c = load_config_from(&pairs(&[("HW_CONFIG", &path)])).unwrap();
    assert_eq!(c.algs.root, "ml-dsa-65");
    assert_eq!(c.genesis.version, 1);
    // What the file leaves out comes from the profile.
    assert_eq!(c.algs.ordering, "ml-dsa-87");
    // The environment wins over the file.
    let c = load_config_from(&pairs(&[
        ("HW_CONFIG", &path),
        ("HW_ALGS_ROOT", "ml-dsa-87"),
    ]))
    .unwrap();
    assert_eq!(c.algs.root, "ml-dsa-87");
}
