// SPDX-License-Identifier: Apache-2.0

use hw_bench::evidence::{Evidence, Inputs, build, render_markdown, write};
use hw_bench::median::{Median, reduce};
use hw_bench::model::Results;
use hw_bench::slots::{SLOTS, Source};
use hw_cli::demo::{registered, run_scenarios};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const FIXTURE: &str = include_str!("fixtures/results.json");

/// The twelve scenarios run once in process, their transcripts in a directory kept for
/// the whole test run.
fn transcripts() -> &'static Path {
    static DIR: OnceLock<(tempfile::TempDir, PathBuf)> = OnceLock::new();
    let (_, path) = DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let summary = run_scenarios(&registered(), Some(dir.path())).unwrap();
        assert!(summary.all_passed(), "{summary:?}");
        let path = dir.path().to_path_buf();
        (dir, path)
    });
    path
}

/// A median over a results file that has all nine measurements.
fn median() -> Median {
    reduce(&[Results::from_json(FIXTURE).unwrap()]).unwrap()
}

fn inputs<'a>(dir: &'a Path, median: &'a Median) -> Inputs<'a> {
    Inputs {
        transcripts: dir,
        median,
        commit: "abc1234",
        uname: "Linux 6.1.0 x86_64",
        docker_version: "27.3.1",
    }
}

#[test]
fn there_are_twenty_slots_in_spec_order() {
    let ids: Vec<&str> = SLOTS.iter().map(|s| s.id).collect();
    assert_eq!(
        ids,
        [
            "machine",
            "m1",
            "m2",
            "m3",
            "m4",
            "m5",
            "m6",
            "m7",
            "m8",
            "m9",
            "s5",
            "s6",
            "s7",
            "s8-sequence",
            "s8-digests",
            "s8-authorization",
            "s10-before",
            "s10-after",
            "s11",
            "s12"
        ]
    );
    let distinct: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(distinct.len(), 20);
    // Every assertion a slot names is one its scenario registers.
    let table = registered();
    for slot in &SLOTS {
        if let Source::Transcript {
            scenario,
            assertions,
        } = slot.source
        {
            let sc = table.iter().find(|s| s.id == scenario).unwrap();
            for a in assertions {
                assert!(sc.assertions.contains(a), "{} names {a}", slot.id);
            }
        }
    }
}

#[test]
fn every_slot_resolves_against_an_in_process_run_and_a_quick_result() {
    let dir = transcripts();
    let median = median();
    let evidence = build(&inputs(dir, &median)).unwrap_or_else(|e| panic!("{e}"));
    let slots = evidence.slots.as_array().unwrap();
    assert_eq!(slots.len(), 20);
    for (entry, slot) in slots.iter().zip(&SLOTS) {
        assert_eq!(entry["id"], slot.id);
        assert_eq!(entry["commit"], "abc1234");
        assert!(entry["source_file"].as_str().is_some_and(|s| !s.is_empty()));
        match slot.source {
            Source::Transcript { scenario, .. } => {
                let lines = entry["lines"].as_array().unwrap();
                assert!(!lines.is_empty(), "{}", slot.id);
                let text = std::fs::read_to_string(dir.join(format!("{scenario}.txt"))).unwrap();
                let file: Vec<&str> = text.lines().collect();
                for l in lines {
                    // Whole lines of the text transcript, verbatim.
                    assert!(file.contains(&l.as_str().unwrap()), "{}: {l}", slot.id);
                }
                assert_eq!(entry["source_id"], scenario);
            }
            _ => {
                let values = entry["values"].as_array().unwrap();
                assert!(!values.is_empty(), "{}", slot.id);
                assert!(
                    values
                        .iter()
                        .all(|v| v["key"].is_string() && !v["value"].is_null())
                );
            }
        }
    }
    // Spot checks of what the measurement slots hold, with their units.
    let find = |id: &str| slots.iter().find(|e| e["id"] == id).unwrap();
    let keys = |id: &str| -> Vec<String> {
        find(id)["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["key"].as_str().unwrap().to_string())
            .collect()
    };
    assert!(keys("m1").contains(&"sizes.headwater-p256.envelope_bytes".to_string()));
    assert!(keys("m2").iter().any(|k| k.contains("slh-dsa-sha2-128s")));
    assert!(keys("m5").iter().all(|k| k.ends_with(".tps_per_party")));
    // Measurement 7 carries the re-anchor count of the sweep as well as the delegations.
    assert!(keys("m7").iter().any(|k| k.starts_with("delegations.")));
    assert!(keys("m7").iter().any(|k| k.ends_with(".reanchors")));
    let first = &find("m4")["values"][0];
    assert!(!first["unit"].as_str().unwrap().is_empty());
    // The machine slot is machine.json.
    assert_eq!(evidence.machine["commit"], "abc1234");
    assert_eq!(evidence.machine["docker_server_version"], "27.3.1");
    assert_eq!(evidence.machine["uname"], "Linux 6.1.0 x86_64");
    assert_eq!(evidence.machine["cores"], 8);
}

#[test]
fn an_empty_slot_is_an_error() {
    let dir = transcripts();
    // A median with no storage numbers leaves measurement 8 empty.
    let mut m = median();
    m.values.retain(|k, _| !k.starts_with("storage."));
    let err = build(&inputs(dir, &m)).unwrap_err();
    assert!(err.contains("slot m8"), "{err}");
    assert!(!err.contains("slot m1"), "{err}");
    // A transcript directory without a scenario leaves its slots empty, and all of them are named.
    let copy = tempfile::tempdir().unwrap();
    for e in std::fs::read_dir(dir).unwrap() {
        let e = e.unwrap();
        if e.file_name() != "S11.json" {
            std::fs::copy(e.path(), copy.path().join(e.file_name())).unwrap();
        }
    }
    let err = build(&inputs(copy.path(), &median())).unwrap_err();
    assert!(err.contains("slot s11"), "{err}");
    // A scenario whose transcript has no lines for the assertion.
    let stripped = tempfile::tempdir().unwrap();
    for e in std::fs::read_dir(dir).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), stripped.path().join(e.file_name())).unwrap();
    }
    let path = stripped.path().join("S12.json");
    let mut json: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    json["events"] = Value::Array(Vec::new());
    std::fs::write(&path, json.to_string()).unwrap();
    let err = build(&inputs(stripped.path(), &median())).unwrap_err();
    assert!(err.contains("slot s12"), "{err}");
    // The command exits non-zero, writes nothing, and names the slot.
    let out = tempfile::tempdir().unwrap();
    let med = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(med.path(), m.to_json().unwrap()).unwrap();
    let o = run_command(dir, med.path(), &out.path().join("evidence"));
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("slot m8"));
    assert!(!out.path().join("evidence").exists());
}

fn run_command(transcripts: &Path, median: &Path, out: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hw-bench"))
        .arg("evidence")
        .arg("--transcripts")
        .arg(transcripts)
        .arg("--median")
        .arg(median)
        .args(["--commit", "abc1234", "--uname", "Linux 6.1.0 x86_64"])
        .args(["--docker-version", "27.3.1"])
        .arg("-o")
        .arg(out)
        .output()
        .unwrap()
}

#[test]
fn a_failed_assertion_in_a_slot_is_an_error() {
    let dir = transcripts();
    let copy = tempfile::tempdir().unwrap();
    for e in std::fs::read_dir(dir).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), copy.path().join(e.file_name())).unwrap();
    }
    // S6-E2 did not hold in this transcript.
    let path = copy.path().join("S6.json");
    let mut json: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut changed = false;
    for e in json["events"].as_array_mut().unwrap() {
        if e.get("assertion").and_then(Value::as_str) == Some("S6-E2") {
            e["holds"] = Value::Bool(false);
            changed = true;
        }
    }
    assert!(changed);
    std::fs::write(&path, json.to_string()).unwrap();
    let err = build(&inputs(copy.path(), &median())).unwrap_err();
    assert!(err.contains("slot s6"), "{err}");
    assert!(err.contains("S6-E2"), "{err}");
    // Only that slot is named.
    assert!(!err.contains("slot s5"), "{err}");
}

#[test]
fn evidence_md_is_generated_from_the_json_files() {
    let dir = transcripts();
    let median = median();
    let evidence = build(&inputs(dir, &median)).unwrap();
    let out = tempfile::tempdir().unwrap();
    write(out.path(), &evidence).unwrap();
    let machine: Value =
        serde_json::from_str(&std::fs::read_to_string(out.path().join("machine.json")).unwrap())
            .unwrap();
    let slots: Value =
        serde_json::from_str(&std::fs::read_to_string(out.path().join("slots.json")).unwrap())
            .unwrap();
    assert_eq!(machine, evidence.machine);
    assert_eq!(slots, evidence.slots);
    let md = std::fs::read_to_string(out.path().join("EVIDENCE.md")).unwrap();
    // The Markdown is a pure function of the two files.
    assert_eq!(md, render_markdown(&machine, &slots));
    // Every slot title and every transcript line appears in it.
    for slot in slots.as_array().unwrap() {
        assert!(md.contains(slot["title"].as_str().unwrap()));
        for l in slot["lines"].as_array().into_iter().flatten() {
            assert!(md.contains(l.as_str().unwrap()), "{l}");
        }
    }
    // Change a number in slots.json and the Markdown follows; it holds nothing the files do not.
    let mut edited = slots.clone();
    edited[1]["values"][0]["value"] = Value::from(424242);
    assert!(render_markdown(&machine, &edited).contains("424242"));
    assert!(!md.contains("424242"));
    // The command writes the same three files.
    let med = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(med.path(), median.to_json().unwrap()).unwrap();
    let cli = tempfile::tempdir().unwrap();
    let o = run_command(dir, med.path(), cli.path());
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    for name in ["machine.json", "slots.json", "EVIDENCE.md"] {
        assert_eq!(
            std::fs::read_to_string(cli.path().join(name)).unwrap(),
            std::fs::read_to_string(out.path().join(name)).unwrap(),
            "{name}"
        );
    }
    // Quiet the unused-import lint for the type the other tests name.
    let _: Option<Evidence> = None;
}

#[test]
fn arithmetic_slots_are_labelled() {
    let dir = transcripts();
    let evidence = build(&inputs(dir, &median())).unwrap();
    let md = render_markdown(&evidence.machine, &evidence.slots);
    for slot in evidence.slots.as_array().unwrap() {
        let id = slot["id"].as_str().unwrap();
        let arithmetic = matches!(id, "m8" | "m9");
        assert_eq!(slot["arithmetic"], arithmetic, "{id}");
        // In the Markdown the label is in the slot's own section.
        let title = slot["title"].as_str().unwrap();
        let start = md.find(&format!("## {title}")).unwrap();
        let section = &md[start
            ..md[start + 1..]
                .find("\n## ")
                .map_or(md.len(), |i| start + 1 + i)];
        assert_eq!(
            section.contains("Arithmetic, computed from other measurements; not measured."),
            arithmetic,
            "{id}"
        );
    }
}
