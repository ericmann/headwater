// SPDX-License-Identifier: Apache-2.0

//! The template and choice traits. A template is native Rust registered at build time.

use crate::interpreter::Ctx;
use hw_types::contract::Contract;
use hw_types::ids::PartyId;
use hw_types::reject::Reject;
use std::collections::BTreeSet;

/// A contract template. Undecodable arguments are `Reject::BadArgs`.
pub trait Template: Sync {
    fn name(&self) -> &'static str;
    fn signatories(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject>;
    fn observers(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject>;
    /// The declared `amount` argument, if the template has one.
    fn amount(&self, args: &[u8]) -> Result<Option<u64>, Reject>;
    /// The parties who may move a contract to another domain. Empty means the template
    /// is not reassignable.
    fn reassigners(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject>;
    /// Template-specific validity of a new contract's arguments.
    fn check_create(&self, args: &[u8]) -> Result<(), Reject>;
    fn choice(&self, name: &str) -> Option<&dyn Choice>;
}

/// One choice of a template.
pub trait Choice: Sync {
    fn consuming(&self) -> bool;
    fn controllers(
        &self,
        contract_args: &[u8],
        choice_args: &[u8],
    ) -> Result<BTreeSet<PartyId>, Reject>;
    /// Runs with the authority set of the contract's signatories plus the controllers.
    /// A failure of the body's own logic is `Reject::ChoiceFailed`.
    fn body(
        &self,
        ctx: &mut Ctx<'_>,
        contract: &Contract,
        choice_args: &[u8],
    ) -> Result<(), Reject>;
}
