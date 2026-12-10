// SPDX-License-Identifier: Apache-2.0

use hw_cli::demo::env::DemoEnv;
use hw_cli::demo::net_env::NetEnv;
use hw_cli::demo::transcript::Transcript;
use hw_cli::demo::{
    Mode, Run, Scenario, SelectError, Topology, list, registered, run_scenarios, run_selected,
    select,
};
use std::process::Command;

fn pass_scenario(_: &mut dyn DemoEnv, t: &mut Transcript) {
    t.expect(true, "the thing holds");
}

fn fail_scenario(_: &mut dyn DemoEnv, t: &mut Transcript) {
    t.expect(true, "the first thing holds");
    t.expect(false, "the second thing does not");
    t.expect(false, "the third thing does not either");
}

/// Says FAIL, an error code and a rejection in its own text, but every expectation holds.
fn noisy_pass_scenario(_: &mut dyn DemoEnv, t: &mut Transcript) {
    t.event(1, "FAIL E_WRONG_DOMAIN Rejected Accepted PASS");
    t.verdict_note("this says FAIL and means nothing");
    t.measured("score", "FAIL");
    t.expect(true, "only this decides");
}

/// Prints agreeable lines but records no expectation at all.
fn silent_scenario(_: &mut dyn DemoEnv, t: &mut Transcript) {
    t.event(1, "everything went well");
    t.verdict_note("PASS");
}

fn panicking_scenario(_: &mut dyn DemoEnv, t: &mut Transcript) {
    t.expect(true, "fine so far");
    panic!("boom");
}

fn slow_scenario(_: &mut dyn DemoEnv, t: &mut Transcript) {
    std::thread::sleep(std::time::Duration::from_millis(30));
    t.expect(true, "it holds, slowly");
}

fn sc(
    id: &'static str,
    settings: &'static str,
    run: fn(&mut dyn DemoEnv, &mut Transcript),
) -> Scenario {
    Scenario {
        id,
        title: "a test scenario",
        settings,
        assertions: &[],
        topology: Topology::Single,
        run: Run::Single(run),
    }
}

fn last_line(dir: &std::path::Path, id: &str) -> String {
    let text = std::fs::read_to_string(dir.join(format!("{id}.txt"))).unwrap();
    text.lines().last().unwrap().to_string()
}

#[test]
fn unknown_scenario_id_exits_nonzero() {
    assert!(run_selected(&["S99".to_string()], Mode::InProcess, None).is_err());
    // Nothing runs before the error: a valid id beside an unknown one runs nothing.
    let dir = tempfile::tempdir().unwrap();
    let err = run_selected(
        &["S1".into(), "S99".into()],
        Mode::InProcess,
        Some(dir.path()),
    );
    assert!(err.is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    let out = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["demo", "S99", "--in-process"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout.lines().last().unwrap(), "0 scenarios run, 0 passed");
    // The network mode is not available yet and is not silently a pass.
    let net = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["demo", "S1"])
        .output()
        .unwrap();
    assert!(!net.status.success());
}

#[test]
fn last_line_is_run_and_passed_count() {
    let list = [sc("T1", "", pass_scenario), sc("T2", "", fail_scenario)];
    let summary = run_scenarios(&list, None).unwrap();
    assert_eq!(summary.last_line(), "2 scenarios run, 1 passed");
    assert!(!summary.all_passed());

    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["demo", "S1", "--in-process", "--transcripts"])
        .arg(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(stdout.lines().last().unwrap(), "1 scenarios run, 1 passed");
    assert!(dir.path().join("S1.txt").exists());
}

#[test]
fn failed_expectation_makes_verdict_fail_and_exit_nonzero() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_scenarios(&[sc("T1", "", fail_scenario)], Some(dir.path())).unwrap();
    assert!(!summary.all_passed());
    assert_eq!(summary.results, vec![("T1".to_string(), false)]);
    // The verdict names the first expectation that failed, not the later ones.
    assert_eq!(
        last_line(dir.path(), "T1"),
        "[T1] FAIL the second thing does not"
    );
}

#[test]
fn verdict_ignores_everything_but_expectations() {
    let dir = tempfile::tempdir().unwrap();
    let list = [
        sc("N1", "", noisy_pass_scenario),
        sc("N2", "", silent_scenario),
        sc("N3", "", panicking_scenario),
    ];
    let summary = run_scenarios(&list, Some(dir.path())).unwrap();
    assert_eq!(
        summary.results,
        vec![
            ("N1".to_string(), true),
            ("N2".to_string(), false),
            ("N3".to_string(), false)
        ]
    );
    assert!(last_line(dir.path(), "N1").starts_with("[N1] PASS"));
    assert!(last_line(dir.path(), "N2").starts_with("[N2] FAIL"));
    assert!(last_line(dir.path(), "N3").starts_with("[N3] FAIL"));
}

#[test]
fn transcript_file_is_written_per_scenario() {
    let dir = tempfile::tempdir().unwrap();
    run_scenarios(
        &[sc("T1", "", pass_scenario), sc("T2", "", pass_scenario)],
        Some(dir.path()),
    )
    .unwrap();
    for id in ["T1", "T2"] {
        let text = std::fs::read_to_string(dir.path().join(format!("{id}.txt"))).unwrap();
        assert!(text.lines().all(|l| l.starts_with(&format!("[{id}] "))));
        assert!(text.contains("expect held: the thing holds"));
    }
}

#[test]
fn list_prints_registered_ids() {
    let ids: Vec<&str> = list().iter().map(|(id, _, _)| *id).collect();
    assert!(ids.contains(&"S1") && ids.contains(&"S2"));
    let out = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["demo", "--list"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    for id in ids {
        assert!(stdout.lines().any(|l| l.starts_with(id)), "{stdout}");
    }
}

#[test]
fn over_budget_scenario_fails() {
    let dir = tempfile::tempdir().unwrap();
    let summary = run_scenarios(
        &[
            sc("T1", "HW_DEMO_MAX_SCENARIO_SECS=0", slow_scenario),
            sc("T2", "", slow_scenario),
        ],
        Some(dir.path()),
    )
    .unwrap();
    assert_eq!(
        summary.results,
        vec![("T1".to_string(), false), ("T2".to_string(), true)]
    );
    assert_eq!(
        last_line(dir.path(), "T1"),
        "[T1] FAIL the scenario finished within its time budget"
    );
}

fn never_in_process(_: &mut dyn NetEnv, _: &mut Transcript) {
    panic!("a compose-only scenario ran in process");
}

fn compose_only(id: &'static str) -> Scenario {
    Scenario {
        id,
        title: "needs compose",
        settings: "",
        assertions: &[],
        topology: Topology::ComposeOnly,
        run: Run::Network(never_in_process),
    }
}

#[test]
fn list_prints_the_topology_column() {
    let out = Command::new(env!("CARGO_BIN_EXE_hw"))
        .args(["demo", "--list"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(lines.len(), registered().len());
    for (cells, sc) in lines.iter().zip(registered()) {
        assert_eq!(*cells, [sc.id, sc.title, sc.topology.name()]);
    }
    assert_eq!(Topology::Single.name(), "single");
    assert_eq!(Topology::Network.name(), "network");
    assert_eq!(Topology::ComposeOnly.name(), "compose-only");
}

#[test]
fn compose_only_scenarios_are_skipped_in_process_with_a_note() {
    let table = [sc("T1", "", pass_scenario), compose_only("T2")];
    let chosen = select(&table, &["all".into()], Mode::InProcess).unwrap();
    assert_eq!(chosen.len(), 2);
    let summary = run_scenarios(&chosen, None).unwrap();
    assert_eq!((summary.run, summary.passed), (1, 1));
    assert_eq!(summary.skipped, ["T2"]);
    assert_eq!(
        SelectError::ComposeOnly("T2".into()).to_string(),
        "T2 runs over compose only"
    );
    // A run of nothing but skipped scenarios has not passed.
    let summary = run_scenarios(&[compose_only("T2")], None).unwrap();
    assert!(!summary.all_passed());
}

#[test]
fn naming_a_compose_only_scenario_in_process_is_a_usage_error() {
    let table = [compose_only("T2")];
    let named = ["t2".to_string()];
    assert_eq!(
        select(&table, &named, Mode::InProcess).err(),
        Some(SelectError::ComposeOnly("T2".into()))
    );
    assert!(select(&table, &named, Mode::Network).is_ok());
    // Exit status 2, as for any command line that asks for the impossible.
    let error = hw_cli::commands::CliError::Misused("T2 runs over compose only".into());
    assert_eq!(error.exit_status(), 2);
}

#[test]
fn single_topology_scenarios_are_unchanged() {
    for sc in registered() {
        let single = matches!(sc.run, Run::Single(_));
        // A cnsa scenario takes the single-domain environment too.
        let wants_single = matches!(sc.topology, Topology::Single | Topology::Cnsa);
        assert_eq!(single, wants_single, "{}", sc.id);
    }
    let ids: Vec<&str> = registered()
        .iter()
        .filter(|s| s.topology == Topology::Single)
        .map(|s| s.id)
        .collect();
    assert_eq!(
        ids,
        [
            "S1", "S2", "S3", "S4", "S5", "S6", "S7", "S8", "S9", "S10", "S11", "S12", "S20"
        ]
    );
}

fn cnsa_scenario(env: &mut dyn DemoEnv, t: &mut Transcript) {
    let g = env.domain_genesis();
    t.expect(
        g.version() == 2,
        "a cnsa scenario runs on a version-2 genesis",
    );
    t.expect(
        env.config().algs.profile == "cnsa",
        "its configuration is the cnsa profile",
    );
}

#[test]
fn list_prints_the_cnsa_topology() {
    // The topology prints as `cnsa`, which is what `demo.sh` reads in the list's third
    // column; a scenario of it runs in process on a version-2 domain.
    assert_eq!(Topology::Cnsa.name(), "cnsa");
    let scenario = Scenario {
        id: "T",
        title: "a cnsa test scenario",
        settings: "",
        assertions: &[],
        topology: Topology::Cnsa,
        run: Run::Single(cnsa_scenario),
    };
    let summary = run_scenarios(&[scenario], None).unwrap();
    assert!(summary.all_passed(), "{:?}", summary.results);
    assert!(summary.skipped.is_empty());
    // Every registered topology prints one of the four names.
    for (_, _, topology) in list() {
        assert!(["single", "network", "compose-only", "cnsa"].contains(&topology.name()));
    }
}
