// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The simulated quantum adversary (SPEC 6.5). It is handed a classical private key
//! `adversary.tau_ms` after it first observes the public key, through the escrow
//! file, and then tries the forgery a scenario asks for. It never receives a key
//! whose public half it has not seen on the wire or in the log.

pub mod api;
pub mod escrow;
pub mod forge;
pub mod frontrun;
pub mod observe;
pub mod tap;
pub mod upstream;

pub use api::{ApiState, router};
pub use escrow::{EscrowReader, Recovered, resolve_tau};
pub use forge::Victim;
pub use frontrun::{FrontRun, FrontRunError, Plan, front_run};
pub use observe::{Observed, Sighting, Source};
pub use tap::Tap;
pub use upstream::{HttpUpstream, MemoryUpstream, QueueAccess, Upstream};

use std::time::{SystemTime, UNIX_EPOCH};

/// The adversary's own wall clock in microseconds, for sightings on the wire.
pub fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_micros()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}
