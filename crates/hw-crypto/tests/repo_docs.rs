// SPDX-License-Identifier: Apache-2.0

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap()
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
        assert!(
            first == "Breaking: no" || first == "Breaking: yes",
            "entry {name}: {first:?}"
        );
        let n = body.iter().filter(|l| l.starts_with("Breaking:")).count();
        assert_eq!(n, 1, "entry {name}");
    }
}

#[test]
fn changelog_has_an_entry_for_0_1_0() {
    assert!(entries(&changelog()).iter().any(|(n, _)| n == "0.1.0"));
}

#[test]
fn breaking_changes_heading_only_under_a_breaking_yes_entry() {
    for (name, body) in entries(&changelog()) {
        if body.iter().any(|l| l == "### Breaking changes") {
            assert!(
                body.iter().any(|l| l == "Breaking: yes"),
                "entry {name} has a Breaking changes heading and is not breaking"
            );
        }
    }
}

#[test]
fn changelog_0_4_states_the_version_1_outcome_change() {
    let (_, body) = entries(&changelog())
        .into_iter()
        .find(|(n, _)| n == "0.4.0")
        .expect("a 0.4.0 entry");
    assert!(body.iter().any(|l| l == "Breaking: yes"));
    let at = body
        .iter()
        .position(|l| l == "### Breaking changes")
        .expect("a Breaking changes subsection");
    let section = body[at..].join("\n");
    assert!(section.contains("E_MALFORMED") && section.contains("E_ALGORITHM"));
    assert!(!body.join("\n").contains("rejection code unchanged"));
}

#[test]
fn changelog_0_4_names_nothing_unbuilt() {
    let (_, body) = entries(&changelog())
        .into_iter()
        .find(|(n, _)| n == "0.4.0")
        .expect("a 0.4.0 entry");
    let text = body.join("\n");
    assert!(!text.contains("not built"), "{text}");
    assert!(!text.contains("Not in this release"), "{text}");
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

/// The `(crate, version)` pairs of a spike report's `## Versions` table.
fn versions_table(report: &str) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    // The `## Versions` table: crate in column 1 (first word), version in column 2.
    let table = report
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
    pairs
}

#[test]
fn spike_versions_match_cargo_lock() {
    let spike = read("docs/spikes/P0-crypto-crates.md");
    let mut pairs = versions_table(&spike);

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

#[test]
fn spike_0_4_versions_match_cargo_lock() {
    let pairs = versions_table(&read("docs/spikes/P0-crypto-crates-0.4.md"));
    assert!(pairs.len() >= 4, "only {} pairs found", pairs.len());
    let lock = lock_pairs();
    for (name, version) in pairs {
        assert!(
            lock.iter().any(|(n, v)| *n == name && *v == version),
            "{name} {version} is not in Cargo.lock"
        );
    }
}

fn workflow() -> String {
    read(".github/workflows/preflight.yml")
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The text of every `run:` value, single-line or block scalar.
fn run_texts(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim_start();
        let t = t.strip_prefix("- ").unwrap_or(t);
        if let Some(rest) = t.strip_prefix("run:") {
            let rest = rest.trim();
            if rest == "|" || rest == ">" {
                let base = indent(lines[i]);
                let mut body = String::new();
                i += 1;
                while i < lines.len() && (lines[i].trim().is_empty() || indent(lines[i]) > base) {
                    body.push_str(lines[i]);
                    body.push('\n');
                    i += 1;
                }
                out.push(body);
                continue;
            }
            out.push(rest.to_string());
        }
        i += 1;
    }
    out
}

#[test]
fn workflow_on_has_exactly_workflow_dispatch() {
    let text = workflow();
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == "on:")
        .expect("an `on:` key");
    let keys: Vec<&str> = lines[at + 1..]
        .iter()
        .take_while(|l| l.trim().is_empty() || indent(l) > 0)
        .filter(|l| !l.trim().is_empty() && indent(l) == 2)
        .map(|l| l.trim())
        .collect();
    assert_eq!(keys, vec!["workflow_dispatch:"]);
}

#[test]
fn workflow_runs_preflight_and_no_other_check() {
    let text = workflow();
    assert_eq!(text.matches("./scripts/preflight.sh").count(), 1);
    let runs = run_texts(&text);
    assert!(runs.len() >= 2, "{runs:?}");
    for run in runs {
        for banned in ["cargo ", "docker ", "demo.sh", "bench.sh", "check-"] {
            assert!(!run.contains(banned), "run text contains {banned:?}: {run}");
        }
    }
}

#[test]
fn workflow_keeps_its_inputs_and_artifact_upload() {
    let text = workflow();
    for needle in [
        "scenarios:",
        "default: \"all\"",
        "bench:",
        "type: boolean",
        "timeout-minutes: 75",
        "concurrency:",
        "permissions:",
        "runs-on:",
        "rustup show",
        "actions/cache@",
        "actions/checkout@",
        "actions/upload-artifact@",
        "path: out/",
        "if: ${{ always() }}",
        "gh workflow run preflight.yml --ref <branch>",
    ] {
        assert!(text.contains(needle), "missing {needle:?}");
    }
}

#[test]
fn every_compose_file_forwards_every_config_key() {
    for file in [
        "deploy/compose.yaml",
        "deploy/compose.network.yaml",
        "deploy/compose.cnsa.yaml",
    ] {
        let text = read(file);
        for key in hw_types::config::Config::KEYS {
            let name = hw_types::config::Config::env_name(key);
            // The cnsa topology fixes one default, the profile; every other key is empty.
            let default = if file.ends_with("compose.cnsa.yaml") && *key == "algs.profile" {
                "cnsa"
            } else {
                ""
            };
            assert!(
                text.contains(&format!("  {name}: ${{{name}:-{default}}}")),
                "{file} does not forward {name} with the default {default:?}"
            );
        }
        assert!(
            text.contains("  HW_DEBUG_DROP: ${HW_DEBUG_DROP:-}"),
            "{file}"
        );
    }
    let network = read("deploy/compose.network.yaml");
    assert!(network.contains("  HW_DEBUG_REASSIGN_PAUSE: ${HW_DEBUG_REASSIGN_PAUSE:-}"));
}

/// The lines of one service of a compose file.
fn service<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let heading = format!("  {name}:");
    text.lines()
        .skip_while(|l| *l != heading)
        .skip(1)
        .take_while(|l| l.is_empty() || l.starts_with("    "))
        .collect()
}

#[test]
fn cnsa_compose_has_one_domain_and_three_participants() {
    let text = read("deploy/compose.cnsa.yaml");
    for name in [
        "sequencer",
        "participant-a",
        "participant-b",
        "participant-c",
        "demo",
    ] {
        assert!(
            text.contains(&format!("\n  {name}:\n")),
            "no service {name} in the cnsa file"
        );
    }
    // One domain: no per-domain sequencer.
    assert!(!text.contains("sequencer-coop"));
    let sequencer = service(&text, "sequencer");
    assert!(
        sequencer.contains(&"      - governance:/governance"),
        "the governance volume is mounted"
    );
    let demo = service(&text, "demo");
    assert!(demo.contains(&"      HW_GOVERNANCE_DIR: /governance"));
    // The profile is the only default the file fixes.
    assert!(text.contains("HW_ALGS_PROFILE: ${HW_ALGS_PROFILE:-cnsa}"));
}

/// What a scenario's `DOMAIN_SETTINGS` constant declares, read from its source (this
/// crate may not depend on the CLI): `label.KEY` to value. A string with `=` is a
/// setting of the label before it.
fn declared_domain_settings(id: &str) -> BTreeMap<String, String> {
    let source = read(&format!("crates/hw-cli/src/demo/{}.rs", id.to_lowercase()));
    let body = source
        .split_once("pub const DOMAIN_SETTINGS")
        .map(|(_, rest)| rest.split_once("= &[").map_or("", |(_, b)| b))
        .and_then(|b| b.split_once("\n];"))
        .map_or("", |(body, _)| body);
    let mut label = String::new();
    let mut out = BTreeMap::new();
    for literal in body.split('"').skip(1).step_by(2) {
        match literal.split_once('=') {
            Some((key, value)) => {
                out.insert(format!("{label}.{key}"), value.to_string());
            }
            None => label = literal.to_string(),
        }
    }
    out
}

/// What a compose override sets for each ordering service: `label.KEY` to value.
fn overridden_domain_settings(text: &str) -> BTreeMap<String, String> {
    let mut label = None;
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 2 {
            label = trimmed
                .strip_prefix("sequencer-")
                .and_then(|l| l.strip_suffix(':'));
        } else if indent >= 6
            && let Some(label) = label
            && let Some((key, value)) = trimmed.split_once(": ")
        {
            let value = value.trim_matches('"');
            out.insert(format!("{label}.{key}"), value.to_string());
        }
    }
    out
}

/// Every scenario's `DOMAIN_SETTINGS` equals the sequencer environments of its compose
/// override.
#[test]
fn domain_settings_match_their_compose_override() {
    let dir = root().join("deploy/scenarios");
    let mut compared = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".compose.yaml") else {
            continue;
        };
        let overridden = overridden_domain_settings(&read(&format!("deploy/scenarios/{name}")));
        assert!(!overridden.is_empty(), "{name} sets nothing for a domain");
        assert_eq!(declared_domain_settings(id), overridden, "{name}");
        compared.push(id.to_string());
    }
    // And no scenario declares settings that no override carries to compose.
    let sources = root().join("crates/hw-cli/src/demo");
    for entry in std::fs::read_dir(&sources).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".rs") else {
            continue;
        };
        let text = std::fs::read_to_string(entry.path()).unwrap();
        if text.contains("pub const DOMAIN_SETTINGS") {
            let id = stem.to_uppercase();
            assert!(compared.contains(&id), "{id} has no compose override");
        }
    }
    assert!(!compared.is_empty(), "no compose override was compared");
}

#[test]
fn network_compose_has_the_three_domains_and_three_participants() {
    let text = read("deploy/compose.network.yaml");
    for label in ["coop", "bank", "main"] {
        let sequencer = service(&text, &format!("sequencer-{label}"));
        for want in [
            format!("      HW_DOMAIN_LABEL: {label}"),
            format!("      - sequencer-{label}-data:/data"),
            format!("      - governance-{label}:/governance"),
        ] {
            assert!(sequencer.contains(&want.as_str()), "{label}: {want}");
        }
        let demo = service(&text, "demo");
        let mounted = format!("      - governance-{label}:/governance/{label}");
        assert!(demo.contains(&mounted.as_str()), "{mounted}");
    }
    for (participant, domains) in [
        ("a", vec!["coop", "main"]),
        ("b", vec!["bank", "main"]),
        ("c", vec!["main"]),
    ] {
        let block = service(&text, &format!("participant-{participant}"));
        let spec: Vec<String> = domains
            .iter()
            .map(|d| format!("{d}=http://sequencer-{d}:7000"))
            .collect();
        let want = format!("      HW_PARTICIPANT_DOMAINS: {}", spec.join(","));
        assert!(block.contains(&want.as_str()), "{participant}: {want}");
    }
    // Restarted when it stops itself (S17), and the pause is never switched on here.
    assert!(text.contains("  restart: on-failure"));
    assert!(!text.contains("HW_DEBUG_REASSIGN_PAUSE: \"1\""));
}

/// The three files of the explainer site.
const WALKTHROUGH: [&str; 3] = [
    "walkthrough/index.html",
    "walkthrough/app.js",
    "walkthrough/style.css",
];

/// Names of networks, companies and production ledgers the explainer site never uses.
const OUTSIDE_NAMES: [&str; 39] = [
    "algorand",
    "avalanche",
    "besu",
    "bitcoin",
    "broadridge",
    "canton",
    "cardano",
    "chainlink",
    "chips",
    "clearstream",
    "corda",
    "cosmos",
    "digital asset",
    "dtcc",
    "ethereum",
    "euroclear",
    "fedwire",
    "fireblocks",
    "fnality",
    "goldman",
    "hedera",
    "hyperledger",
    "jpmorgan",
    "kinexys",
    "mastercard",
    "onyx",
    "partior",
    "polkadot",
    "polygon",
    "quorum",
    "ripple",
    "solana",
    "stellar",
    "swift",
    "target2",
    "tezos",
    "visa",
    "xrp",
    "zcash",
];

/// Each live claim of `docs/CLAIMS.md`: id, then its claim text and value cells.
fn claim_rows() -> Vec<(String, String)> {
    read("docs/CLAIMS.md")
        .lines()
        .filter(|l| l.starts_with("| C-"))
        .filter_map(|l| {
            let cells: Vec<&str> = l.split('|').map(str::trim).collect();
            if cells[3].starts_with("superseded") {
                return None;
            }
            Some((cells[1].to_string(), format!("{} {}", cells[2], cells[4])))
        })
        .collect()
}

/// The numbers of a text as written: digit runs with their inner commas and points.
fn numbers(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.'))
        .map(|t| t.trim_matches(|c| c == ',' || c == '.'))
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// `(claim id, visible text)` of every element of `page` that carries `data-claim`.
fn data_claim_elements(page: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = page[from..].find("data-claim=\"") {
        let at = from + found;
        let id_start = at + "data-claim=\"".len();
        let id_end = id_start + page[id_start..].find('"').expect("a closing quote");
        let open = page[..at].rfind('<').expect("a tag before data-claim");
        let tag: String = page[open + 1..]
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        let body_start = id_end + page[id_end..].find('>').expect("an end of tag") + 1;
        let close = format!("</{tag}>");
        let body_end = body_start
            + page[body_start..]
                .find(&close)
                .unwrap_or_else(|| panic!("no {close} after data-claim"));
        let mut text = String::new();
        let mut in_tag = false;
        for c in page[body_start..body_end].chars() {
            match c {
                '<' => in_tag = true,
                '>' if in_tag => in_tag = false,
                _ if !in_tag => text.push(c),
                _ => {}
            }
        }
        out.push((page[id_start..id_end].to_string(), text));
        from = body_end;
    }
    out
}

#[test]
fn walkthrough_data_claims_exist_and_show_their_number() {
    let claims = claim_rows();
    assert!(!claims.is_empty(), "docs/CLAIMS.md holds no claims");
    for file in WALKTHROUGH {
        for (id, shown) in data_claim_elements(&read(file)) {
            let (_, text) = claims
                .iter()
                .find(|(c, _)| *c == id)
                .unwrap_or_else(|| panic!("{file}: {id} is not a live claim"));
            let wanted = numbers(&shown);
            assert!(
                !wanted.is_empty(),
                "{file}: {id} shows no number: {shown:?}"
            );
            let known = numbers(text);
            for n in wanted {
                assert!(known.contains(&n), "{file}: {id} does not state {n}");
            }
        }
    }
}

#[test]
fn walkthrough_has_no_retired_title_or_contemporary() {
    for file in WALKTHROUGH {
        let text = read(file).to_lowercase();
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for banned in ["post-quantum financial ledgers", "contemporary"] {
            assert!(!text.contains(banned), "{file} holds {banned:?}");
        }
    }
}

#[test]
fn walkthrough_names_no_network_company_or_production_ledger() {
    for file in WALKTHROUGH {
        let text = read(file).to_lowercase();
        let words: Vec<&str> = text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        assert!(!words.is_empty(), "{file} is empty");
        let joined = format!(" {} ", words.join(" "));
        for name in OUTSIDE_NAMES {
            assert!(
                !joined.contains(&format!(" {name} ")),
                "{file} names {name}"
            );
        }
    }
}

#[test]
fn walkthrough_has_at_least_one_data_claim() {
    let found = data_claim_elements(&read("walkthrough/index.html"));
    assert!(!found.is_empty(), "the explainer site cites no claim");
}
