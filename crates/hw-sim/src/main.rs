// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use hw_ledger::Canonical;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = hw_sim::cli::run_cli(&args, Arc::new(Canonical), &mut std::io::stdout());
    std::process::exit(code);
}
