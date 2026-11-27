// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The participant: the only process that holds root keys and lane seeds. It signs,
//! submits, verifies every batch and replays it. It makes no validity decision.

pub mod keystore;
pub mod link;
pub mod node;

pub use keystore::Keystore;
pub use link::{InMemoryLink, SequencerLink};
pub use node::{Entropy, NodeError, Participant, PartyStatus, SubmissionStatus};
