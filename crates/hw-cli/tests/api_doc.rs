// SPDX-License-Identifier: Apache-2.0

//! `docs/api.md` against the routers: every route the three router files declare is a
//! `### <METHOD> <path>` heading, and every heading is a route.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap()
}

/// The sections of the document and the routers they describe.
const SERVICES: [(&str, &str); 3] = [
    ("Sequencer", "crates/hw-sequencer/src/http.rs"),
    ("Participant", "crates/hw-participant/src/api.rs"),
    ("Adversary control API", "crates/hw-adversary/src/api.rs"),
];

const METHODS: [&str; 5] = ["get", "post", "put", "delete", "patch"];

/// `METHOD path` for every `.route("<path>", <methods>)` of a router source.
fn routes_of(source: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = source;
    while let Some(at) = rest.find(".route(\"") {
        rest = &rest[at + ".route(\"".len()..];
        let Some(end) = rest.find('"') else { break };
        let path = rest[..end].to_string();
        // The method handlers are up to the closing parenthesis of the `.route(` call, which
        // is on the same line in these routers.
        let line = rest[end..].lines().next().unwrap_or("");
        let mut found = false;
        for m in METHODS {
            if line.contains(&format!("{m}(")) {
                out.insert(format!("{} {path}", m.to_uppercase()));
                found = true;
            }
        }
        assert!(found, "no method found for {path}: {line}");
    }
    out
}

/// The `### ` headings of one `## ` section of the document, as `METHOD path`.
fn headings_of(doc: &str, section: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut inside = false;
    for line in doc.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            inside = title.trim() == section;
        } else if inside && let Some(h) = line.strip_prefix("### ") {
            out.insert(h.trim().to_string());
        }
    }
    out
}

/// The text of one `### ` heading's part of the document.
fn body_of<'a>(doc: &'a str, heading: &str) -> &'a str {
    let marker = format!("\n### {heading}\n");
    let start = doc
        .find(&marker)
        .unwrap_or_else(|| panic!("no heading {heading}"))
        + marker.len();
    let end = doc[start..]
        .find("\n## ")
        .into_iter()
        .chain(doc[start..].find("\n### "))
        .min()
        .map_or(doc.len(), |i| start + i);
    &doc[start..end]
}

#[test]
fn every_route_in_the_routers_is_documented() {
    let doc = read("docs/api.md");
    for (section, file) in SERVICES {
        let documented = headings_of(&doc, section);
        for route in routes_of(&read(file)) {
            assert!(
                documented.contains(&route),
                "{route} ({file}) has no `### {route}` heading in the {section} section"
            );
        }
    }
}

#[test]
fn every_documented_route_exists_in_a_router() {
    let doc = read("docs/api.md");
    for (section, file) in SERVICES {
        let routes = routes_of(&read(file));
        for heading in headings_of(&doc, section) {
            assert!(
                routes.contains(&heading),
                "`### {heading}` in the {section} section is not a route of {file}"
            );
        }
    }
    // The tap declares no routes: its two headings name the methods it forwards.
    let tap = headings_of(&doc, "Adversary forwarding tap");
    assert_eq!(
        tap,
        BTreeSet::from(["GET /{path}".to_string(), "POST /{path}".to_string()])
    );
    let tap_source = read("crates/hw-adversary/src/tap.rs");
    assert!(tap_source.contains(".fallback(forward)"));
    assert!(!tap_source.contains(".route("));
}

#[test]
fn optional_lane_and_command_fields_are_documented() {
    let doc = read("docs/api.md");
    let lanes = body_of(&doc, "POST /v1/parties/{id}/lanes");
    for field in [
        "kind",
        "count",
        "scope",
        "alg",
        "not_before",
        "not_after",
        "supersedes",
    ] {
        assert!(
            lanes.contains(&format!("| `{field}` |")),
            "lanes field {field}"
        );
    }
    let commands = body_of(&doc, "POST /v1/commands");
    for field in [
        "command_hex",
        "co_authorizations",
        "lane",
        "submission_id",
        "max_sequencing_time",
    ] {
        assert!(
            commands.contains(&format!("| `{field}` |")),
            "commands field {field}"
        );
    }
    let submissions = body_of(&doc, "GET /v1/submissions/{id}");
    assert!(submissions.contains("| `resubmitted_as` |"));
    // Each of those optional fields is optional where it says so.
    assert!(lanes.lines().filter(|l| l.contains("| optional |")).count() >= 7);
    // Every field the handlers read is in the document: the lane request parser's keys.
    let api = read("crates/hw-participant/src/api.rs");
    for key in [
        "kind",
        "count",
        "scope",
        "alg",
        "not_before",
        "not_after",
        "supersedes",
    ] {
        assert!(
            api.contains(&format!("\"{key}\"")),
            "{key} is read by the handler"
        );
    }
}

#[test]
fn debug_routes_name_their_switch() {
    let doc = read("docs/api.md");
    let debug: Vec<(&str, &str)> = vec![
        ("GET /debug/queue", "HW_DEBUG_QUEUE"),
        ("POST /debug/insert-front", "HW_DEBUG_QUEUE"),
        ("GET /debug/held", "HW_DEBUG_DROP"),
    ];
    for (heading, switch) in debug {
        let body = body_of(&doc, heading);
        assert!(body.contains(switch), "{heading} does not name {switch}");
        assert!(
            body.contains("404"),
            "{heading} does not say what it answers without the switch"
        );
    }
    // Every `/debug/` route of the routers is one of them.
    for (_, file) in SERVICES {
        for route in routes_of(&read(file)) {
            if route.contains(" /debug/") {
                assert!(
                    [
                        "GET /debug/queue",
                        "POST /debug/insert-front",
                        "GET /debug/held"
                    ]
                    .contains(&route.as_str()),
                    "{route}"
                );
            }
        }
    }
}

#[test]
fn at_least_twenty_routes_were_found() {
    let total: usize = SERVICES
        .iter()
        .map(|(_, file)| routes_of(&read(file)).len())
        .sum();
    assert!(total >= 20, "only {total} routes were found");
    // The parser sees a two-method route as two routes.
    let participant = routes_of(&read("crates/hw-participant/src/api.rs"));
    assert!(participant.contains("POST /v1/parties/{id}/lanes"));
    assert!(participant.contains("GET /v1/parties/{id}/lanes"));
}

#[test]
fn headings_hold_no_working_name_and_the_document_names_no_outside_system() {
    let doc = read("docs/api.md");
    for line in doc.lines().filter(|l| l.starts_with('#')) {
        assert!(!line.to_lowercase().contains("headwater"), "{line}");
    }
    let lower = doc.to_lowercase();
    for word in ["bitcoin", "ethereum", "blockchain", "production ledger"] {
        assert!(!lower.contains(word), "{word}");
    }
}
