// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use clap::Parser;
use hw_cli::commands::{Cli, run};

fn main() {
    let cli = Cli::parse();
    let mut out = std::io::stdout();
    if let Err(e) = run(&cli, &mut out) {
        eprintln!("hw: {e}");
        std::process::exit(e.exit_status());
    }
}
