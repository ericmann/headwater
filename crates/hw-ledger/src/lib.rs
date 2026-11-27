// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The pure ledger: state, validation rules, batches and evidence (SPEC 6.2).

pub mod apply;
pub mod batch;
pub mod build;
pub mod digest;
pub mod evidence;
pub mod hashes;
pub mod identity;
pub mod interpret;
pub mod merkle;
pub mod state;
pub mod submission;

pub use apply::apply;
pub use digest::state_digest;
pub use state::{Lane, PartyRecord, Rules, State, genesis_state};
