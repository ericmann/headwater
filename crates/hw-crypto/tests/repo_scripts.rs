// SPDX-License-Identifier: Apache-2.0

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn run(script: &str, root: &Path) -> bool {
    let s = repo_root().join("scripts").join(script);
    Command::new("bash")
        .arg(s)
        .arg(root)
        .output()
        .unwrap()
        .status
        .success()
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

const HDR: &str = "// SPDX-License-Identifier: Apache-2.0\n";

fn manifest(name: &str, deps: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n\n[dependencies]\n{deps}")
}

/// Fixture workspace with the given (crate, dependencies) pairs.
fn fixture(crates: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let members: Vec<String> = crates
        .iter()
        .map(|(n, _)| format!("\"crates/{n}\""))
        .collect();
    write(
        d.path(),
        "Cargo.toml",
        &format!("[workspace]\nmembers = [{}]\n", members.join(", ")),
    );
    for (n, deps) in crates {
        write(
            d.path(),
            &format!("crates/{n}/Cargo.toml"),
            &manifest(n, deps),
        );
        write(d.path(), &format!("crates/{n}/src/lib.rs"), HDR);
    }
    d
}

#[test]
fn check_headers_passes_on_repo() {
    assert!(run("check-headers.sh", &repo_root()));
}

#[test]
fn check_headers_fails_on_missing_header() {
    let d = fixture(&[("hw-types", "")]);
    write(d.path(), "crates/hw-types/src/extra.rs", "fn x() {}\n");
    assert!(!run("check-headers.sh", d.path()));
}

#[test]
fn check_headers_fails_when_no_rs_files() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("crates")).unwrap();
    assert!(!run("check-headers.sh", d.path()));
}

#[test]
fn check_deps_passes_on_repo() {
    assert!(run("check-deps.sh", &repo_root()));
}

#[test]
fn check_deps_fails_on_forbidden_workspace_import() {
    let d = fixture(&[
        ("hw-types", "hw-crypto = { path = \"../hw-crypto\" }\n"),
        ("hw-crypto", ""),
    ]);
    assert!(!run("check-deps.sh", d.path()));
    let ok = fixture(&[
        ("hw-types", ""),
        ("hw-crypto", "hw-types = { path = \"../hw-types\" }\n"),
    ]);
    assert!(run("check-deps.sh", ok.path()));
}

#[test]
fn check_deps_fails_on_crypto_crate_outside_hw_crypto() {
    let d = fixture(&[("hw-types", ""), ("hw-ledger", "sha3 = \"0.10\"\n")]);
    assert!(!run("check-deps.sh", d.path()));
    let t = fixture(&[("hw-types", ""), ("hw-ledger", "")]);
    write(
        t.path(),
        "crates/hw-ledger/Cargo.toml",
        "[package]\nname = \"hw-ledger\"\n\n[dependencies.p256]\nversion = \"0.13\"\n",
    );
    assert!(!run("check-deps.sh", t.path()));
}

#[test]
fn check_deps_fails_on_missing_member_manifest() {
    let d = fixture(&[("hw-types", ""), ("hw-crypto", "")]);
    std::fs::remove_file(d.path().join("crates/hw-crypto/Cargo.toml")).unwrap();
    assert!(!run("check-deps.sh", d.path()));
}

#[test]
fn check_deps_allows_fn_dsa_in_hw_bench() {
    let d = fixture(&[("hw-bench", "fn-dsa = \"0.2\"\n")]);
    assert!(run("check-deps.sh", d.path()));
    let bad = fixture(&[("hw-bench", "sha3 = \"0.10\"\n")]);
    assert!(!run("check-deps.sh", bad.path()));
}

#[test]
fn every_script_starts_with_strict_mode_and_is_executable() {
    use std::os::unix::fs::PermissionsExt;
    let dir = repo_root().join("scripts");
    let mut found = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "sh") {
            continue;
        }
        found += 1;
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text.lines().next(),
            Some("#!/usr/bin/env bash"),
            "{name}: first line"
        );
        let first = text
            .lines()
            .skip(1)
            .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
        assert_eq!(first, Some("set -euo pipefail"), "{name}: first command");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert!(mode & 0o111 != 0, "{name} is not executable");
    }
    assert!(found > 0, "no script found under {}", dir.display());
}
