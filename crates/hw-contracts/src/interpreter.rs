// SPDX-License-Identifier: Apache-2.0

//! PROTO 10: authorization rules, atomic transactions, nested creates and exercises.

use crate::registry::Registry;
use hw_types::contract::Contract;
use hw_types::hash::HashFn;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::Command;
use hw_types::reject::Reject;
use hw_types::tags;
use std::collections::{BTreeMap, BTreeSet};

/// Guard against a choice body that exercises itself without end; not a protocol rule.
const MAX_NESTING: u32 = 32;

/// What a successful transaction did to the contract store.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Effects {
    /// New contracts still active at the end, in creation order.
    pub created: Vec<Contract>,
    /// Contracts of the store that the transaction archived.
    pub archived: Vec<ContractId>,
}

/// The view a choice body gets of the running transaction.
pub struct Ctx<'a> {
    registry: &'a Registry,
    store: &'a BTreeMap<ContractId, Contract>,
    hasher: &'a dyn HashFn,
    submission_id: &'a SubmissionId,
    record_time: u64,
    /// `Some` is a contract created in this transaction, `None` an archived one.
    overlay: BTreeMap<ContractId, Option<Contract>>,
    created_order: Vec<ContractId>,
    create_index: u32,
    authority: BTreeSet<PartyId>,
    depth: u32,
}

impl Ctx<'_> {
    pub fn record_time(&self) -> u64 {
        self.record_time
    }

    fn active(&self, id: &ContractId) -> Option<&Contract> {
        match self.overlay.get(id) {
            Some(entry) => entry.as_ref(),
            None => self.store.get(id),
        }
    }

    /// The contract, if it is active in this transaction. Reading authorizes nothing.
    pub fn fetch(&self, id: &ContractId) -> Option<Contract> {
        self.active(id).cloned()
    }

    /// Create a contract; every signatory must be in the current authority set.
    pub fn create(&mut self, template: &str, args: &[u8]) -> Result<ContractId, Reject> {
        let t = self.registry.get(template).ok_or(Reject::UnknownTemplate)?;
        t.check_create(args)?;
        let signatories = t.signatories(args)?;
        if !signatories.is_subset(&self.authority) {
            return Err(Reject::Authorization);
        }
        let observers = t.observers(args)?;
        let mut preimage = Vec::with_capacity(20);
        preimage.extend_from_slice(&self.submission_id.0);
        preimage.extend_from_slice(&self.create_index.to_be_bytes());
        let id = ContractId(self.hasher.h(tags::CONTRACT_ID, &preimage));
        self.create_index += 1;
        let contract = Contract {
            id,
            template: template.to_string(),
            args: args.to_vec(),
            signatories,
            observers,
            created_at: self.record_time,
        };
        self.overlay.insert(id, Some(contract));
        self.created_order.push(id);
        Ok(id)
    }

    /// Exercise a choice; its controllers must be in the current authority set.
    pub fn exercise(
        &mut self,
        contract_id: &ContractId,
        choice: &str,
        args: &[u8],
    ) -> Result<(), Reject> {
        let contract = self
            .active(contract_id)
            .cloned()
            .ok_or(Reject::ContractNotActive)?;
        let t = self
            .registry
            .get(&contract.template)
            .ok_or(Reject::UnknownTemplate)?;
        let ch = t.choice(choice).ok_or(Reject::UnknownChoice)?;
        let controllers = ch.controllers(&contract.args, args)?;
        if controllers.is_empty() || !controllers.is_subset(&self.authority) {
            return Err(Reject::Authorization);
        }
        if self.depth >= MAX_NESTING {
            return Err(Reject::ChoiceFailed);
        }
        if ch.consuming() {
            self.overlay.insert(*contract_id, None);
        }
        let mut inner: BTreeSet<PartyId> = contract.signatories.clone();
        inner.extend(controllers);
        let outer = std::mem::replace(&mut self.authority, inner);
        self.depth += 1;
        let result = ch.body(self, &contract, args);
        self.depth -= 1;
        self.authority = outer;
        result
    }
}

/// Run a command against the store with `authority` as the initial authority set.
/// Atomic: on any error nothing is returned.
pub fn interpret(
    registry: &Registry,
    store: &BTreeMap<ContractId, Contract>,
    hasher: &dyn HashFn,
    submission_id: &SubmissionId,
    record_time: u64,
    command: &Command,
    authority: &BTreeSet<PartyId>,
) -> Result<Effects, Reject> {
    let mut ctx = Ctx {
        registry,
        store,
        hasher,
        submission_id,
        record_time,
        overlay: BTreeMap::new(),
        created_order: Vec::new(),
        create_index: 0,
        authority: authority.clone(),
        depth: 0,
    };
    match command {
        Command::Create { template, args } => {
            ctx.create(template, args)?;
        }
        Command::Exercise {
            contract_id,
            choice,
            args,
        } => ctx.exercise(contract_id, choice, args)?,
        // Reassignment is not interpretation of a template (PROTO 15).
        Command::Unassign { .. } | Command::Assign { .. } | Command::Reclaim { .. } => {
            return Err(Reject::Malformed);
        }
    }
    let created = ctx
        .created_order
        .iter()
        .filter_map(|id| ctx.overlay.get(id).and_then(Clone::clone))
        .collect();
    let archived = ctx
        .overlay
        .iter()
        .filter(|(id, entry)| entry.is_none() && store.contains_key(id))
        .map(|(id, _)| *id)
        .collect();
    Ok(Effects { created, archived })
}

/// The template name and declared amount a command touches.
pub fn command_scope(
    registry: &Registry,
    store: &BTreeMap<ContractId, Contract>,
    command: &Command,
) -> Result<(String, Option<u64>), Reject> {
    match command {
        Command::Create { template, args } => {
            let t = registry.get(template).ok_or(Reject::UnknownTemplate)?;
            Ok((template.clone(), t.amount(args)?))
        }
        Command::Exercise { contract_id, .. } => {
            let c = store.get(contract_id).ok_or(Reject::ContractNotActive)?;
            let t = registry.get(&c.template).ok_or(Reject::UnknownTemplate)?;
            Ok((c.template.clone(), t.amount(&c.args)?))
        }
        Command::Unassign { .. } | Command::Assign { .. } | Command::Reclaim { .. } => {
            Err(Reject::Malformed)
        }
    }
}
