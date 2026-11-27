// SPDX-License-Identifier: Apache-2.0

use std::path::Path;

fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(p).unwrap()
}

fn changelog() -> String {
    read("CHANGELOG.md")
}

fn workspace_version() -> String {
    let v: toml::Value = read("Cargo.toml").parse().unwrap();
    v["workspace"]["package"]["version"]
        .as_str()
        .unwrap()
        .to_string()
}

fn entries(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## [") {
            out.push((rest.trim_end_matches(']').to_string(), Vec::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push(line.to_string());
        }
    }
    out
}

#[test]
fn changelog_newest_entry_is_the_workspace_version() {
    let e = entries(&changelog());
    assert_eq!(e[0].0, workspace_version());
}

#[test]
fn changelog_entries_each_carry_one_breaking_line() {
    let e = entries(&changelog());
    assert!(!e.is_empty());
    for (name, body) in e {
        let first = body.iter().find(|l| !l.trim().is_empty()).unwrap();
        assert_eq!(first, "Breaking: no", "entry {name}");
        let n = body.iter().filter(|l| l.starts_with("Breaking:")).count();
        assert_eq!(n, 1, "entry {name}");
    }
}

#[test]
fn changelog_has_an_entry_for_0_1_0() {
    assert!(entries(&changelog()).iter().any(|(n, _)| n == "0.1.0"));
}

#[test]
fn changelog_has_no_breaking_changes_heading() {
    assert!(!changelog().contains("### Breaking changes"));
}
