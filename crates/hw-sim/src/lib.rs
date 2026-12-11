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

pub use faults::{AssignFault, Fault, FaultPlan, Planned};
pub use invariants::NodeView;
pub use model::{
    Decision, IouView, LaneKind, Model, ModelContract, ModelLane, ModelLink, Moved, contract_id,
};
pub use oracle::{
    AssignClaim, Expect, LinkClaim, ReclaimClaim, UnassignClaim, expect, expect_assign,
    expect_delegation, expect_link, expect_reclaim, expect_retirement, expect_unassign,
};
pub use rng::SimRng;
pub use runner::{
    DomainLog, FaultRecord, Intent, Params, RunResult, Violation, check_batch, check_replay, run,
};
pub use workload::{Directory, Forgery, Generator, Move, Network, Step, StepKind};
pub use world::{SimAlgs, SimLink, World, v2_algorithms};
