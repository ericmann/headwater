// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! The deterministic simulation: a seeded workload, injected faults and independent
//! invariant checks against an in-memory network (SPEC 6.3). Everything it does comes
//! from one `u64` seed: it reads no clock and no operating-system randomness.

pub mod cli;
pub mod faults;
pub mod invariants;
pub mod model;
pub mod oracle;
pub mod rng;
pub mod runner;
pub mod workload;
pub mod world;

pub use faults::{Fault, FaultPlan, Planned};
pub use invariants::NodeView;
pub use model::{IouView, LaneKind, Model, ModelContract, ModelLane, contract_id};
pub use oracle::{Expect, expect};
pub use rng::SimRng;
pub use runner::{DomainLog, FaultRecord, Intent, Params, RunResult, Violation, run};
pub use workload::{Directory, Generator, Step, StepKind};
pub use world::{SimLink, World};
