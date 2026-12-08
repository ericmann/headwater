// SPDX-License-Identifier: Apache-2.0

//! `hw demo`: the scenario table, the in-process runner and the exit contract.

pub mod adversary_api;
pub mod blocks;
pub mod env;
pub mod http_env;
pub mod inproc;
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
pub mod s20;
pub mod transcript;

use crate::client::CommandRequest;
use crate::commands::CliError;
use env::{DemoEnv, Located, Who, submission_entry};
use hw_contracts::iou::IouArgs;
use hw_types::config::Config;
use hw_types::ids::PartyId;
use hw_types::records::Command;
use inproc::InProcEnv;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::Instant;
use transcript::{Transcript, summary_line};

/// One scenario: identity, the text of its settings file, and the code.
#[derive(Clone)]
pub struct Scenario {
    pub id: &'static str,
    pub title: &'static str,
    /// Appended to the default settings; `KEY=VALUE` lines.
    pub settings: &'static str,
    /// The ids of the numbered assertions the scenario makes (`S3-E1`, ...).
    pub assertions: &'static [&'static str],
    pub run: fn(&mut dyn DemoEnv, &mut Transcript),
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
        s20::scenario(),
    ]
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
/// scenario when `dir` is given.
pub fn run_scenarios(list: &[Scenario], dir: Option<&Path>) -> Result<Summary, String> {
    run_scenarios_in(list, dir, &mut |sc| {
        let mut settings = parse_settings(DEFAULT_SETTINGS);
        settings.extend(parse_settings(sc.settings));
        Ok(Box::new(InProcEnv::new(&settings)?))
    })
}

/// Builds the environment one scenario runs in.
pub type EnvFactory<'a> = dyn FnMut(&Scenario) -> Result<Box<dyn DemoEnv>, String> + 'a;

/// Run `list` against environments built by `make`, one per scenario.
pub fn run_scenarios_in(
    list: &[Scenario],
    dir: Option<&Path>,
    make: &mut EnvFactory<'_>,
) -> Result<Summary, String> {
    let mut summary = Summary::default();
    for sc in list {
        let mut env = make(sc)?;
        let budget_secs = env.config().demo.max_scenario_secs;
        let mut t = Transcript::with_title(sc.id, sc.title);
        t.register_assertions(sc.assertions);
        let started = Instant::now();
        let run = sc.run;
        let ran = catch_unwind(AssertUnwindSafe(|| run(env.as_mut(), &mut t)));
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
        summary.run += 1;
        summary.passed += usize::from(passed);
        summary.results.push((sc.id.to_string(), passed));
    }
    Ok(summary)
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

/// Resolve ids (`all` or names) against the registered table and run them. An
/// unknown id is an error before anything runs.
pub fn run_selected(ids: &[String], mode: Mode, dir: Option<&Path>) -> Result<Summary, String> {
    let table = registered();
    let mut chosen = Vec::new();
    for id in ids {
        if id == "all" {
            chosen.extend(table.iter().cloned());
        } else if let Some(sc) = table.iter().find(|s| s.id.eq_ignore_ascii_case(id)) {
            chosen.push(sc.clone());
        } else {
            return Err(format!("unknown scenario id {id}"));
        }
    }
    match mode {
        Mode::InProcess => run_scenarios(&chosen, dir),
        Mode::Network => {
            // The process environment (compose) carries the settings.
            let config = crate::demo::network_config()?;
            run_scenarios_in(&chosen, dir, &mut |_| {
                Ok(Box::new(http_env::HttpEnv::from_process_env(
                    config.clone(),
                )))
            })
        }
    }
}

/// The configuration of a network run: defaults, the config file, then `HW_*`.
pub fn network_config() -> Result<Config, String> {
    hw_sequencer::boot::load_config()
}

/// The id and title of every registered scenario.
pub fn list() -> Vec<(&'static str, &'static str)> {
    registered().iter().map(|s| (s.id, s.title)).collect()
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
        for (id, title) in list() {
            writeln!(out, "{id}\t{title}").map_err(io)?;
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
    match run_selected(&ids, mode, Some(transcripts)) {
        Ok(summary) => {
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
