// SPDX-License-Identifier: Apache-2.0

//! `hw tour check`: the static half of the tour. It reads the storyboard, the claims
//! ledger and the protocol and reports every problem it finds, naming the scene.

use super::storyboard::{Placeholder, Show, Storyboard, parse};
use std::collections::BTreeMap;
use std::fmt;

/// The scene ids, in the order the storyboard must have them.
pub const SCENES: [&str; 9] = [
    "problem",
    "idea",
    "once",
    "time",
    "authority",
    "quantum-day",
    "adversary",
    "limits",
    "run-it",
];

/// The narration's total length, in words, with each placeholder counted as one.
pub const MIN_WORDS: usize = 450;
pub const MAX_WORDS: usize = 600;

/// What a storyboard is checked against.
pub struct Context<'a> {
    /// `docs/CLAIMS.md`.
    pub claims_md: &'a str,
    /// `docs/protocol.md`.
    pub protocol_md: &'a str,
    /// Every registered scenario assertion id.
    pub assertions: &'a [&'a str],
    /// Every registered scenario id.
    pub scenarios: &'a [&'a str],
}

/// One thing wrong, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// A scene id, or `storyboard` for what belongs to no scene.
    pub scene: String,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.scene, self.message)
    }
}

fn problem(scene: &str, message: impl Into<String>) -> Problem {
    Problem {
        scene: scene.to_string(),
        message: message.into(),
    }
}

/// Claim id to its value cell, for every row of the ledger.
pub fn claim_values(claims_md: &str) -> BTreeMap<String, String> {
    claims_md
        .lines()
        .filter(|l| l.starts_with("| C-"))
        .filter_map(|l| {
            let cells: Vec<&str> = l.trim().trim_matches('|').split('|').collect();
            (cells.len() >= 4).then(|| (cells[0].trim().to_string(), cells[3].trim().to_string()))
        })
        .collect()
}

/// The words of a narration, a placeholder being one word.
pub fn words(narration: &str) -> usize {
    narration.split_whitespace().count()
}

/// The `{name}` placeholders a narration uses, in order, and any brace left unclosed.
fn placeholders_in(narration: &str) -> (Vec<String>, bool) {
    let mut names = Vec::new();
    let mut rest = narration;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            return (names, true);
        };
        names.push(after[..close].to_string());
        rest = &after[close + 1..];
    }
    (names, rest.contains('}'))
}

/// Whether `key` is in the grammar of `crate::benchkeys`: its section, the number of
/// identifiers that section's rows carry, and one of that section's values.
pub fn bench_key_in_grammar(key: &str) -> bool {
    let parts: Vec<&str> = key.split('.').collect();
    if parts.iter().any(|p| p.is_empty()) {
        return false;
    }
    let (section, rest) = match parts.split_first() {
        Some((s, r)) => (*s, r),
        None => return false,
    };
    if section == "machine" {
        return rest.len() == 1;
    }
    // A key about a domain of the `cnsa` profile has the profile as one more segment.
    const PROFILE_TOTALS: [&str; 4] = [
        "attestation_bytes",
        "sealed2_overhead_bytes",
        "evidence_bytes",
        "genesis2_bytes",
    ];
    let profiled = rest.first() == Some(&"cnsa")
        && ["sizes", "reassign_sizes", "inprocess", "e2e"].contains(&section);
    // `primitives.kem.<set>.<operation>_us` names a sealing set, not a scheme and a sign.
    if section == "primitives" && rest.first() == Some(&"kem") {
        return rest.len() == 3 && ["encapsulate_us", "decapsulate_us"].contains(&rest[2]);
    }
    if profiled && section == "sizes" && rest.len() == 2 && PROFILE_TOTALS.contains(&rest[1]) {
        return true;
    }
    let (ids, values): (usize, &[&str]) = match section {
        "sizes" => (1, &["authorization_bytes", "core_bytes", "envelope_bytes"]),
        "reassign_sizes" => (
            1,
            &[
                "domain_link_bytes",
                "unassign_bytes",
                "evidence_1_bytes",
                "evidence_16_bytes",
                "evidence_256_bytes",
                "assign_bytes",
                "reclaim_bytes",
                "assign_attestation_share_ppm",
            ],
        ),
        "accumulating" => (1, &["create_bytes", "envelope_bytes", "wall_ms"]),
        "domains" => (1, &["tps"]),
        "reassign" => (1, &["round_trips_per_second", "p50_ms", "p99_ms"]),
        "schemes" => (1, &["pk_bytes", "sig_bytes"]),
        "primitives" => (2, &["median_ns", "p99_ns"]),
        "inprocess" => (1, &["apply_per_second"]),
        "e2e" => (1, &["tps", "p50_ms", "p99_ms"]),
        "lane_sweep" => (2, &["tps_per_party", "reanchors"]),
        "derivation" => (1, &["keys_per_second"]),
        "delegations" => (
            1,
            &["delegation_bytes", "verify_median_ns", "verify_p99_ns"],
        ),
        "storage" => (1, &["bytes_per_day"]),
        "merkle" => (1, &["extra_bytes"]),
        _ => return false,
    };
    let ids = ids + usize::from(profiled);
    if rest.len() != ids + 1 || !values.contains(&rest[ids]) {
        return false;
    }
    section != "primitives" || ["sign", "verify"].contains(&rest[1])
}

/// Whether `file` has a section numbered `section` (a heading `## 13. ...` or `### 4.1 ...`).
fn has_section(file_text: &str, section: &str) -> bool {
    file_text.lines().filter(|l| l.starts_with('#')).any(|l| {
        l.trim_start_matches('#')
            .split_whitespace()
            .next()
            .is_some_and(|n| n.trim_end_matches('.') == section)
    })
}

fn check_scene_list(board: &Storyboard, out: &mut Vec<Problem>) {
    let ids: Vec<&str> = board.scenes.iter().map(|s| s.id.as_str()).collect();
    if ids != SCENES {
        let missing: Vec<&str> = SCENES
            .iter()
            .copied()
            .filter(|s| !ids.contains(s))
            .collect();
        let name = missing.first().copied().unwrap_or("storyboard");
        out.push(problem(
            name,
            format!(
                "the scenes must be {} in that order; the file has {}",
                SCENES.join(", "),
                ids.join(", ")
            ),
        ));
    }
}

fn check_placeholders(
    board: &Storyboard,
    ctx: &Context,
    claims: &BTreeMap<String, String>,
    out: &mut Vec<Problem>,
) {
    for (name, p) in &board.placeholders {
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            out.push(problem(
                "storyboard",
                format!("placeholder name {name:?} must be lowercase letters and underscores"),
            ));
        }
        match p {
            Placeholder::Claim(id) => match claims.get(id) {
                None => out.push(problem(
                    "storyboard",
                    format!("placeholder {name} names unknown claim {id}"),
                )),
                Some(v) if v.is_empty() => out.push(problem(
                    "storyboard",
                    format!("placeholder {name}: claim {id} has no value"),
                )),
                Some(_) => {}
            },
            Placeholder::Measured { scenario, measured } => {
                if !ctx.scenarios.contains(&scenario.as_str()) {
                    out.push(problem(
                        "storyboard",
                        format!("placeholder {name} names unknown scenario {scenario}"),
                    ));
                }
                if measured.is_empty() {
                    out.push(problem(
                        "storyboard",
                        format!("placeholder {name} names no measurement"),
                    ));
                }
            }
        }
    }
}

fn check_scene(
    scene: &super::storyboard::Scene,
    board: &Storyboard,
    ctx: &Context,
    claims: &BTreeMap<String, String>,
    out: &mut Vec<Problem>,
) {
    let id = scene.id.as_str();
    if scene.narration.chars().any(|c| c.is_ascii_digit()) {
        out.push(problem(id, "the narration holds a digit"));
    }
    if scene.narration.to_lowercase().contains("qubit") {
        out.push(problem(id, "the narration gives a qubit estimate"));
    }
    let (used, unbalanced) = placeholders_in(&scene.narration);
    if unbalanced {
        out.push(problem(id, "the narration has an unclosed or stray brace"));
    }
    for name in used {
        if !name.chars().any(|c| c.is_ascii_digit()) && !board.placeholders.contains_key(&name) {
            out.push(problem(
                id,
                format!("placeholder {{{name}}} is not declared"),
            ));
        }
    }
    for c in &scene.claims {
        if !claims.contains_key(c) {
            out.push(problem(id, format!("unknown claim {c}")));
        }
    }
    for show in &scene.shows {
        match show {
            Show::Transcript(a) => {
                if !ctx.assertions.contains(&a.as_str()) {
                    out.push(problem(id, format!("{a} is not a registered assertion id")));
                }
            }
            Show::Bench(k) => {
                if !bench_key_in_grammar(k) {
                    out.push(problem(id, format!("{k} is not a benchmark key")));
                }
            }
            Show::File { file, section } => {
                if file != "docs/protocol.md" {
                    out.push(problem(id, format!("sections of {file} cannot be checked")));
                } else if !has_section(ctx.protocol_md, section) {
                    out.push(problem(id, format!("{file} has no section {section}")));
                }
            }
        }
    }
}

/// Every problem in `storyboard_text`; empty when it passes.
pub fn check(storyboard_text: &str, ctx: &Context) -> Vec<Problem> {
    let board = match parse(storyboard_text) {
        Ok(b) => b,
        Err(e) => return vec![problem("storyboard", e)],
    };
    let claims = claim_values(ctx.claims_md);
    let mut out = Vec::new();
    check_scene_list(&board, &mut out);
    check_placeholders(&board, ctx, &claims, &mut out);
    for scene in &board.scenes {
        check_scene(scene, &board, ctx, &claims, &mut out);
    }
    let total: usize = board.scenes.iter().map(|s| words(&s.narration)).sum();
    if !(MIN_WORDS..=MAX_WORDS).contains(&total) {
        out.push(problem(
            "storyboard",
            format!("the narration is {total} words; it must be {MIN_WORDS} to {MAX_WORDS}"),
        ));
    }
    out
}
