// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `hw-bench`: run the benchmarks and write `results.json`.

use clap::{Parser, Subcommand};
use hw_bench::e2e::{HttpFeed, Rig};
use hw_bench::model::Results;
use hw_bench::report::render;
use hw_bench::{
    config_from_env, load_results, results_path, run_e2e_measurements, run_inprocess, run_static,
    write_results,
};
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
    },
    /// Render `RESULTS.md` from a results file.
    Report {
        /// The `results.json` to read.
        #[arg(long = "in")]
        input: PathBuf,
        /// The Markdown file to write.
        #[arg(long)]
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
        Cmd::E2e { quick, out } => {
            let config = config_from_env()?;
            let mut rig = http_rig(&config);
            let results = run_e2e_measurements(load_results(out)?, &config, *quick, &mut rig)?;
            write_results(out, &results)?;
            println!("wrote {}", results_path(out).display());
            Ok(())
        }
        Cmd::Report { input, out } => {
            let text = std::fs::read_to_string(input)
                .map_err(|e| format!("read {}: {e}", input.display()))?;
            let report = render(&Results::from_json(&text)?);
            if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)
                    .map_err(|e| format!("create {}: {e}", dir.display()))?;
            }
            std::fs::write(out, report).map_err(|e| format!("write {}: {e}", out.display()))?;
            println!("wrote {}", out.display());
            Ok(())
        }
    }
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(&cli) {
        eprintln!("hw-bench: {e}");
        std::process::exit(1);
    }
}
