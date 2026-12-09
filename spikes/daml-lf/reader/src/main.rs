// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Read a DAR, decode its Daml-LF archives and print each template of the main package,
//! then count the language forms those templates reach. Nothing is executed.
//!
//! The archive's SHA-256 is not recomputed here.

mod forms;
mod package;
mod show;

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: daml-lf-reader <file.dar>")?;
    let dar = package::Dar::open(&path)?;
    let main = dar.main_package()?;

    println!(
        "main package: {} {} ({})",
        main.name(),
        main.version(),
        main.id
    );
    println!("Daml-LF version: 2.{}", main.minor);
    println!("packages in the DAR: {}", dar.packages.len());
    let mut versions = std::collections::BTreeMap::new();
    for p in dar.packages.values() {
        *versions.entry(format!("2.{}", p.minor)).or_insert(0u32) += 1;
    }
    for (version, count) in &versions {
        println!("  Daml-LF {version}: {count}");
    }

    let templates = show::templates(&dar, main)?;
    if templates == 0 {
        return Err("no template found in the main package".into());
    }
    forms::report(&dar, main)?;
    Ok(())
}
