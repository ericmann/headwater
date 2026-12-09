// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The ordering service: orders envelopes, assigns record time, builds and attests
//! batches. It decides no validity itself; `hw_ledger::apply` does.

pub mod boot;
pub mod clock;
pub mod core;
pub mod http;
pub mod log;

pub use clock::{Clock, SystemClock, TestClock};
pub use core::{SealKeys, Sequencer, genesis_version, key_rows, make_domain_genesis, make_genesis};
pub use hw_types::genesis::SealedForm;
