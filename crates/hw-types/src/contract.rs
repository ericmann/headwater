// SPDX-License-Identifier: Apache-2.0

//! PROTO 10: the stored contract.

use crate::ids::{ContractId, PartyId};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contract {
    pub id: ContractId,
    pub template: String,
    pub args: Vec<u8>,
    pub signatories: BTreeSet<PartyId>,
    pub observers: BTreeSet<PartyId>,
    pub created_at: u64,
}

codec!(Contract {
    id: ContractId,
    template: String,
    args: Vec<u8>,
    signatories: BTreeSet<PartyId>,
    observers: BTreeSet<PartyId>,
    created_at: u64,
});
