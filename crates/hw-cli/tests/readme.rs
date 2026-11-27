// SPDX-License-Identifier: Apache-2.0

use hw_cli::demo::list;
use hw_cli::demo::transcript::known_gap_verdict;
use std::path::Path;

fn readme() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md"))
        .expect("README.md at the repository root")
}

#[test]
fn readme_lists_all_twelve_scenarios() {
    let text = readme();
    let registered = list();
    assert_eq!(registered.len(), 12);
    for n in 1..=12 {
        let id = format!("S{n}");
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("- **{id}: ")))
            .unwrap_or_else(|| panic!("no one-line entry for {id}"));
        // The entry carries the scenario's own title.
        let title = registered
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, t)| *t)
            .unwrap_or_else(|| panic!("{id} is not registered"));
        let lead = title.split(':').next().unwrap().to_lowercase();
        assert!(
            line.to_lowercase().contains(&lead),
            "the {id} entry does not carry its title {title:?}: {line}"
        );
    }
    // S12's verdict is the known-gap sentence.
    assert!(text.contains(&known_gap_verdict()));
}

/// Each PROTO section 13 item and the README phrase that states it.
const LIMITATIONS: [(&str, &str); 5] = [
    (
        "a single ordering operator with no fault tolerance",
        "single ordering operator with no fault tolerance",
    ),
    (
        "no root rotation or recovery",
        "no root key rotation or recovery",
    ),
    (
        "no payload confidentiality (every participant sees every contract)",
        "no payload confidentiality",
    ),
    (
        "no cross-domain reassignment",
        "no cross-domain reassignment",
    ),
    ("no formal security proof", "no formal security proof"),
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
    assert_eq!(items.len(), 5, "{items:?}");
    let keys: Vec<String> = LIMITATIONS.iter().map(|(k, _)| k.to_string()).collect();
    assert_eq!(keys, items);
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
    assert!(cite.contains("Post-Quantum Financial Ledgers at Contemporary Speed"));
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
    assert!(
        words
            .join(" ")
            .contains("Post-Quantum Financial Ledgers at Contemporary Speed")
    );
}
