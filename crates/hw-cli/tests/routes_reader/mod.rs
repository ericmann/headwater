// SPDX-License-Identifier: Apache-2.0

//! Reads the route declarations out of the three router sources, shared by the tests that
//! check `docs/api.md` and the guide against them.

use std::collections::BTreeSet;

/// The sections of the document and the routers they describe.
pub const SERVICES: [(&str, &str); 3] = [
    ("Sequencer", "crates/hw-sequencer/src/http.rs"),
    ("Participant", "crates/hw-participant/src/api.rs"),
    ("Adversary control API", "crates/hw-adversary/src/api.rs"),
];

const METHODS: [&str; 5] = ["get", "post", "put", "delete", "patch"];

/// `METHOD path` for every `.route("<path>", <methods>)` of a router source.
pub fn routes_of(source: &str) -> BTreeSet<String> {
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
