// SPDX-License-Identifier: Apache-2.0

//! Generate Rust from the vendored Daml-LF definitions with `protox`, so no `protoc`
//! is needed. The descriptor set is kept for counting the forms the format defines.

use prost::Message;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=proto");
    let set = protox::compile(
        ["com/digitalasset/daml/lf/archive/daml_lf.proto"],
        ["proto"],
    )?;
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(out.join("descriptors.bin"), set.encode_to_vec())?;
    prost_build::Config::new().compile_fds(set)?;
    Ok(())
}
