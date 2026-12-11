// SPDX-License-Identifier: Apache-2.0

//! Every committed vector file is listed in a `SOURCE.toml` with the upstream URL, the
//! upstream hash and the hash of the committed extract. Offline: no network.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// The extraction formats `tests/vectors/extract.py` knows.
const KNOWN_FORMATS: [&str; 13] = [
    "acvp-mldsa-keygen",
    "acvp-mldsa-sigver",
    "acvp-slhdsa-keygen",
    "acvp-slhdsa-sigver",
    "acvp-mlkem-keygen",
    "acvp-mlkem-decap",
    "rfc6979-p256-sha256",
    "rfc8032-ed25519",
    "acvp-mldsa-siggen",
    "acvp-mlkem-encap",
    "wycheproof-aes-gcm",
    "rfc6979-p384-sha384",
    "rfc5903-ecdh-p384",
];

fn vectors_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors")
}

fn sha256_hex(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Each directory holding a `SOURCE.toml`, with its `[[file]]` tables.
fn sources() -> Vec<(PathBuf, Vec<toml::Table>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(vectors_dir()).unwrap() {
        let dir = entry.unwrap().path();
        let source = dir.join("SOURCE.toml");
        if !source.is_file() {
            continue;
        }
        let doc: toml::Table = std::fs::read_to_string(&source).unwrap().parse().unwrap();
        let files = doc["file"]
            .as_array()
            .unwrap_or_else(|| panic!("{} has no [[file]]", source.display()))
            .iter()
            .map(|v| v.as_table().unwrap().clone())
            .collect();
        out.push((dir, files));
    }
    assert!(!out.is_empty(), "no SOURCE.toml under tests/vectors");
    out
}

#[test]
fn every_listed_vector_file_matches_its_committed_sha256() {
    for (dir, files) in sources() {
        assert!(!files.is_empty());
        for f in files {
            let name = f["name"].as_str().unwrap();
            assert_eq!(
                sha256_hex(&dir.join(name)),
                f["sha256"].as_str().unwrap(),
                "{} in {}",
                name,
                dir.display()
            );
        }
    }
}

#[test]
fn every_vector_file_beside_a_source_toml_has_an_entry() {
    for (dir, files) in sources() {
        let listed: Vec<&str> = files.iter().map(|f| f["name"].as_str().unwrap()).collect();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().to_string();
            if name == "SOURCE.toml" {
                continue;
            }
            assert!(
                listed.contains(&name.as_str()),
                "{name} in {} has no SOURCE.toml entry",
                dir.display()
            );
        }
    }
}

#[test]
fn source_entries_are_complete() {
    for (dir, files) in sources() {
        for f in files {
            let name = f["name"].as_str().unwrap();
            let at = format!("{name} in {}", dir.display());
            assert!(f["url"].as_str().unwrap().starts_with("https"), "{at}: url");
            assert!(
                is_hex64(f["upstream_sha256"].as_str().unwrap()),
                "{at}: upstream_sha256"
            );
            assert!(is_hex64(f["sha256"].as_str().unwrap()), "{at}: sha256");
            assert!(!f["ids"].as_array().unwrap().is_empty(), "{at}: ids");
            assert!(
                KNOWN_FORMATS.contains(&f["format"].as_str().unwrap()),
                "{at}: format"
            );
            assert!(!f["group"].as_str().unwrap().is_empty(), "{at}: group");
        }
    }
}

#[test]
fn no_vector_directory_lacks_a_source_toml() {
    let mut dirs = 0;
    for entry in std::fs::read_dir(vectors_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            dirs += 1;
            assert!(
                path.join("SOURCE.toml").is_file(),
                "{} has no SOURCE.toml",
                path.display()
            );
        }
    }
    assert!(dirs >= 4, "only {dirs} vector directories found");
}

#[test]
fn no_source_md_remains() {
    for entry in std::fs::read_dir(vectors_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            assert!(
                !path.join("SOURCE.md").exists(),
                "{} still has a SOURCE.md",
                path.display()
            );
        }
    }
}
