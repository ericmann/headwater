// SPDX-License-Identifier: Apache-2.0

use hw_cli::demo::list;
use hw_cli::demo::transcript::{known_gap_verdict, known_limitation_verdict};
use std::path::Path;

const PAPER_TITLE: &str =
    "Headwater: Post-Quantum Roots of Trust for Federated Ledgers at Classical Speed";

fn readme() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md"))
        .expect("README.md at the repository root")
}

#[test]
fn readme_lists_every_registered_scenario() {
    let text = readme();
    let registered = list();
    assert!(registered.len() >= 12);
    for (id, title, _) in registered {
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("- **{id}: ")))
            .unwrap_or_else(|| panic!("no one-line entry for {id}"));
        // The entry carries the scenario's own title.
        let lead = title.split(':').next().unwrap().to_lowercase();
        assert!(
            line.to_lowercase().contains(&lead),
            "the {id} entry does not carry its title {title:?}: {line}"
        );
    }
    // S12's verdict is the known-gap sentence.
    assert!(text.contains(&known_gap_verdict()));
    // S21's is the known-limitation sentence.
    assert!(text.contains(&known_limitation_verdict()));
}

/// Each PROTO section 13 item and the README phrase that states it.
const LIMITATIONS: [(&str, &str); 10] = [
    (
        "a single ordering operator per domain with no fault tolerance",
        "single ordering operator per domain with no fault tolerance",
    ),
    (
        "no root rotation or recovery",
        "no root key rotation or recovery",
    ),
    (
        "no payload confidentiality (every participant of a domain sees every contract on it)",
        "no payload confidentiality",
    ),
    (
        "no way to verify a peer domain's history beyond its ordering attestation (section 14.3)",
        "no way to verify a peer domain's history",
    ),
    (
        "no recovery for a contract left in transit by an unlinked or unavailable target (section 15.5)",
        "no recovery for a contract left in transit",
    ),
    (
        "no rotation of a domain's ordering key",
        "no rotation of a domain's ordering key",
    ),
    (
        "no pruning of reassignment bookkeeping",
        "no pruning of reassignment bookkeeping",
    ),
    ("no formal security proof", "no formal security proof"),
    (
        "a hash `H` fixed at 256 bits whatever the profile, so identifiers and commitments do not reach the hash strength the CNSA suites name",
        "fixed at 256 bits whatever the profile",
    ),
    (
        "an algorithm sunset on a target domain that does not look at which classical algorithm authorized an unassignment elsewhere (section 16)",
        "does not look at which classical algorithm authorized an unassignment",
    ),
];

fn protocol_section_13_items() -> Vec<String> {
    let proto = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/protocol.md"),
    )
    .unwrap();
    let section = proto
        .split("## 13.")
        .nth(1)
        .expect("PROTO section 13")
        .split("\n## ")
        .next()
        .unwrap();
    let list = section.split_once(':').expect("a colon before the list").1;
    let list = list.split(". Each").next().unwrap();
    list.split(';')
        .map(|i| i.trim().trim_end_matches('.').to_string())
        .collect()
}

fn limitations_section() -> String {
    let text = readme();
    let after = text
        .split("\n## Limitations")
        .nth(1)
        .expect("README has a Limitations section");
    after.split("\n## ").next().unwrap().to_lowercase()
}

#[test]
fn readme_limitation_table_covers_protocol_section_13_exactly() {
    let items = protocol_section_13_items();
    assert_eq!(items.len(), 10, "{items:?}");
    let mut keys: Vec<String> = LIMITATIONS.iter().map(|(k, _)| k.to_string()).collect();
    keys.sort();
    let mut want = items;
    want.sort();
    assert_eq!(keys, want);
}

#[test]
fn readme_states_every_protocol_section_13_limitation() {
    let section = limitations_section();
    for (item, phrase) in LIMITATIONS {
        assert!(
            section.contains(phrase),
            "limitation {item:?} is not stated as {phrase:?} in the Limitations section"
        );
    }
    // And the two the scenarios add.
    assert!(section.contains("pipelining residual window"));
    assert!(section.contains("dishonest-operator gap"));
}

#[test]
fn readme_names_the_three_commands() {
    let text = readme();
    for cmd in [
        "docker compose -f deploy/compose.yaml up",
        "./scripts/demo.sh all",
        "./scripts/bench.sh",
    ] {
        assert!(text.contains(cmd), "missing command: {cmd}");
    }
}

#[test]
fn readme_has_citation_and_license_sections() {
    let text = readme();
    assert!(text.lines().any(|l| l == "## How to cite"));
    assert!(text.lines().any(|l| l == "## License"));
    let cite = text.split("## How to cite").nth(1).unwrap();
    // The paper's title is fixed.
    assert!(cite.contains(PAPER_TITLE));
    assert!(cite.contains("Eric Mann"));
    assert!(cite.contains("github.com/ericmann/headwater"));
    let license = text.split("## License").nth(1).unwrap();
    for word in ["Apache-2.0", "LICENSE", "NOTICE"] {
        assert!(license.contains(word), "license section lacks {word}");
    }
    // The white paper named in NOTICE is the one cited.
    let notice =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../NOTICE"))
            .unwrap();
    // NOTICE wraps its lines, so compare words.
    let words: Vec<&str> = notice.split_whitespace().collect();
    let notice = words.join(" ");
    assert!(notice.contains(PAPER_TITLE));
    assert!(notice.contains("by Eric Mann"));
}

/// What stays in a line once the things that are allowed to hold digits are removed.
fn without_allowed_digits(line: &str) -> String {
    let mut out = String::new();
    let mut in_code = false;
    for part in line.split('`') {
        if !in_code {
            out.push_str(part);
            out.push(' ');
        }
        in_code = !in_code;
    }
    let mut words: Vec<String> = Vec::new();
    let tokens: Vec<&str> = out.split_whitespace().collect();
    let mut i = 0;
    while i < tokens.len() {
        let tok = tokens[i].trim_matches(|c: char| ",.;:()[]*<>!-".contains(c));
        let bare = tok.trim_start_matches('S').trim_start_matches('C');
        let scenario =
            tok.starts_with('S') && !bare.is_empty() && bare.chars().all(|c| c.is_ascii_digit());
        let claim = tok.starts_with("C-") && tok[2..].chars().all(|c| c.is_ascii_digit());
        let version = !tok.is_empty()
            && tok.chars().all(|c| c.is_ascii_digit() || c == '.')
            && tok.contains('.')
            && tok.chars().filter(|c| *c == '.').count() <= 2;
        let section_ref = matches!(
            tokens[i]
                .to_lowercase()
                .trim_matches(|c: char| !c.is_alphanumeric()),
            "section" | "sections" | "§"
        ) && tokens
            .get(i + 1)
            .is_some_and(|n| n.chars().any(|c| c.is_ascii_digit()));
        let standard = matches!(tok, "FIPS" | "RFC")
            && tokens
                .get(i + 1)
                .is_some_and(|n| n.chars().any(|c| c.is_ascii_digit()));
        if section_ref || standard {
            i += 2;
            continue;
        }
        if tok.starts_with("Apache-2") || scenario || claim || version {
            i += 1;
            continue;
        }
        words.push(tokens[i].to_string());
        i += 1;
    }
    words.join(" ")
}

/// The claim ids a line names, from a trailing `<!-- claim: C-01, C-02 -->`.
fn claim_ids(line: &str) -> Vec<String> {
    let Some(rest) = line.split("<!-- claim:").nth(1) else {
        return Vec::new();
    };
    rest.split("-->")
        .next()
        .unwrap_or("")
        .split(',')
        .map(|s| s.trim().to_string())
        .collect()
}

fn existing_claim_ids() -> Vec<String> {
    let doc =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/CLAIMS.md"))
            .unwrap();
    doc.lines()
        .filter(|l| l.starts_with("| C-"))
        .map(|l| {
            l.trim_start_matches("| ")
                .split(' ')
                .next()
                .unwrap()
                .to_string()
        })
        .collect()
}

#[test]
fn readme_number_lines_carry_existing_claim_ids() {
    let existing = existing_claim_ids();
    assert!(!existing.is_empty());
    let mut fenced = false;
    let mut checked = 0;
    for line in readme().lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let ids = claim_ids(line);
        let prose = line.split("<!--").next().unwrap();
        // Link targets are file names, not prose.
        let mut prose = prose.to_string();
        while let Some(at) = prose.find("](") {
            let end = prose[at..].find(')').map_or(prose.len(), |e| at + e + 1);
            prose.replace_range(at..end, "]");
        }
        let stripped = without_allowed_digits(&prose);
        let has_digit = stripped.chars().any(|c| c.is_ascii_digit());
        if has_digit {
            checked += 1;
            assert!(!ids.is_empty(), "a number without a claim id: {line}");
        }
        for id in ids {
            assert!(
                existing.contains(&id),
                "{id} is not in docs/CLAIMS.md: {line}"
            );
        }
    }
    assert!(
        checked >= 1,
        "the README states at least one measured number"
    );
}

#[test]
fn readme_links_to_the_claims_ledger() {
    let text = readme();
    assert!(text.contains("](docs/CLAIMS.md)"));
    assert!(text.lines().any(|l| l == "## What is claimed"));
    let lower = text.to_lowercase();
    for word in ["bitcoin", "ethereum", "blockchain"] {
        assert!(!lower.contains(word), "{word}");
    }
}

#[test]
fn readme_links_to_the_guide_in_its_first_screen() {
    let text = readme();
    let first: Vec<&str> = text.lines().take(20).collect();
    assert!(
        first.iter().any(|l| l.contains("](docs/guide/README.md")),
        "no link to docs/guide/README.md in the first twenty lines"
    );
}

#[test]
fn readme_describes_the_network_topology_and_s18() {
    let text = readme();
    let section = text
        .split("\n## The network of domains")
        .nth(1)
        .expect("README describes the network")
        .split("\n## ")
        .next()
        .unwrap();
    // Three domains, three participants, links set by the demo runner.
    for phrase in [
        "`coop`",
        "`bank`",
        "`main`",
        "| a |",
        "| b |",
        "| c |",
        "federated",
        "demo runner sets the links",
        "deploy/compose.network.yaml",
        "./scripts/demo.sh S18",
    ] {
        assert!(
            section.contains(phrase),
            "the network section lacks {phrase}"
        );
    }
    // The walk-through names commands `hw` has.
    for command in [
        "hw link --domain",
        "hw links --participant",
        "hw party registration",
        "hw register --participant",
        "hw reassign --participant",
        "hw reassignments --participant",
        "down -v",
    ] {
        assert!(
            section.contains(command),
            "the walk-through lacks {command}"
        );
    }
    // The compose file really has the topology the table states.
    let compose = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/compose.network.yaml"),
    )
    .unwrap();
    for follows in [
        "HW_PARTICIPANT_DOMAINS: coop=http://sequencer-coop:7000,main=",
        "HW_PARTICIPANT_DOMAINS: bank=http://sequencer-bank:7000,main=",
        "HW_PARTICIPANT_DOMAINS: main=",
    ] {
        assert!(compose.contains(follows), "{follows}");
    }
}

#[test]
fn readme_has_a_profiles_section_with_the_h_sentence() {
    let text = readme();
    let section = text
        .split("\n## Profiles")
        .nth(1)
        .expect("the README has a Profiles section")
        .split("\n## ")
        .next()
        .unwrap();
    // The two profiles, in words, and what the second one is aligned with.
    for word in [
        "`default`",
        "`cnsa`",
        "follows the CNSA suites' signature and key-establishment choices",
    ] {
        assert!(
            section.contains(word),
            "the Profiles section lacks {word:?}"
        );
    }
    // The hash does not change with the profile.
    assert!(
        section.contains("`H` stays `SHA3-256` with 32-byte outputs under every profile"),
        "{section}"
    );
    // The headline rows each carry a claim id, and no compliance is claimed.
    let lines: Vec<&str> = section
        .lines()
        .filter(|l| l.contains("<!-- claim:"))
        .collect();
    assert!(lines.len() >= 4, "{lines:?}");
    for l in text.lines() {
        let lower = l.to_lowercase();
        assert!(
            !lower.contains("cnsa compliant") && !lower.contains("cnsa 2.0 compliant"),
            "{l}"
        );
    }
}
