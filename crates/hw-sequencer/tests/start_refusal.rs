// SPDX-License-Identifier: Apache-2.0

//! The binary refuses to start, before it listens, on a configuration it cannot write a
//! genesis for.

use std::process::{Command, Output};

fn run(dir: &std::path::Path, envs: &[(&str, &str)], config: Option<&str>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_hw-sequencer"));
    cmd.env_clear()
        .env("HW_DATA_DIR", dir.join("data"))
        .env("HW_GOVERNANCE_DIR", dir.join("governance"))
        .env("HW_LISTEN", "127.0.0.1:0");
    if let Some(text) = config {
        let path = dir.join("config.toml");
        std::fs::write(&path, text).unwrap();
        cmd.env("HW_CONFIG", &path);
    }
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.output().unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn refuses_to_start_when_genesis_version_cannot_hold_the_algorithms() {
    let dir = tempfile::tempdir().unwrap();
    let o = run(
        dir.path(),
        &[
            ("HW_GENESIS_VERSION", "1"),
            ("HW_ALGS_ORDERING", "ml-dsa-87"),
        ],
        None,
    );
    assert!(!o.status.success(), "{}", stderr(&o));
    assert!(stderr(&o).contains("genesis.version"), "{}", stderr(&o));
    // Nothing was listening and nothing was written.
    assert!(!dir.path().join("data").join("genesis.bin").exists());
    assert!(!String::from_utf8_lossy(&o.stdout).contains("listening"));
}

#[test]
fn refuses_to_start_on_an_empty_root_list() {
    let dir = tempfile::tempdir().unwrap();
    let o = run(
        dir.path(),
        &[],
        Some("[genesis]\nversion = 2\nroot_algs = \"\"\n"),
    );
    assert!(!o.status.success(), "{}", stderr(&o));
    assert!(stderr(&o).contains("genesis.root_algs"), "{}", stderr(&o));
    assert!(!String::from_utf8_lossy(&o.stdout).contains("listening"));
}

#[test]
fn the_message_names_the_key() {
    let dir = tempfile::tempdir().unwrap();
    for (envs, key) in [
        (vec![("HW_GENESIS_ROOT_ALGS", "p256")], "genesis.root_algs"),
        (
            vec![("HW_GENESIS_CHAIN_ALGS", "ml-dsa-87")],
            "genesis.chain_algs",
        ),
        (
            vec![("HW_GENESIS_STATIC_ALGS", "slh-dsa-sha2-128s")],
            "genesis.static_algs",
        ),
        (vec![("HW_ALGS_SEAL", "ml-dsa-65")], "algs.seal"),
    ] {
        let o = run(dir.path(), &envs, None);
        assert!(!o.status.success(), "{key}: {}", stderr(&o));
        assert!(stderr(&o).contains(key), "{key}: {}", stderr(&o));
    }
}
