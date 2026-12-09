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
pub mod links;
pub mod merkle;
pub mod quantum_day;
pub mod reassign;
pub mod state;
pub mod submission;

pub use apply::apply;
pub use batch::{
    Applier, Canonical, Divergence, build_batch, build_batch_with, verify_and_replay,
    verify_and_replay_with,
};
pub use digest::state_digest;
pub use state::{InboundDecision, Lane, LinkState, PartyRecord, Rules, State, genesis_state};
