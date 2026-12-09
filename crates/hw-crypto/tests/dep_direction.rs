// SPDX-License-Identifier: Apache-2.0

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn allowed(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "hw-types" => Some(&[]),
        "hw-crypto" | "hw-contracts" => Some(&["hw-types"]),
        "hw-ledger" => Some(&["hw-types", "hw-crypto", "hw-contracts"]),
        "hw-sequencer" | "hw-participant" | "hw-cli" | "hw-adversary" | "hw-bench" | "hw-sim" => {
            None
        }
        other => panic!("unknown crate {other}"),
    }
}

const WORKSPACE: [&str; 10] = [
    "hw-types",
    "hw-crypto",
    "hw-contracts",
    "hw-ledger",
    "hw-sequencer",
    "hw-participant",
    "hw-cli",
    "hw-adversary",
    "hw-bench",
    "hw-sim",
];
const CRYPTO: [&str; 12] = [
    "ml-dsa",
    "slh-dsa",
    "ml-kem",
    "p256",
    "p384",
    "ed25519-dalek",
    "x25519-dalek",
    "fn-dsa",
    "sha3",
    "sha2",
    "chacha20poly1305",
    "aes-gcm",
];

fn crate_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root().join("crates"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("Cargo.toml").exists())
        .collect();
    v.sort();
    v
}

fn dep_names(doc: &toml::Table) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(t) = doc.get(key).and_then(|v| v.as_table()) {
            out.extend(t.keys().cloned());
        }
    }
    out
}

#[test]
fn workspace_dependency_direction_holds() {
    for dir in crate_dirs() {
        let name = dir.file_name().unwrap().to_str().unwrap().to_string();
        let doc: toml::Table = std::fs::read_to_string(dir.join("Cargo.toml"))
            .unwrap()
            .parse()
            .unwrap();
        for d in dep_names(&doc) {
            if WORKSPACE.contains(&d.as_str())
                && let Some(ok) = allowed(&name)
            {
                assert!(ok.contains(&d.as_str()), "{name} may not depend on {d}");
            }
            let crypto = CRYPTO.contains(&d.as_str());
            let bench_fn = name == "hw-bench" && d == "fn-dsa";
            assert!(
                !crypto || name == "hw-crypto" || bench_fn,
                "{name} lists crypto crate {d}"
            );
        }
    }
}

#[test]
fn every_crate_root_forbids_unsafe_code() {
    for dir in crate_dirs() {
        for f in ["src/lib.rs", "src/main.rs"] {
            let p = dir.join(f);
            if p.exists() {
                let s = std::fs::read_to_string(&p).unwrap();
                assert!(
                    s.contains("#![forbid(unsafe_code)]"),
                    "{} lacks forbid(unsafe_code)",
                    p.display()
                );
            }
        }
    }
}
