// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Contract templates and the authority-set interpreter (PROTO section 10).
//! Pure: no clock, no randomness, hashing through `hw_types::hash::HashFn`.

pub mod interpreter;
pub mod iou;
pub mod proposal;
pub mod registry;
pub mod swap;
pub mod template;
pub mod treasury;

pub use interpreter::{Ctx, Effects, command_scope, interpret};
pub use registry::Registry;
pub use template::{Choice, Template};
