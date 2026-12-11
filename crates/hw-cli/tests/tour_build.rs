// SPDX-License-Identifier: Apache-2.0

//! `hw tour build`: the storyboard resolved against an in-process run and a results
//! fixture.

use hw_cli::commands::tour_build;
use hw_cli::demo::{Mode, registered, run_selected};
use hw_cli::tour::build::{Inputs, build};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The structured transcripts of one in-process run of every scenario, made once.
fn run_dir() -> &'static Path {
    static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let summary =
            run_selected(&["all".to_string()], Mode::InProcess, Some(dir.path())).unwrap();
        assert!(summary.all_passed(), "{summary:?}");
        dir
    })
    .path()
}

fn transcripts() -> BTreeMap<String, Value> {
    registered()
        .iter()
        // A compose-only scenario leaves no transcript in an in-process run.
        .filter(|s| s.topology != hw_cli::demo::Topology::ComposeOnly)
        .map(|s| {
            let text = std::fs::read_to_string(run_dir().join(format!("{}.json", s.id))).unwrap();
            (s.id.to_string(), serde_json::from_str(&text).unwrap())
        })
        .collect()
}

/// A quick-sized results file with the rows the storyboard and the claims point at.
fn results() -> Value {
    json!({
        "machine": {
            "cpu_model": "Test CPU",
            "cores": 4,
            "memory_bytes": 1,
            "kernel": "k",
            "container_cpu_limit": "unlimited",
            "container_memory_limit": "unlimited",
            "commit": "abc1234",
            "docker_server_version": "1"
        },
        "sizes": [
            { "mode": "headwater-p256", "authorization_bytes": 209, "core_bytes": 129, "envelope_bytes": 351 },
            { "mode": "direct-mldsa44", "authorization_bytes": 2532, "core_bytes": 2452, "envelope_bytes": 2674 },
            { "mode": "direct-falcon512", "authorization_bytes": 778, "core_bytes": 698, "envelope_bytes": 920 },
            { "mode": "direct-ecdsa", "authorization_bytes": 176, "core_bytes": 96, "envelope_bytes": 318 }
        ],
        "e2e": [{ "mode": "headwater-p256", "tps": 293.0333, "p50_ms": 1.0, "p99_ms": 2.0 }]
    })
}

struct Fixture {
    storyboard: String,
    transcripts: BTreeMap<String, Value>,
    results: Value,
}

fn fixture() -> Fixture {
    Fixture {
        storyboard: read("docs/video/storyboard.toml"),
        transcripts: transcripts(),
        results: results(),
    }
}

fn run(f: &Fixture) -> Result<Value, Vec<String>> {
    build(&Inputs {
        storyboard: &f.storyboard,
        claims_md: &read("docs/CLAIMS.md"),
        protocol_md: &read("docs/protocol.md"),
        transcripts: &f.transcripts,
        results: &f.results,
    })
}

fn scene<'a>(tour: &'a Value, id: &str) -> &'a Value {
    tour["scenes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap_or_else(|| panic!("no scene {id}"))
}

#[test]
fn builds_nine_scenes_in_order_with_resolved_narration() {
    let tour = run(&fixture()).unwrap();
    let ids: Vec<&str> = tour["scenes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "problem",
            "idea",
            "once",
            "time",
            "authority",
            "quantum-day",
            "adversary",
            "limits",
            "run-it"
        ]
    );
    assert_eq!(tour["commit"], "abc1234");
    assert_eq!(tour["machine"]["cpu_model"], "Test CPU");
    let text = |id: &str| scene(&tour, id)["narration"].as_str().unwrap().to_string();
    // Claim placeholders: ratios to three figures, sizes exact, throughput to three figures.
    assert!(
        text("problem").contains("7.62 times"),
        "{}",
        text("problem")
    );
    assert!(text("problem").contains("2.62 times"));
    assert!(text("problem").contains("0.906 of"));
    assert!(text("idea").contains("129 bytes"));
    assert!(text("idea").contains("351 bytes"));
    assert!(text("run-it").contains("293 transactions"));
    // Measured placeholders come from the run's own transcript.
    let day = text("quantum-day");
    let value = |name: &str| f_measured(&transcripts()["S8"], name);
    assert!(day.contains(&format!(
        "{} bytes",
        value("authorization_bytes_chain_before")
    )));
    assert!(day.contains(&format!(
        "{} bytes",
        value("authorization_bytes_static_after")
    )));
    assert_eq!(scene(&tour, "idea")["claims"][0]["id"], "C-01");
    assert!(
        scene(&tour, "idea")["claims"][0]["sentence"]
            .as_str()
            .unwrap()
            .len()
            > 10
    );
}

fn f_measured(transcript: &Value, name: &str) -> String {
    transcript["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "measured" && e["name"] == name)
        .unwrap()["value"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn resolved_narration_contains_no_brace() {
    let tour = run(&fixture()).unwrap();
    for s in tour["scenes"].as_array().unwrap() {
        let n = s["narration"].as_str().unwrap();
        assert!(!n.contains('{') && !n.contains('}'), "{}", s["id"]);
    }
}

#[test]
fn shows_carry_the_actual_transcript_lines() {
    let f = fixture();
    let tour = run(&f).unwrap();
    let once = scene(&tour, "once");
    let shown = &once["shows"][0];
    assert_eq!(shown["kind"], "transcript");
    assert_eq!(shown["source"], "S2-E1");
    assert_eq!(shown["holds"], true);
    let expected = hw_cli::demo::blocks::block_lines(&f.transcripts["S2"], "S2-E1");
    let got: Vec<String> = shown["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap().to_string())
        .collect();
    assert!(!got.is_empty());
    assert_eq!(got, expected);
    assert!(got.iter().all(|l| l.starts_with("[S2] ")));
    // The same lines are in the scenario's text transcript.
    let txt = std::fs::read_to_string(run_dir().join("S2.txt")).unwrap();
    for l in &got {
        assert!(txt.contains(l.as_str()), "{l}");
    }
    // A bench show carries the value and its unit; a file show the protocol text.
    let idea = scene(&tour, "idea");
    let bench = idea["shows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["source"] == "sizes.headwater-p256.envelope_bytes")
        .unwrap();
    assert_eq!(bench["value"], 351);
    assert_eq!(bench["unit"], "bytes");
    let limits = scene(&tour, "limits");
    let file = limits["shows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == "file")
        .unwrap();
    assert!(file["heading"].as_str().unwrap().starts_with("13."));
    assert!(file["text"].as_str().unwrap().contains("fault tolerance"));
}

fn fails_naming(f: &Fixture, scene_id: &str, reference: &str) {
    let problems = run(f).expect_err("the build must fail");
    assert!(
        problems
            .iter()
            .any(|p| p.contains(scene_id) && p.contains(reference)),
        "{problems:#?}"
    );
}

#[test]
fn fails_on_an_unresolved_reference() {
    let mut f = fixture();
    f.results["e2e"] = json!([]);
    fails_naming(&f, "run-it", "throughput");
    let mut f = fixture();
    f.results["sizes"] = json!([]);
    fails_naming(&f, "problem", "sizes.direct-mldsa44.envelope_bytes");
    // A measured value the transcript never printed.
    let mut f = fixture();
    let events = f.transcripts.get_mut("S8").unwrap()["events"]
        .as_array_mut()
        .unwrap();
    events.retain(|e| e["name"] != "authorization_bytes_static_after");
    fails_naming(&f, "quantum-day", "static_after");
}

#[test]
fn fails_on_an_unknown_claim() {
    let mut f = fixture();
    f.storyboard = f
        .storyboard
        .replacen("claims = [\"C-02\"]", "claims = [\"C-999\"]", 1);
    fails_naming(&f, "once", "C-999");
}

#[test]
fn fails_on_a_digit_in_narration() {
    let mut f = fixture();
    f.storyboard = f
        .storyboard
        .replacen("A key is good once.", "A key is good 1 time.", 1);
    fails_naming(&f, "once", "digit");
}

#[test]
fn fails_when_a_referenced_assertion_did_not_hold() {
    let mut f = fixture();
    for e in f.transcripts.get_mut("S2").unwrap()["events"]
        .as_array_mut()
        .unwrap()
    {
        if e["assertion"] == "S2-E1" {
            e["holds"] = json!(false);
        }
    }
    fails_naming(&f, "once", "S2-E1");
}

#[test]
fn fails_when_a_transcript_is_missing() {
    let mut f = fixture();
    f.transcripts.remove("S2");
    fails_naming(&f, "once", "S2");
}

#[test]
fn nothing_is_written_on_failure() {
    let work = tempfile::tempdir().unwrap();
    let bench = work.path().join("results.json");
    let mut bad = results();
    bad["e2e"] = json!([]);
    std::fs::write(&bench, bad.to_string()).unwrap();
    let output = work.path().join("out/tour.json");
    let mut printed = Vec::new();
    let result = tour_build(
        &root().join("docs/video/storyboard.toml"),
        run_dir(),
        &bench,
        &root().join("docs/CLAIMS.md"),
        &root(),
        &output,
        &mut printed,
    );
    assert!(result.is_err());
    assert!(!output.exists());
    assert!(!output.parent().unwrap().exists());
    assert!(String::from_utf8(printed).unwrap().contains("run-it"));
    // With good results the file is written and parses.
    std::fs::write(&bench, results().to_string()).unwrap();
    let mut printed = Vec::new();
    tour_build(
        &root().join("docs/video/storyboard.toml"),
        run_dir(),
        &bench,
        &root().join("docs/CLAIMS.md"),
        &root(),
        &output,
        &mut printed,
    )
    .unwrap();
    let tour: Value = serde_json::from_str(&std::fs::read_to_string(&output).unwrap()).unwrap();
    assert_eq!(tour["scenes"].as_array().unwrap().len(), 9);
}

/// Every object key at any depth of `v`, except the keys of a transcript-line list.
fn keys_of(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                out.push(k.clone());
                keys_of(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| keys_of(x, out)),
        _ => {}
    }
}

#[test]
fn no_key_contains_the_working_name() {
    let tour = run(&fixture()).unwrap();
    let mut keys = Vec::new();
    keys_of(&tour, &mut keys);
    assert!(keys.len() > 20);
    for k in keys {
        assert!(!k.to_lowercase().contains("headwater"), "{k}");
    }
}

#[test]
fn every_tour_json_key_is_documented_in_the_video_readme() {
    let tour = run(&fixture()).unwrap();
    let readme = read("docs/video/README.md");
    let mut keys = Vec::new();
    keys_of(&tour, &mut keys);
    keys.sort();
    keys.dedup();
    for k in keys {
        assert!(
            readme.contains(&format!("`{k}`")),
            "`{k}` is not documented"
        );
    }
    for kind in ["transcript", "bench", "file"] {
        assert!(readme.contains(&format!("`{kind}`")), "{kind}");
    }
}
