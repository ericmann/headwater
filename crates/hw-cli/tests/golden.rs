// SPDX-License-Identifier: Apache-2.0

//! The normalised in-process transcript of every scenario equals its golden file.
//! Goldens are written only by `scripts/bless-transcripts.sh`.

use hw_cli::demo::{Mode, run_selected};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// How many events each scenario marks environment-dependent. A line that differs
/// between an in-process and a compose run is wrapped in `env_dependent` and counted
/// here, so the count cannot grow unnoticed.
const ENV_DEPENDENT_LINES: [(&str, usize); 25] = [
    ("S1", 0),
    ("S2", 0),
    ("S3", 0),
    ("S4", 0),
    // The batch height of the evidence bundle depends on how many batches preceded it.
    ("S5", 1),
    ("S6", 0),
    // The submissions that followed the dropped one on its lane (three event and outcome pairs),
    // their count, the failed commands and the re-signed ones: nine lines.
    ("S7", 9),
    ("S8", 0),
    ("S9", 0),
    ("S10", 0),
    ("S11", 0),
    // The adversary's own clock readings, two per race.
    ("S12", 4),
    ("S13", 0),
    ("S14", 0),
    ("S15", 0),
    ("S16", 0),
    ("S18", 0),
    ("S19", 0),
    ("S20", 0),
    ("S21", 0),
    ("S22", 0),
    ("S23", 0),
    ("S24", 0),
    ("S25", 0),
    ("S26", 0),
];

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/transcripts")
}

/// Run every scenario in process into a temporary directory.
fn run_all() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_selected(&["all".to_string()], Mode::InProcess, Some(dir.path())).unwrap();
    assert!(summary.all_passed(), "{:?}", summary.results);
    dir
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn normalized_in_process_transcripts_equal_the_goldens() {
    let run = run_all();
    for (id, _) in ENV_DEPENDENT_LINES {
        let golden = read(&golden_dir(), &format!("{id}.txt"));
        let got = read(run.path(), &format!("{id}.norm.txt"));
        assert_eq!(
            got, golden,
            "{id}: the normalised transcript differs from its golden; if the change is \
             intended, run ./scripts/bless-transcripts.sh and say why in the commit"
        );
    }
}

#[test]
fn normalized_transcripts_are_identical_across_two_runs() {
    let one = run_all();
    let two = run_all();
    for (id, _) in ENV_DEPENDENT_LINES {
        let name = format!("{id}.norm.txt");
        assert_eq!(read(one.path(), &name), read(two.path(), &name), "{id}");
    }
}

#[test]
fn environment_dependent_line_counts() {
    let run = run_all();
    for (id, want) in ENV_DEPENDENT_LINES {
        let json: Value = serde_json::from_str(&read(run.path(), &format!("{id}.json"))).unwrap();
        let have = json["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["env_dependent"] == true)
            .count();
        assert_eq!(have, want, "{id}");
    }
}

#[test]
fn named_s8_and_s10_assertions_are_in_their_goldens() {
    for (id, assertions) in [("S8", ["S8-E4", "S8-E5"]), ("S10", ["S10-E1", "S10-E4"])] {
        let golden = read(&golden_dir(), &format!("{id}.txt"));
        for a in assertions {
            assert!(
                golden
                    .lines()
                    .any(|l| l.starts_with(&format!("[{id}] assert {a} held:"))),
                "{a} is not in the {id} golden"
            );
        }
    }
}
