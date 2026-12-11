// SPDX-License-Identifier: Apache-2.0

//! `hw tour check`: the committed storyboard passes, and each rule of the check has a
//! fixture that breaks it.

use hw_cli::demo::registered;
use hw_cli::tour::check::{
    Context, MAX_WORDS, MIN_WORDS, Problem, SCENES, bench_key_in_grammar, check, claim_values,
    words,
};
use hw_cli::tour::storyboard::{Placeholder, Show, Storyboard, parse};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn storyboard_text() -> String {
    read("docs/video/storyboard.toml")
}

fn board() -> Storyboard {
    parse(&storyboard_text()).expect("the committed storyboard parses")
}

fn run_check(text: &str) -> Vec<Problem> {
    let claims = read("docs/CLAIMS.md");
    let protocol = read("docs/protocol.md");
    let registered = registered();
    let scenarios: Vec<&str> = registered.iter().map(|s| s.id).collect();
    let assertions: Vec<&str> = registered
        .iter()
        .flat_map(|s| s.assertions.iter().copied())
        .collect();
    check(
        text,
        &Context {
            claims_md: &claims,
            protocol_md: &protocol,
            assertions: &assertions,
            scenarios: &scenarios,
        },
    )
}

/// The committed text with `from` replaced by `to`, which must occur.
fn broken(from: &str, to: &str) -> String {
    let text = storyboard_text();
    assert!(text.contains(from), "the storyboard has no {from:?}");
    text.replacen(from, to, 1)
}

#[test]
fn the_committed_storyboard_passes_the_static_check() {
    let problems = run_check(&storyboard_text());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn nine_scenes_in_the_prescribed_order() {
    let ids: Vec<String> = board().scenes.iter().map(|s| s.id.clone()).collect();
    assert_eq!(ids, SCENES);
    for scene in board().scenes {
        assert!(!scene.title.is_empty(), "{}", scene.id);
        assert!(!scene.claims.is_empty(), "{} relies on no claim", scene.id);
        assert!(!scene.shows.is_empty(), "{} shows nothing", scene.id);
    }
}

#[test]
fn narration_is_450_to_600_words() {
    let total: usize = board().scenes.iter().map(|s| words(&s.narration)).sum();
    assert!((MIN_WORDS..=MAX_WORDS).contains(&total), "{total} words");
    assert_eq!((MIN_WORDS, MAX_WORDS), (450, 600));
}

#[test]
fn narration_has_no_digit_and_no_qubit_estimate() {
    for scene in board().scenes {
        assert!(
            !scene.narration.chars().any(|c| c.is_ascii_digit()),
            "{} has a digit",
            scene.id
        );
        assert!(
            !scene.narration.to_lowercase().contains("qubit"),
            "{}",
            scene.id
        );
        assert!(!scene.narration.contains('\n'), "{}", scene.id);
    }
}

#[test]
fn every_placeholder_is_declared_and_digit_free() {
    let board = board();
    for (name, p) in &board.placeholders {
        assert!(
            !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "{name}"
        );
        match p {
            Placeholder::Claim(id) => {
                let values = claim_values(&read("docs/CLAIMS.md"));
                assert!(!values[id].is_empty(), "{name}: claim {id} has no value");
            }
            Placeholder::Measured { scenario, .. } => {
                assert!(registered().iter().any(|s| s.id == scenario));
            }
        }
    }
    for scene in &board.scenes {
        let mut rest = scene.narration.as_str();
        while let Some(open) = rest.find('{') {
            let close = rest[open..].find('}').expect("a closed brace") + open;
            let name = &rest[open + 1..close];
            assert!(
                board.placeholders.contains_key(name),
                "{}: {name}",
                scene.id
            );
            rest = &rest[close + 1..];
        }
    }
}

/// Each scene and the scenarios its `shows` must draw on (SPEC 6.6's outline).
const REQUIRED_SCENARIOS: [(&str, &[&str]); 9] = [
    ("problem", &[]),
    ("idea", &["S1"]),
    ("once", &["S2"]),
    ("time", &["S3", "S5"]),
    ("authority", &["S6", "S10"]),
    ("quantum-day", &["S8"]),
    ("adversary", &["S11"]),
    ("limits", &["S12"]),
    ("run-it", &[]),
];

#[test]
fn each_scene_shows_what_the_outline_requires() {
    let board = board();
    for (id, scenarios) in REQUIRED_SCENARIOS {
        let scene = board.scenes.iter().find(|s| s.id == id).expect(id);
        for want in scenarios {
            assert!(
                scene.shows.iter().any(|s| matches!(s,
                    Show::Transcript(a) if a.split('-').next() == Some(want))),
                "{id} does not show {want}"
            );
        }
    }
    let shows = |id: &str| {
        board
            .scenes
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .shows
            .clone()
    };
    // Scene two puts the authorization bytes beside the whole-envelope bytes.
    let idea = shows("idea");
    assert!(idea.contains(&Show::Bench(
        "sizes.headwater-p256.authorization_bytes".into()
    )));
    assert!(idea.contains(&Show::Bench("sizes.headwater-p256.envelope_bytes".into())));
    // Scene one compares the baselines by size.
    let problem = shows("problem");
    for mode in ["direct-mldsa44", "direct-falcon512", "direct-ecdsa"] {
        assert!(problem.contains(&Show::Bench(format!("sizes.{mode}.envelope_bytes"))));
    }
    // Scene six prints the bytes before and after the cutover, by placeholder.
    let day = board.scenes.iter().find(|s| s.id == "quantum-day").unwrap();
    for measured in [
        "authorization_bytes_chain_before",
        "authorization_bytes_static_after",
    ] {
        assert!(board.placeholders.values().any(|p| matches!(p,
            Placeholder::Measured { scenario, measured: m } if scenario == "S8" && m == measured)));
    }
    assert!(day.narration.contains("years of small signatures"));
    assert!(day.narration.contains("known date"));
    // Scene nine: throughput with its machine, and the honest advice.
    let run = board.scenes.iter().find(|s| s.id == "run-it").unwrap();
    assert!(
        run.shows
            .contains(&Show::Bench("e2e.headwater-p256.tps".into()))
    );
    assert!(run.shows.contains(&Show::Bench("machine.cpu_model".into())));
    assert!(run.narration.contains("not a production number"));
    assert!(run.narration.contains("bytes, not processor time"));
    assert!(run.narration.contains("simpler choice"));
}

#[test]
fn scene_limits_cites_the_ordering_gap_and_every_section_13_claim() {
    let board = board();
    let limits = board.scenes.iter().find(|s| s.id == "limits").unwrap();
    let ledger = read("docs/CLAIMS.md");
    let mut limitation_ids = Vec::new();
    for line in ledger.lines().filter(|l| l.starts_with("| C-")) {
        let cells: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells[2] == "limitation" {
            limitation_ids.push(cells[0].to_string());
        }
    }
    assert!(limitation_ids.len() >= 6, "{limitation_ids:?}");
    for id in &limitation_ids {
        assert!(limits.claims.contains(id), "limits does not cite {id}");
    }
    assert!(limits.shows.contains(&Show::Transcript("S12-E1".into())));
    assert!(limits.shows.contains(&Show::File {
        file: "docs/protocol.md".into(),
        section: "13".into()
    }));
    for phrase in [
        "ordering operator",
        "no fault tolerance",
        "root key rotation or recovery",
        "payload confidentiality",
        "inside a domain",
        "formal security proof",
    ] {
        assert!(
            limits.narration.contains(phrase),
            "the narration lacks {phrase}"
        );
    }
}

fn names_scene(problems: &[Problem], scene: &str) -> bool {
    problems.iter().any(|p| p.scene == scene)
}

#[test]
fn check_fails_on_an_unknown_claim() {
    let problems = run_check(&broken("claims = [\"C-02\"]", "claims = [\"C-999\"]"));
    assert!(names_scene(&problems, "once"), "{problems:?}");
    assert!(problems.iter().any(|p| p.message.contains("C-999")));
}

#[test]
fn check_fails_on_a_digit() {
    let problems = run_check(&broken("A key is good once.", "A key is good 1 time."));
    assert!(names_scene(&problems, "once"), "{problems:?}");
    assert!(problems.iter().any(|p| p.message.contains("digit")));
    // An undeclared placeholder is a problem too, and so is one that hides a digit.
    let problems = run_check(&broken("{core_bytes}", "{core_bytes_2}"));
    assert!(names_scene(&problems, "idea"), "{problems:?}");
    let problems = run_check(&broken("{core_bytes}", "{no_such_name}"));
    assert!(
        problems
            .iter()
            .any(|p| p.scene == "idea" && p.message.contains("no_such_name"))
    );
}

#[test]
fn check_fails_on_an_unregistered_assertion() {
    let problems = run_check(&broken("S2-E1", "S2-E9"));
    assert!(names_scene(&problems, "once"), "{problems:?}");
}

#[test]
fn check_fails_on_a_bad_bench_key() {
    let problems = run_check(&broken(
        "sizes.direct-ecdsa.envelope_bytes",
        "sizes.direct-ecdsa.envelope_byte",
    ));
    assert!(names_scene(&problems, "problem"), "{problems:?}");
}

#[test]
fn check_fails_on_a_missing_scene() {
    let text = storyboard_text();
    let parts: Vec<&str> = text.split("[[scene]]").collect();
    let kept: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|p| !p.contains("id = \"once\""))
        .collect();
    assert_eq!(kept.len(), parts.len() - 1);
    let problems = run_check(&kept.join("[[scene]]"));
    assert!(names_scene(&problems, "once"), "{problems:?}");
}

#[test]
fn check_fails_on_a_missing_protocol_section_and_a_wrong_length() {
    let problems = run_check(&broken("section = \"13\"", "section = \"99\""));
    assert!(names_scene(&problems, "limits"), "{problems:?}");
    let problems = run_check(&broken(
        "A key is good once.",
        &"A key is good once. ".repeat(80),
    ));
    assert!(
        problems.iter().any(|p| p.message.contains("words")),
        "{problems:?}"
    );
}

#[test]
fn the_command_prints_each_problem_and_fails() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("storyboard.toml");
    std::fs::write(&bad, broken("claims = [\"C-02\"]", "claims = [\"C-999\"]")).unwrap();
    let mut out = Vec::new();
    let result =
        hw_cli::commands::tour_check(&bad, &root().join("docs/CLAIMS.md"), &root(), &mut out);
    let text = String::from_utf8(out).unwrap();
    assert!(result.is_err());
    assert!(text.contains("once: unknown claim C-999"), "{text}");
    let mut out = Vec::new();
    hw_cli::commands::tour_check(
        &root().join("docs/video/storyboard.toml"),
        &root().join("docs/CLAIMS.md"),
        &root(),
        &mut out,
    )
    .unwrap();
}

#[test]
fn the_key_grammar_agrees_with_the_benchmark_key_module() {
    // A results file with one row per section, then every key of it through both.
    let results = serde_json::json!({
        "machine": { "cpu_model": "x", "cores": 4 },
        "sizes": [{ "mode": "m", "authorization_bytes": 1, "core_bytes": 2, "envelope_bytes": 3 }],
        "schemes": [{ "scheme": "s", "pk_bytes": 1, "sig_bytes": 2 }],
        "primitives": [{ "scheme": "s", "operation": "sign", "median_ns": 1, "p99_ns": 2 }],
        "inprocess": [{ "mode": "m", "apply_per_second": 1 }],
        "e2e": [{ "mode": "m", "tps": 1, "p50_ms": 2, "p99_ms": 3 }],
        "lane_sweep": [{ "mode": "m", "lanes": 2, "tps_per_party": 1, "reanchors": 0 }],
        "derivation": [{ "alg": "a", "keys_per_second": 1 }],
        "delegations": [{ "root_alg": "r", "delegation_bytes": 1, "verify_median_ns": 2, "verify_p99_ns": 3 }],
        "storage": [{ "mode": "m", "bytes_per_day": 1 }],
        "merkle": [{ "log2_n": 10, "extra_bytes": 1 }],
        "accumulating": [{ "round": "r", "create_bytes": 1, "envelope_bytes": 1, "wall_ms": 1 }],
        "domains": [{ "domains": 2, "tps": 1 }],
        "reassign": [{ "route": "r", "round_trips_per_second": 1, "p50_ms": 1, "p99_ms": 1 }],
        "reassign_sizes": [{
            "lane": "l", "domain_link_bytes": 1, "unassign_bytes": 1,
            "evidence_1_bytes": 1, "evidence_16_bytes": 1, "evidence_256_bytes": 1,
            "assign_bytes": 1, "reclaim_bytes": 1, "assign_attestation_share_ppm": 1
        }],
        "kem": [{ "kind": "kem", "scheme": "s", "encapsulate_us": 1, "decapsulate_us": 2 }],
        "cnsa_inprocess": [{ "profile": "cnsa", "mode": "m", "apply_per_second": 1 }],
        "static_lane_sizes": [{ "mode": "m", "authorization_bytes": 1, "core_bytes": 2, "envelope_bytes": 3 }],
        "cnsa_sizes": [{ "profile": "cnsa", "mode": "m", "authorization_bytes": 1, "core_bytes": 2, "envelope_bytes": 3 }],
        "cnsa_totals": [{
            "profile": "cnsa", "attestation_bytes": 1, "sealed2_overhead_bytes": 1,
            "evidence_bytes": 1, "genesis2_bytes": 1
        }],
        "cnsa_reassign_sizes": [{
            "profile": "cnsa", "lane": "l", "domain_link_bytes": 1, "unassign_bytes": 1,
            "evidence_1_bytes": 1, "evidence_16_bytes": 1, "evidence_256_bytes": 1,
            "assign_bytes": 1, "reclaim_bytes": 1, "assign_attestation_share_ppm": 1
        }],
    });
    let keys = hw_cli::benchkeys::numeric_keys(&results);
    assert!(keys.len() >= 20, "{keys:?}");
    // The `cnsa` keys have the profile as one more segment.
    for key in [
        "sizes.cnsa.m.core_bytes",
        "sizes.cnsa.attestation_bytes",
        "reassign_sizes.cnsa.l.reclaim_bytes",
        "primitives.kem.s.encapsulate_us",
        "inprocess.cnsa.m.apply_per_second",
    ] {
        assert!(keys.iter().any(|k| k == key), "{key}");
    }
    for key in &keys {
        assert!(bench_key_in_grammar(key), "{key}");
        assert!(hw_cli::benchkeys::lookup(&results, key).is_some(), "{key}");
    }
    for bad in [
        "sizes.m",
        "sizes.m.nope",
        "nope.m.tps",
        "e2e..tps",
        "primitives.s.hash.median_ns",
        "",
    ] {
        assert!(!bench_key_in_grammar(bad), "{bad}");
    }
    // And every key of the committed thresholds is in the grammar.
    for line in read("docs/bench/thresholds.toml").lines() {
        if let Some((k, _)) = line.split_once(" = ")
            && line.starts_with('"')
        {
            assert!(bench_key_in_grammar(k.trim_matches('"')), "{k}");
        }
    }
}

#[test]
fn check_fails_on_a_qubit_estimate() {
    let problems = run_check(&broken("A key is good once.", "A key is good once, qubit."));
    assert!(names_scene(&problems, "once"), "{problems:?}");
    assert!(problems.iter().any(|p| p.message.contains("qubit")));
}

#[test]
fn check_fails_on_an_unbalanced_brace() {
    let problems = run_check(&broken("A key is good once.", "A key is good once {"));
    assert!(names_scene(&problems, "once"), "{problems:?}");
    assert!(problems.iter().any(|p| p.message.contains("brace")));
    let problems = run_check(&broken("A key is good once.", "A key is good once }"));
    assert!(names_scene(&problems, "once"), "{problems:?}");
    assert!(problems.iter().any(|p| p.message.contains("brace")));
}

#[test]
fn check_fails_on_a_bad_placeholder_name() {
    let text = storyboard_text()
        .replace("core_bytes = ", "Core-bytes = ")
        .replace("{core_bytes}", "{Core-bytes}");
    let problems = run_check(&text);
    assert!(names_scene(&problems, "storyboard"), "{problems:?}");
    assert!(
        problems
            .iter()
            .any(|p| p.message.contains("lowercase letters and underscores")),
        "{problems:?}"
    );
    // Used consistently, so that is the only rule it breaks.
    assert!(
        problems.iter().all(|p| p.scene == "storyboard"),
        "{problems:?}"
    );
}
