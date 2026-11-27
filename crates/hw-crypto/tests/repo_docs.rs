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

fn lock_pairs() -> Vec<(String, String)> {
    let v: toml::Value = read("Cargo.lock").parse().unwrap();
    v["package"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_string(),
                p["version"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn spike_versions_match_cargo_lock() {
    let spike = read("docs/spikes/P0-crypto-crates.md");
    let mut pairs: Vec<(String, String)> = Vec::new();

    // The `## Versions` table: crate in column 1 (first word), version in column 2.
    let table = spike
        .split("## Versions")
        .nth(1)
        .expect("a Versions section")
        .split("\n## ")
        .next()
        .unwrap();
    for line in table.lines().filter(|l| l.starts_with('|')) {
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        let name = cols[1].split_whitespace().next().unwrap_or("");
        let version = cols[2].trim_start_matches('=');
        if name.is_empty() || name == "Crate" || name.starts_with('-') {
            continue;
        }
        pairs.push((name.to_string(), version.to_string()));
    }

    // The sentence of Question 4 naming the service crates.
    let q4 = spike
        .split("## Question 4")
        .nth(1)
        .expect("a Question 4 section")
        .split("\n## ")
        .next()
        .unwrap();
    // Skip the rest of the heading line, which also names the crates.
    let body = q4.split_once('\n').map_or("", |(_, rest)| rest);
    let tokens: Vec<&str> = body.split_whitespace().collect();
    for name in ["axum", "tokio", "ureq", "serde_json"] {
        let at = tokens
            .iter()
            .position(|t| t.trim_start_matches('(') == name)
            .unwrap_or_else(|| panic!("Question 4 does not name {name}"));
        let version = tokens[at + 1].trim_matches(|c| c == ',' || c == '.' || c == ')' || c == '(');
        pairs.push((name.to_string(), version.to_string()));
    }

    assert!(pairs.len() >= 10, "only {} pairs found", pairs.len());
    let lock = lock_pairs();
    for (name, version) in pairs {
        assert!(
            lock.iter().any(|(n, v)| *n == name && *v == version),
            "{name} {version} is not in Cargo.lock"
        );
    }
}
