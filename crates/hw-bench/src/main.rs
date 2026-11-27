// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `hw-bench`: run the benchmarks and write `results.json`.

use clap::{Parser, Subcommand};
use hw_bench::{
    config_from_env, load_results, results_path, run_inprocess, run_static, write_results,
};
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
    }
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(&cli) {
        eprintln!("hw-bench: {e}");
        std::process::exit(1);
    }
}
