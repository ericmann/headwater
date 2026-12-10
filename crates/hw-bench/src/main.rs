// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `hw-bench`: run the benchmarks and write `results.json`.

use clap::{Parser, Subcommand};
use hw_bench::check::check;
use hw_bench::e2e::{HttpFeed, Rig};
use hw_bench::median::{Median, reduce};
use hw_bench::model::Results;
use hw_bench::reassign::HttpRig;
use hw_bench::report::{profile_tables, render, render_side_by_side};
use hw_bench::thresholds::{Thresholds, rewrite_only};
use hw_bench::{
    E2eSelection, config_from_env, load_results, results_path, run_domain_scaling,
    run_e2e_measurements, run_inprocess, run_reassign, run_static, write_results,
};
use hw_bench::{digest_sweep, domain_scaling, sweeps};
use hw_cli::client::HttpParticipant;
use hw_cli::envnames;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "hw-bench", about = "Headwater benchmarks")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Measurements 1, 2, 6 and the static part of 7.
    Static {
        /// Small operation counts, to check that the machinery works.
        #[arg(long)]
        quick: bool,
        /// Directory holding `results.json`; written or updated.
        #[arg(long)]
        out: PathBuf,
    },
    /// Measurement 3 (in-process throughput) and the arithmetic rows 8 and 9.
    Inprocess {
        /// Small operation counts, to check that the machinery works.
        #[arg(long)]
        quick: bool,
        /// Directory holding `results.json`; written or updated.
        #[arg(long)]
        out: PathBuf,
    },
    /// Measurements 4 and 5 over the running compose topology.
    E2e {
        /// Short runs come from the environment (`HW_BENCH_*`); this only labels the file.
        #[arg(long)]
        quick: bool,
        /// Directory holding `results.json`; written or updated.
        #[arg(long)]
        out: PathBuf,
        /// Run this mode only, and keep the other rows of the file.
        #[arg(long, conflicts_with = "lane_sweep")]
        mode: Option<String>,
        /// Run the lane sweep only.
        #[arg(long)]
        lane_sweep: bool,
    },
    /// Reassignment round trips over the running network topology.
    Reassign {
        /// A share of `bench.reassign_count`.
        #[arg(long)]
        quick: bool,
        /// Directory holding `results.json`; written or updated.
        #[arg(long)]
        out: PathBuf,
    },
    /// Domain scaling over `--domains` running topologies, or the counts to run.
    DomainScaling {
        /// Only labels the file; the durations come from the environment.
        #[arg(long)]
        quick: bool,
        /// Directory holding `results.json`; written or updated.
        #[arg(long, required_unless_present = "list")]
        out: Option<PathBuf>,
        /// How many domains are up.
        #[arg(long, required_unless_present = "list")]
        domains: Option<u64>,
        /// Print `bench.domain_sweep` and do nothing else.
        #[arg(long)]
        list: bool,
    },
    /// Print `bench.duration_secs` as the environment configures it, for `bench.sh`.
    Duration,
    /// Render `RESULTS.md` from one results file, or from several runs and their median.
    Report {
        /// The `results.json` to read (one run).
        #[arg(long = "in", conflicts_with_all = ["median", "runs"], required_unless_present = "median")]
        input: Option<PathBuf>,
        /// A `median.json`; the runs it reduces are given with `--runs`.
        #[arg(long, requires = "runs")]
        median: Option<PathBuf>,
        /// The results files of the runs, in the order of their columns.
        #[arg(long, num_args = 1..)]
        runs: Vec<PathBuf>,
        /// The Markdown file to write.
        #[arg(long)]
        out: PathBuf,
    },
    /// Write the profile comparison table and the after-quantum-day table, as Markdown and CSV.
    Profiles {
        /// The `median.json` of the runs.
        #[arg(long)]
        median: PathBuf,
        /// The results files of the runs the median reduces.
        #[arg(long, num_args = 1..)]
        runs: Vec<PathBuf>,
        /// The directory to write `profiles.md`, `profiles.csv`, `after-quantum-day.md` and
        /// `after-quantum-day.csv` into.
        #[arg(long)]
        out: PathBuf,
    },
    /// Time `state_digest` and the apply rate against the number of active contracts.
    DigestSweep {
        /// Small counts, to check that the machinery works.
        #[arg(long)]
        quick: bool,
    },
    /// Resolve the evidence slots from transcripts and a median file.
    Evidence {
        /// A directory with `<scenario>.json` for each scenario.
        #[arg(long)]
        transcripts: PathBuf,
        /// The `median.json` of the benchmark runs.
        #[arg(long)]
        median: PathBuf,
        #[arg(long)]
        commit: String,
        /// The output of `uname -srm`.
        #[arg(long)]
        uname: String,
        #[arg(long)]
        docker_version: String,
        /// The directory to write `machine.json`, `slots.json` and `EVIDENCE.md` into.
        #[arg(short = 'o', long)]
        out: PathBuf,
    },
    /// Compare a results file with the committed thresholds.
    Check {
        #[arg(long)]
        results: PathBuf,
        #[arg(long)]
        thresholds: PathBuf,
    },
    /// Write `[sizes]` and the baseline table of a median file into a thresholds file.
    Thresholds {
        /// The `median.json` to take the values from.
        #[arg(long)]
        median: PathBuf,
        /// The thresholds file to create or update; its other tables are kept.
        #[arg(long)]
        out: PathBuf,
        /// Rewrite only the keys starting with this prefix; every other line is kept
        /// byte for byte.
        #[arg(long)]
        only: Option<String>,
    },
    /// Reduce the results of several runs of one commit to `median.json`.
    Median {
        /// The `results.json` of every run.
        #[arg(long, num_args = 0..)]
        runs: Vec<PathBuf>,
        /// The file to write.
        #[arg(short = 'o', long)]
        out: PathBuf,
    },
}

/// Three participants and the sequencer's feed, from the environment compose provides.
fn http_rig(config: &hw_types::config::Config) -> Rig {
    let timeout = hw_cli::commands::http_timeout(config);
    let urls = [
        envnames::var_or(
            envnames::PARTICIPANT_A_URL,
            envnames::DEFAULT_PARTICIPANT_A_URL,
        ),
        envnames::var_or(
            envnames::PARTICIPANT_B_URL,
            envnames::DEFAULT_PARTICIPANT_B_URL,
        ),
        envnames::var_or(
            envnames::PARTICIPANT_C_URL,
            envnames::DEFAULT_PARTICIPANT_C_URL,
        ),
    ];
    Rig {
        participants: urls
            .iter()
            .map(|u| Box::new(HttpParticipant::new(u, timeout)) as hw_bench::e2e::Participant)
            .collect(),
        feed: Box::new(HttpFeed::new(&envnames::var_or(
            envnames::SEQUENCER_URL,
            envnames::DEFAULT_SEQUENCER_URL,
        ))),
    }
}

/// The participants and feed of one domain of the scaling measurement.
fn domain_rig(config: &hw_types::config::Config, index: u64) -> Rig {
    let timeout = hw_cli::commands::http_timeout(config);
    let (sequencer, participants) = domain_scaling::service_urls(index);
    Rig {
        participants: participants
            .iter()
            .map(|u| Box::new(HttpParticipant::new(u, timeout)) as hw_bench::e2e::Participant)
            .collect(),
        feed: Box::new(HttpFeed::new(&sequencer)),
    }
}

fn run(cli: &Cli) -> Result<(), String> {
    match &cli.command {
        Cmd::Static { quick, out } => {
            let config = config_from_env()?;
            let results = run_static(load_results(out)?, &config, *quick)?;
            write_results(out, &results)?;
            println!("wrote {}", results_path(out).display());
            Ok(())
        }
        Cmd::Inprocess { quick, out } => {
            let config = config_from_env()?;
            let results = run_inprocess(load_results(out)?, &config, *quick)?;
            write_results(out, &results)?;
            println!("wrote {}", results_path(out).display());
            Ok(())
        }
        Cmd::E2e {
            quick,
            out,
            mode,
            lane_sweep,
        } => {
            let config = config_from_env()?;
            let mut rig = http_rig(&config);
            let selection = match (mode, lane_sweep) {
                (Some(mode), _) => E2eSelection::Mode(mode.clone()),
                (None, true) => E2eSelection::LaneSweep,
                (None, false) => E2eSelection::All,
            };
            let results =
                run_e2e_measurements(load_results(out)?, &config, *quick, &selection, &mut rig)?;
            write_results(out, &results)?;
            println!("wrote {}", results_path(out).display());
            Ok(())
        }
        Cmd::Reassign { quick, out } => {
            let config = config_from_env()?;
            let mut rig = HttpRig::new(
                &envnames::var_or(
                    envnames::PARTICIPANT_A_URL,
                    envnames::DEFAULT_PARTICIPANT_A_URL,
                ),
                &envnames::var_or(envnames::NETWORK, envnames::DEFAULT_NETWORK),
                envnames::var_or(envnames::GOVERNANCE_DIR, envnames::DEFAULT_GOVERNANCE_DIR).into(),
                &config,
            )?;
            let results = run_reassign(load_results(out)?, &config, *quick, &mut rig)?;
            write_results(out, &results)?;
            println!("wrote {}", results_path(out).display());
            Ok(())
        }
        Cmd::Duration => {
            println!("{}", config_from_env()?.bench.duration_secs);
            Ok(())
        }
        Cmd::DomainScaling {
            quick,
            out,
            domains,
            list,
        } => {
            let config = config_from_env()?;
            if *list {
                let counts: Vec<String> = config
                    .bench
                    .domain_sweep
                    .iter()
                    .map(u32::to_string)
                    .collect();
                println!("{}", counts.join(" "));
                return Ok(());
            }
            let (Some(out), Some(domains)) = (out, domains) else {
                return Err("name --out and --domains".to_string());
            };
            let mut rigs: Vec<Rig> = (1..=*domains).map(|d| domain_rig(&config, d)).collect();
            let results = run_domain_scaling(load_results(out)?, &config, *quick, &mut rigs)?;
            write_results(out, &results)?;
            println!("wrote {}", results_path(out).display());
            Ok(())
        }
        Cmd::Report {
            input,
            median,
            runs,
            out,
        } => {
            let report = match (input, median) {
                (Some(input), None) => render(&read_results(input)?),
                (None, Some(median)) => {
                    let text = std::fs::read_to_string(median)
                        .map_err(|e| format!("read {}: {e}", median.display()))?;
                    let median = Median::from_json(&text)
                        .map_err(|e| format!("{}: {e}", median.display()))?;
                    let runs: Vec<Results> = runs
                        .iter()
                        .map(|p| read_results(p))
                        .collect::<Result<_, _>>()?;
                    render_side_by_side(&median, &runs)
                }
                _ => return Err("name --in, or --median with --runs".to_string()),
            };
            write_text(out, &report)
        }
        Cmd::Evidence {
            transcripts,
            median,
            commit,
            uname,
            docker_version,
            out,
        } => {
            let text = std::fs::read_to_string(median)
                .map_err(|e| format!("read {}: {e}", median.display()))?;
            let median =
                Median::from_json(&text).map_err(|e| format!("{}: {e}", median.display()))?;
            let evidence = hw_bench::evidence::build(&hw_bench::evidence::Inputs {
                transcripts,
                median: &median,
                commit,
                uname,
                docker_version,
            })?;
            hw_bench::evidence::write(out, &evidence)?;
            println!("wrote {}", out.display());
            Ok(())
        }
        Cmd::Profiles { median, runs, out } => {
            let text = std::fs::read_to_string(median)
                .map_err(|e| format!("read {}: {e}", median.display()))?;
            let median =
                Median::from_json(&text).map_err(|e| format!("{}: {e}", median.display()))?;
            let runs: Vec<Results> = runs
                .iter()
                .map(|p| read_results(p))
                .collect::<Result<_, _>>()?;
            hw_bench::evidence::write_profile_tables(out, &profile_tables(&median, &runs))?;
            println!("wrote {}", out.display());
            Ok(())
        }
        Cmd::DigestSweep { quick } => {
            let config = config_from_env()?;
            let (counts, probe): (&[u64], u64) = if *quick {
                (
                    &sweeps::DIGEST_SWEEP_COUNTS_QUICK,
                    sweeps::DIGEST_SWEEP_PROBE_QUICK,
                )
            } else {
                (&sweeps::DIGEST_SWEEP_COUNTS, sweeps::DIGEST_SWEEP_PROBE)
            };
            let rows = digest_sweep::measure(&config, counts, sweeps::DIGEST_SWEEP_RUNS, probe)?;
            print!("{}", digest_sweep::render(&rows));
            Ok(())
        }
        Cmd::Check {
            results,
            thresholds,
        } => {
            let config = config_from_env()?;
            let results = read_results(results)?;
            let text = std::fs::read_to_string(thresholds)
                .map_err(|e| format!("read {}: {e}", thresholds.display()))?;
            let thresholds = Thresholds::parse(&text)?;
            let outcome = check(&results, &thresholds, config.bench.floor_ratio_ppm);
            print!("{}", outcome.render());
            if outcome.verdict().1 {
                Ok(())
            } else {
                std::process::exit(1)
            }
        }
        Cmd::Thresholds { median, out, only } => {
            let text = std::fs::read_to_string(median)
                .map_err(|e| format!("read {}: {e}", median.display()))?;
            let median =
                Median::from_json(&text).map_err(|e| format!("{}: {e}", median.display()))?;
            if let Some(prefix) = only {
                let current = std::fs::read_to_string(out)
                    .map_err(|e| format!("read {}: {e}", out.display()))?;
                return write_text(out, &rewrite_only(&current, &median, prefix)?);
            }
            let base = match std::fs::read_to_string(out) {
                Ok(text) => Thresholds::parse(&text)?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Thresholds::default(),
                Err(e) => return Err(format!("read {}: {e}", out.display())),
            };
            write_text(out, &base.from_median(&median).to_toml()?)
        }
        Cmd::Median { runs, out } => {
            let runs: Vec<Results> = runs
                .iter()
                .map(|p| read_results(p))
                .collect::<Result<_, _>>()?;
            let median = reduce(&runs)?;
            write_text(out, &median.to_json()?)
        }
    }
}

fn read_results(path: &std::path::Path) -> Result<Results, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    Results::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_text(out: &std::path::Path, text: &str) -> Result<(), String> {
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    std::fs::write(out, text).map_err(|e| format!("write {}: {e}", out.display()))?;
    println!("wrote {}", out.display());
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(&cli) {
        eprintln!("hw-bench: {e}");
        std::process::exit(1);
    }
}
