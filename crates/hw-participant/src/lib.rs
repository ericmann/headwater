// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The participant: the only process that holds root keys and lane seeds. It signs,
//! submits, verifies every batch and replays it. It makes no validity decision.

pub mod api;
pub mod debug;
pub mod domains;
pub mod escrow;
pub mod http_link;
pub mod keystore;
pub mod lanes;
pub mod link;
pub mod node;
pub mod reassign;

pub use api::{ApiState, router};
pub use debug::{DebugHooks, LaneSelector, parse_reassign_pause};
pub use domains::{DomainSpec, DomainSummary, Domains, parse_domains};
pub use escrow::EscrowSink;
pub use http_link::HttpLink;
pub use keystore::Keystore;
pub use lanes::{LaneInfo, LaneKind, LaneRequest, PartyLanes, ReanchorEvent, SubmitError};
pub use link::{InMemoryLink, SequencerLink};
pub use node::{Entropy, NodeError, NodeParts, Participant, PartyStatus, SubmissionStatus};
pub use reassign::ReassignError;
pub use reassign::journal::{Journal, JournalEntry, ReassignState, Sent};
