// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The simulated quantum adversary (SPEC 6.5). It is handed a classical private key
//! `adversary.tau_ms` after it first observes the public key, through the escrow
//! file, and then tries the forgery a scenario asks for. It never receives a key
//! whose public half it has not seen on the wire or in the log.

pub mod escrow;
pub mod forge;
pub mod observe;

pub use escrow::{EscrowReader, Recovered, resolve_tau};
pub use forge::Victim;
pub use observe::{Observed, Sighting, Source};
