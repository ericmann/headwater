// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The participant: the only process that holds root keys and lane seeds. It signs,
//! submits, verifies every batch and replays it. It makes no validity decision.

pub mod escrow;
pub mod keystore;
pub mod lanes;
pub mod link;
pub mod node;

pub use escrow::EscrowSink;
pub use keystore::Keystore;
pub use lanes::{LaneInfo, LaneKind, LaneRequest, PartyLanes, SubmitError};
pub use link::{InMemoryLink, SequencerLink};
pub use node::{Entropy, NodeError, Participant, PartyStatus, SubmissionStatus};
