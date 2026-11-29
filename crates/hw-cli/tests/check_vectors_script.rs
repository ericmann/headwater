// SPDX-License-Identifier: Apache-2.0

//! `scripts/check-vectors.sh` against a fixture vector tree and a fake `curl`: nothing
//! reaches the network. The fixture URLs use the host `example.invalid`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A fake upstream file in the ACVP ML-DSA keyGen shape, with one test case.
const UPSTREAM: &str = r#"{"testGroups":[{"tgId":1,"parameterSet":"ML-DSA-44","tests":[{"tcId":1,"seed":"AABB","pk":"CCDD","sk":"EE"}]}]}"#;

fn sha256sum(path: &Path) -> String {
    let out = Command::new("sha256sum").arg(path).output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
}

struct Fixture {
    dir: tempfile::TempDir,
    curl_bin: tempfile::TempDir,
    upstream: tempfile::TempDir,
    log: PathBuf,
}

impl Fixture {
    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn vectors(&self) -> PathBuf {
        self.root().join("crates/hw-crypto/tests/vectors")
    }

    fn file(&self) -> PathBuf {
        self.vectors().join("acme/acme.txt")
    }

    fn source(&self) -> PathBuf {
        self.vectors().join("acme/SOURCE.toml")
    }

    fn run(&self, args: &[&str]) -> Output {
        let path = format!(
            "{}:{}",
            self.curl_bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Command::new("bash")
            .arg(repo_root().join("scripts/check-vectors.sh"))
            .args(args)
            .arg(self.root())
            .env("PATH", path)
            .env("FAKE_CURL_LOG", &self.log)
            .env("FAKE_CURL_DIR", self.upstream.path())
            .output()
            .unwrap()
    }

    fn curl_calls(&self) -> usize {
        std::fs::read_to_string(&self.log)
            .map(|t| t.lines().count())
            .unwrap_or(0)
    }
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// A consistent fixture: one source, one vector file extracted from the fake upstream.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let curl_bin = tempfile::tempdir().unwrap();
    let upstream = tempfile::tempdir().unwrap();
    let fx = Fixture {
        log: dir.path().join("curl.log"),
        dir,
        curl_bin,
        upstream,
    };
    let curl = fx.curl_bin.path().join("curl");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-curl.sh"),
        &curl,
    )
    .unwrap();
    std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();

    std::fs::create_dir_all(fx.vectors().join("acme")).unwrap();
    std::fs::copy(
        repo_root().join("crates/hw-crypto/tests/vectors/extract.py"),
        fx.vectors().join("extract.py"),
    )
    .unwrap();
    let up = fx.upstream.path().join("fixture.json");
    std::fs::write(&up, UPSTREAM).unwrap();
    let up_sha = sha256sum(&up);

    let toml = |sha: &str| {
        format!(
            "[[file]]\nname = \"acme.txt\"\nurl = \"https://example.invalid/fixture.json\"\n\
             upstream_sha256 = \"{up_sha}\"\nformat = \"acvp-mldsa-keygen\"\ngroup = \"1\"\n\
             ids = [1]\nsha256 = \"{sha}\"\n"
        )
    };
    std::fs::write(fx.source(), toml("")).unwrap();
    // Regenerate once, with the helper, to make the committed file.
    let staging = tempfile::tempdir().unwrap();
    std::fs::copy(&up, staging.path().join(&up_sha)).unwrap();
    let st = Command::new("python3")
        .args(["-I"])
        .arg(fx.vectors().join("extract.py"))
        .arg("--regenerate")
        .arg(fx.source())
        .arg("--upstream-dir")
        .arg(staging.path())
        .arg("--out-dir")
        .arg(fx.vectors().join("acme"))
        .status()
        .unwrap();
    assert!(st.success());
    std::fs::write(fx.source(), toml(&sha256sum(&fx.file()))).unwrap();
    fx
}

#[test]
fn offline_passes_on_the_repository() {
    let o = Command::new("bash")
        .arg(repo_root().join("scripts/check-vectors.sh"))
        .arg("--offline")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", text(&o));
}

#[test]
fn online_passes_on_the_fixture() {
    let fx = fixture();
    let o = fx.run(&[]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(fx.curl_calls(), 1);
}

#[test]
fn offline_passes_on_the_fixture_without_downloading() {
    let fx = fixture();
    let o = fx.run(&["--offline"]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(fx.curl_calls(), 0);
}

#[test]
fn offline_fails_on_a_modified_vector_file() {
    let fx = fixture();
    let mut body = std::fs::read_to_string(fx.file()).unwrap();
    body.push_str("# edited\n");
    std::fs::write(fx.file(), body).unwrap();
    let o = fx.run(&["--offline"]);
    assert!(!o.status.success());
    let t = text(&o);
    assert!(t.contains("acme.txt") && t.contains("sha256"), "{t}");
}

#[test]
fn offline_fails_on_a_vector_file_without_an_entry() {
    let fx = fixture();
    std::fs::write(fx.vectors().join("acme/extra.txt"), "pk = 00\n").unwrap();
    let o = fx.run(&["--offline"]);
    assert!(!o.status.success());
    let t = text(&o);
    assert!(t.contains("extra.txt") && t.contains("no entry"), "{t}");
}

#[test]
fn fails_when_no_source_toml_is_found() {
    let fx = fixture();
    std::fs::remove_dir_all(fx.vectors().join("acme")).unwrap();
    let o = fx.run(&["--offline"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("no SOURCE.toml"), "{}", text(&o));
}

#[test]
fn fails_on_a_vector_directory_without_a_source_toml() {
    let fx = fixture();
    std::fs::create_dir_all(fx.vectors().join("orphan")).unwrap();
    std::fs::write(fx.vectors().join("orphan/o.txt"), "pk = 00\n").unwrap();
    let o = fx.run(&["--offline"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("orphan"), "{}", text(&o));
}

#[test]
fn fails_on_an_empty_source_toml() {
    let fx = fixture();
    std::fs::write(fx.source(), "# nothing\n").unwrap();
    let o = fx.run(&["--offline"]);
    assert!(!o.status.success());
    assert!(text(&o).contains("lists no file"), "{}", text(&o));
}

#[test]
fn online_fails_on_an_upstream_sha_mismatch() {
    let fx = fixture();
    // The server now answers with different bytes.
    let changed = UPSTREAM.replace("CCDD", "CCDE");
    std::fs::write(fx.upstream.path().join("fixture.json"), changed).unwrap();
    let o = fx.run(&[]);
    assert!(!o.status.success());
    let t = text(&o);
    assert!(
        t.contains("acme.txt") && t.contains("upstream sha256"),
        "{t}"
    );
}

#[test]
fn online_fails_when_the_re_extraction_differs() {
    let fx = fixture();
    // Edit the committed file and keep SOURCE.toml's sha256 in step with the edit, so
    // only the comparison with the re-extraction can catch it.
    let body = std::fs::read_to_string(fx.file())
        .unwrap()
        .replace("pk = ccdd", "pk = ccde");
    std::fs::write(fx.file(), &body).unwrap();
    let source = std::fs::read_to_string(fx.source()).unwrap();
    let old = source
        .lines()
        .find_map(|l| l.strip_prefix("sha256 = "))
        .unwrap()
        .to_string();
    let new = format!("\"{}\"", sha256sum(&fx.file()));
    std::fs::write(fx.source(), source.replace(&old, &new)).unwrap();
    assert!(fx.run(&["--offline"]).status.success());
    let o = fx.run(&[]);
    assert!(!o.status.success());
    assert!(
        text(&o).contains("differs from its re-extraction"),
        "{}",
        text(&o)
    );
}

#[test]
fn script_starts_with_strict_mode() {
    let t = std::fs::read_to_string(repo_root().join("scripts/check-vectors.sh")).unwrap();
    assert_eq!(t.lines().next(), Some("#!/usr/bin/env bash"));
    let first = t
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty() && !l.starts_with('#'));
    assert_eq!(first, Some("set -euo pipefail"));
}
