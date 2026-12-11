// SPDX-License-Identifier: Apache-2.0

//! `hw demo`: the scenario table, the in-process runner and the exit contract.

pub mod adversary_api;
pub mod blocks;
pub mod env;
pub mod http_env;
pub mod inproc;
pub mod net_env;
pub mod net_http_env;
pub mod net_inproc;
pub mod normalize;
pub mod s01;
pub mod s02;
pub mod s03;
pub mod s04;
pub mod s05;
pub mod s06;
pub mod s07;
pub mod s08;
pub mod s09;
pub mod s10;
pub mod s11;
pub mod s12;
pub mod s13;
pub mod s14;
pub mod s15;
pub mod s16;
pub mod s17;
pub mod s18;
pub mod s19;
pub mod s20;
pub mod s21;
pub mod s22;
pub mod s23;
pub mod s24;
pub mod s25;
pub mod s26;
pub mod transcript;

use crate::client::CommandRequest;
use crate::commands::CliError;
use env::{DemoEnv, Located, Who, submission_entry};
use hw_contracts::iou::IouArgs;
use hw_types::config::Config;
use hw_types::ids::PartyId;
use hw_types::records::Command;
use inproc::InProcEnv;
use net_env::NetEnv;
use net_inproc::NetInProcEnv;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::Instant;
use transcript::{Transcript, summary_line};

/// What a scenario runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topology {
    /// One domain and three participants, in process or over compose.
    Single,
    /// The three-domain network, in process or over compose.
    Network,
    /// The three-domain network over compose only: it needs to stop a process.
    ComposeOnly,
    /// One domain with a version-2 genesis under the `cnsa` profile and three
    /// participants, in process or over `deploy/compose.cnsa.yaml`.
    Cnsa,
}

impl Topology {
    pub fn name(self) -> &'static str {
        match self {
            Topology::Single => "single",
            Topology::Network => "network",
            Topology::ComposeOnly => "compose-only",
            Topology::Cnsa => "cnsa",
        }
    }
}

/// A scenario's code, by the environment it takes.
#[derive(Clone, Copy)]
pub enum Run {
    Single(fn(&mut dyn DemoEnv, &mut Transcript)),
    Network(fn(&mut dyn NetEnv, &mut Transcript)),
}

/// One scenario: identity, the text of its settings file, and the code.
#[derive(Clone)]
pub struct Scenario {
    pub id: &'static str,
    pub title: &'static str,
    /// Appended to the default settings; `KEY=VALUE` lines.
    pub settings: &'static str,
    /// The ids of the numbered assertions the scenario makes (`S3-E1`, ...).
    pub assertions: &'static [&'static str],
    pub topology: Topology,
    pub run: Run,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    InProcess,
    Network,
}

/// The settings every scenario starts from.
pub const DEFAULT_SETTINGS: &str = include_str!("../../../../deploy/scenarios/default.env");

pub fn registered() -> Vec<Scenario> {
    vec![
        s01::scenario(),
        s02::scenario(),
        s03::scenario(),
        s04::scenario(),
        s05::scenario(),
        s06::scenario(),
        s07::scenario(),
        s08::scenario(),
        s09::scenario(),
        s10::scenario(),
        s11::scenario(),
        s12::scenario(),
        s13::scenario(),
        s14::scenario(),
        s15::scenario(),
        s16::scenario(),
        s17::scenario(),
        s18::scenario(),
        s19::scenario(),
        s20::scenario(),
        s21::scenario(),
        s22::scenario(),
        s23::scenario(),
        s24::scenario(),
        s25::scenario(),
        s26::scenario(),
    ]
}

/// What a network scenario's domains set for themselves: per domain label, the
/// `KEY=VALUE` lines its ordering service adds to the scenario's settings. None for a
/// scenario whose domains are alike.
pub fn domain_settings(id: &str) -> &'static [(&'static str, &'static [&'static str])] {
    match id {
        s26::ID => s26::DOMAIN_SETTINGS,
        _ => &[],
    }
}

/// `KEY=VALUE` lines; blank lines and `#` comments are skipped.
pub fn parse_settings(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub run: usize,
    pub passed: usize,
    /// `(scenario id, passed)` in run order.
    pub results: Vec<(String, bool)>,
    /// Scenarios an in-process run left out because they need compose.
    pub skipped: Vec<String>,
}

impl Summary {
    /// At least one scenario ran and every one passed.
    pub fn all_passed(&self) -> bool {
        self.run > 0 && self.run == self.passed
    }

    pub fn last_line(&self) -> String {
        summary_line(self.run, self.passed)
    }
}

/// Run `list` in process, one fresh environment each, writing a transcript per
/// scenario when `dir` is given. Compose-only scenarios are listed as skipped and not
/// counted as run.
pub fn run_scenarios(list: &[Scenario], dir: Option<&Path>) -> Result<Summary, String> {
    let (skipped, here): (Vec<Scenario>, Vec<Scenario>) = list
        .iter()
        .cloned()
        .partition(|s| s.topology == Topology::ComposeOnly);
    let mut summary = run_scenarios_with(
        &here,
        dir,
        &mut |sc| Ok(Box::new(InProcEnv::new(&settings_of(sc))?)),
        &mut |sc| Ok(Box::new(NetInProcEnv::for_scenario(sc)?)),
    )?;
    summary.skipped = skipped.iter().map(|s| s.id.to_string()).collect();
    Ok(summary)
}

/// The default settings with the scenario's own on top.
pub fn settings_of(sc: &Scenario) -> Vec<(String, String)> {
    let mut settings = parse_settings(DEFAULT_SETTINGS);
    // A cnsa scenario starts from the cnsa profile; its own settings may still override it.
    if sc.topology == Topology::Cnsa {
        settings.push(("HW_ALGS_PROFILE".to_string(), "cnsa".to_string()));
    }
    settings.extend(parse_settings(sc.settings));
    settings
}

/// Builds the environment one scenario runs in.
pub type EnvFactory<'a> = dyn FnMut(&Scenario) -> Result<Box<dyn DemoEnv>, String> + 'a;

/// Builds the environment one network scenario runs in.
pub type NetFactory<'a> = dyn FnMut(&Scenario) -> Result<Box<dyn NetEnv>, String> + 'a;

/// Run single-domain scenarios against environments built by `make`, one per scenario.
pub fn run_scenarios_in(
    list: &[Scenario],
    dir: Option<&Path>,
    make: &mut EnvFactory<'_>,
) -> Result<Summary, String> {
    run_scenarios_with(list, dir, make, &mut |sc| {
        Err(format!("{}: there is no network environment here", sc.id))
    })
}

/// Run `list`, each scenario in a fresh environment of the kind it takes.
pub fn run_scenarios_with(
    list: &[Scenario],
    dir: Option<&Path>,
    make: &mut EnvFactory<'_>,
    make_network: &mut NetFactory<'_>,
) -> Result<Summary, String> {
    let mut summary = Summary::default();
    for sc in list {
        let passed = match sc.run {
            Run::Single(run) => {
                let mut env = make(sc)?;
                let budget = env.config().demo.max_scenario_secs;
                run_one(sc, dir, budget, &mut |t| run(env.as_mut(), t))?
            }
            Run::Network(run) => {
                let mut env = make_network(sc)?;
                let budget = env.config().demo.max_scenario_secs;
                run_one(sc, dir, budget, &mut |t| run(env.as_mut(), t))?
            }
        };
        summary.run += 1;
        summary.passed += usize::from(passed);
        summary.results.push((sc.id.to_string(), passed));
    }
    Ok(summary)
}

/// One scenario's transcript, from its code to its verdict.
fn run_one(
    sc: &Scenario,
    dir: Option<&Path>,
    budget_secs: u64,
    run: &mut dyn FnMut(&mut Transcript),
) -> Result<bool, String> {
    let mut t = Transcript::with_title(sc.id, sc.title);
    t.register_assertions(sc.assertions);
    let started = Instant::now();
    let ran = catch_unwind(AssertUnwindSafe(|| run(&mut t)));
    if ran.is_err() {
        t.abort("the scenario panicked");
    }
    if t.expectation_count() == 0 {
        t.expect(false, "the scenario recorded no expectation");
    }
    check_assertion_ids(sc, &mut t);
    let elapsed = started.elapsed().as_secs_f64();
    t.measured_duration("elapsed_secs", format!("{elapsed:.3}"), "");
    t.expect(
        elapsed <= budget_secs as f64,
        "the scenario finished within its time budget",
    );
    let passed = t.finish();
    if let Some(dir) = dir {
        t.write_to(dir)
            .map_err(|e| format!("write transcript {}: {e}", sc.id))?;
    }
    Ok(passed)
}

/// A scenario that registers assertion ids must use exactly those: an id used but not
/// registered, and a registered id that never ran, each fail it.
fn check_assertion_ids(sc: &Scenario, t: &mut Transcript) {
    if sc.assertions.is_empty() {
        return;
    }
    for id in t.assertions_seen() {
        if !sc.assertions.contains(&id.as_str()) {
            t.expect(false, &format!("assertion {id} is not registered"));
        }
    }
    let seen = t.assertions_seen();
    for id in sc.assertions {
        if !seen.iter().any(|s| s == id) {
            t.expect(false, &format!("registered assertion {id} never ran"));
        }
    }
}

/// Why a selection of scenarios cannot be run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectError {
    Unknown(String),
    /// Named for an in-process run, and it needs compose.
    ComposeOnly(String),
}

impl std::fmt::Display for SelectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SelectError::Unknown(id) => write!(f, "unknown scenario id {id}"),
            SelectError::ComposeOnly(id) => write!(f, "{id} runs over compose only"),
        }
    }
}

/// Resolve ids (`all` or names) against `table`. `all` includes what cannot run in
/// process (the runner notes it); naming such a scenario for such a run is an error.
pub fn select(
    table: &[Scenario],
    ids: &[String],
    mode: Mode,
) -> Result<Vec<Scenario>, SelectError> {
    let mut chosen = Vec::new();
    for id in ids {
        if id == "all" {
            chosen.extend(table.iter().cloned());
        } else if let Some(sc) = table.iter().find(|s| s.id.eq_ignore_ascii_case(id)) {
            if mode == Mode::InProcess && sc.topology == Topology::ComposeOnly {
                return Err(SelectError::ComposeOnly(sc.id.to_string()));
            }
            chosen.push(sc.clone());
        } else {
            return Err(SelectError::Unknown(id.clone()));
        }
    }
    Ok(chosen)
}

/// Resolve ids against the registered table and run them. An unknown id is an error
/// before anything runs.
pub fn run_selected(ids: &[String], mode: Mode, dir: Option<&Path>) -> Result<Summary, String> {
    run_chosen(
        &select(&registered(), ids, mode).map_err(|e| e.to_string())?,
        mode,
        dir,
    )
}

fn run_chosen(chosen: &[Scenario], mode: Mode, dir: Option<&Path>) -> Result<Summary, String> {
    match mode {
        Mode::InProcess => run_scenarios(chosen, dir),
        Mode::Network => {
            // The process environment (compose) carries the settings.
            let config = crate::demo::network_config()?;
            run_scenarios_with(
                chosen,
                dir,
                &mut |_| {
                    Ok(Box::new(http_env::HttpEnv::from_process_env(
                        config.clone(),
                    )))
                },
                &mut |_| {
                    Ok(Box::new(net_http_env::NetHttpEnv::from_process_env(
                        config.clone(),
                    )?))
                },
            )
        }
    }
}

/// The configuration of a network run: defaults, the config file, then `HW_*`.
pub fn network_config() -> Result<Config, String> {
    hw_sequencer::boot::load_config()
}

/// The id, title and topology of every registered scenario.
pub fn list() -> Vec<(&'static str, &'static str, Topology)> {
    registered()
        .iter()
        .map(|s| (s.id, s.title, s.topology))
        .collect()
}

/// `hw demo`: exits 0 only if at least one scenario ran and every one passed.
pub fn cli(
    ids: &[String],
    transcripts: &Path,
    in_process: bool,
    show_list: bool,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let io = |e: std::io::Error| CliError::Io(e.to_string());
    if show_list {
        for (id, title, topology) in list() {
            writeln!(out, "{id}\t{title}\t{}", topology.name()).map_err(io)?;
        }
        return Ok(());
    }
    let mode = if in_process {
        Mode::InProcess
    } else {
        Mode::Network
    };
    let ids: Vec<String> = if ids.is_empty() {
        return Err(CliError::Usage("name a scenario id or all".into()));
    } else {
        ids.to_vec()
    };
    let chosen = match select(&registered(), &ids, mode) {
        Ok(chosen) => chosen,
        Err(e) => {
            writeln!(out, "{}", Summary::default().last_line()).map_err(io)?;
            return Err(match e {
                SelectError::ComposeOnly(_) => CliError::Misused(e.to_string()),
                SelectError::Unknown(_) => CliError::Usage(e.to_string()),
            });
        }
    };
    match run_chosen(&chosen, mode, Some(transcripts)) {
        Ok(summary) => {
            for id in &summary.skipped {
                writeln!(out, "{}", SelectError::ComposeOnly(id.clone())).map_err(io)?;
            }
            writeln!(out, "{}", summary.last_line()).map_err(io)?;
            if summary.all_passed() {
                Ok(())
            } else {
                Err(CliError::Usage("a scenario did not pass".into()))
            }
        }
        Err(e) => {
            writeln!(out, "{}", Summary::default().last_line()).map_err(io)?;
            Err(CliError::Usage(e))
        }
    }
}

/// The configuration scenarios run under with default settings.
pub fn default_config() -> Result<Config, String> {
    let mut c = Config::default();
    c.apply_overrides(parse_settings(DEFAULT_SETTINGS).into_iter())
        .map_err(|e| e.to_string())?;
    Ok(c)
}

// ---- helpers shared by the scenarios ---------------------------------------------

/// A new party at one participant.
pub(crate) fn new_party(env: &mut dyn DemoEnv, who: Who, label: &str) -> Result<PartyId, String> {
    env.participant(who)
        .create_party(label)
        .map_err(|e| e.to_string())
}

/// `Create Iou { issuer, owner, amount }`.
pub(crate) fn iou_create(issuer: PartyId, owner: PartyId, amount: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer,
            owner,
            amount,
        }
        .to_bytes(),
    }
}

/// The record time of the latest batch in the feed (0 before the first).
pub(crate) fn latest_record_time(env: &mut dyn DemoEnv) -> u64 {
    env.batches(1).last().map_or(0, |b| b.header.last_time)
}

/// Submit through `who`, let the ledger order it, read the entry back from the
/// batch feed, and print what the ledger produced.
pub(crate) fn submit_and_read(
    env: &mut dyn DemoEnv,
    who: Who,
    req: &CommandRequest,
    t: &mut Transcript,
    what: &str,
) -> Result<Located, String> {
    let sid = env
        .participant(who)
        .submit_command(req)
        .map_err(|e| e.to_string())?;
    env.settle();
    let loc = submission_entry(env, &sid).ok_or("the submission is not in the batch feed")?;
    t.event(loc.entry.record_time, what);
    t.outcome(loc.entry.record_time, &loc.outcome(), loc.height);
    Ok(loc)
}
