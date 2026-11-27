// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The adversary service is wired up in a later task; this binary only reports that.

fn main() {
    eprintln!("hw-adversary: the service loop is not wired up yet");
    std::process::exit(2);
}
