// SPDX-License-Identifier: Apache-2.0

//! PROTO 15.1: `Unassign` on the source. One test per step, asserting the code and
//! that nothing but the consumed links changed, and one per adjacent pair.

mod common;

use common::{Lane, Net, Party, any, party};
use hw_contracts::treasury::TreasuryArgs;
use hw_ledger::build::unassign_command;
use hw_ledger::hashes::reassignment_id;
use hw_ledger::state_digest;
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, DomainId};
use hw_types::records::{Command, Inbound, Scope};
use hw_types::reject::{Outcome, Reject};

const AMOUNT: u64 = 100;

struct Rig {
    net: Net,
    issuer: Party,
    owner: Party,
    issuer_lane: Lane,
    owner_lane: Lane,
    iou: Contract,
}

/// Domain 0 holds an `Iou` issued to `owner` and records domain 1.
fn rig() -> Rig {
    let mut net = Net::new(3);
    let (issuer, owner) = (party(1), party(2));
    net.register(0, &issuer);
    net.register(0, &owner);
    let mut issuer_lane = net.chain_lane(0, &issuer, any());
    let owner_lane = net.chain_lane(0, &owner, any());
    let iou = net.iou(0, &mut issuer_lane, issuer.id, owner.id, AMOUNT);
    net.link(0, 1, Inbound::Any, true);
    Rig {
        net,
        issuer,
        owner,
        issuer_lane,
        owner_lane,
        iou,
    }
}

impl Rig {
    fn good(&self) -> Command {
        unassign_command(&self.iou, self.net.id(1))
    }

    fn by_owner(&mut self, command: Command) -> Outcome {
        self.net.submit(0, &mut [&mut self.owner_lane], command).0
    }

    fn refused(&mut self, command: Command, code: Reject) {
        let before = self.net.snapshot(0);
        assert_eq!(self.by_owner(command), Outcome::Rejected(code));
        assert_eq!(self.net.snapshot(0), before);
    }
}

fn with(command: Command, target: Option<DomainId>, digest: Option<[u8; 32]>) -> Command {
    let Command::Unassign {
        contract_id,
        target: t,
        contract_digest,
    } = command
    else {
        panic!("not an unassign");
    };
    Command::Unassign {
        contract_id,
        target: target.unwrap_or(t),
        contract_digest: digest.unwrap_or(contract_digest),
    }
}

#[test]
fn unassign_step_1_contract_not_active() {
    let mut r = rig();
    let mut gone = r.iou.clone();
    gone.id = ContractId([9; 32]);
    let command = unassign_command(&gone, r.net.id(1));
    r.refused(command, Reject::ContractNotActive);
}

#[test]
fn unassign_step_2_target_is_this_domain() {
    let mut r = rig();
    let command = unassign_command(&r.iou, r.net.id(0));
    r.refused(command, Reject::BadArgs);
}

#[test]
fn unassign_step_2_digest_mismatch() {
    let mut r = rig();
    let command = with(r.good(), None, Some([0; 32]));
    r.refused(command, Reject::BadArgs);
}

#[test]
fn unassign_step_3_no_link_for_target() {
    let mut r = rig();
    let command = unassign_command(&r.iou, r.net.id(2));
    r.refused(command, Reject::UnknownDomain);
}

#[test]
fn unassign_step_3_inactive_link() {
    let mut r = rig();
    r.net.link(0, 1, Inbound::Any, false);
    let command = r.good();
    r.refused(command, Reject::UnknownDomain);
}

/// A `Treasury` of one member, which is not reassignable.
fn treasury(r: &mut Rig) -> Contract {
    let command = Command::Create {
        template: "Treasury".into(),
        args: TreasuryArgs {
            treasury_party: r.issuer.id,
            members: vec![r.owner.id],
            threshold: 1,
            label: "ops".into(),
        }
        .to_bytes(),
    };
    let (outcome, _) = r
        .net
        .submit(0, &mut [&mut r.issuer_lane, &mut r.owner_lane], command);
    assert_eq!(outcome, Outcome::Accepted);
    r.net.domains[0]
        .state
        .contracts
        .values()
        .find(|c| c.template == "Treasury")
        .unwrap()
        .clone()
}

#[test]
fn unassign_step_4_not_reassignable() {
    let mut r = rig();
    let treasury = treasury(&mut r);
    let command = unassign_command(&treasury, r.net.id(1));
    r.refused(command, Reject::NotReassignable);
}

#[test]
fn unassign_step_4_reassigner_not_authorizing() {
    let mut r = rig();
    let command = r.good();
    let before = r.net.snapshot(0);
    // The issuer signs, but the reassigner of an Iou is its owner.
    let (outcome, _) = r.net.submit(0, &mut [&mut r.issuer_lane], command);
    assert_eq!(outcome, Outcome::Rejected(Reject::Authorization));
    assert_eq!(r.net.snapshot(0), before);
}

#[test]
fn unassign_steps_1_and_2_yield_step_1() {
    let mut r = rig();
    let mut gone = r.iou.clone();
    gone.id = ContractId([9; 32]);
    let command = unassign_command(&gone, r.net.id(0));
    r.refused(command, Reject::ContractNotActive);
}

#[test]
fn unassign_steps_2_and_3_yield_step_2() {
    let mut r = rig();
    // A wrong digest towards a domain with no link.
    let command = with(r.good(), Some(r.net.id(2)), Some([0; 32]));
    r.refused(command, Reject::BadArgs);
}

#[test]
fn unassign_steps_3_and_4_yield_step_3() {
    let mut r = rig();
    let treasury = treasury(&mut r);
    let command = unassign_command(&treasury, r.net.id(2));
    r.refused(command, Reject::UnknownDomain);
}

#[test]
fn unassign_moves_the_contract_to_outbound() {
    let mut r = rig();
    let command = r.good();
    assert_eq!(r.by_owner(command), Outcome::Accepted);
    let state = &r.net.domains[0].state;
    assert!(!state.contracts.contains_key(&r.iou.id));
    let record_time = r.net.domains[0].now;
    let id = reassignment_id(&r.net.id(0), &r.net.id(1), &r.iou.id, record_time);
    assert_eq!(state.outbound.len(), 1);
    assert_eq!(state.outbound[&id], r.iou);
    assert!(state.inbound.is_empty());
}

#[test]
fn unassign_by_an_out_of_scope_lane_is_rejected() {
    let mut r = rig();
    for scope in [
        Scope {
            templates: vec!["Iou".into()],
            max_amount: Some(AMOUNT - 1),
        },
        Scope {
            templates: vec!["Treasury".into()],
            max_amount: None,
        },
    ] {
        let mut narrow = r.net.chain_lane(0, &r.owner.clone(), scope);
        let command = r.good();
        let before = r.net.snapshot(0);
        let (outcome, _) = r.net.submit(0, &mut [&mut narrow], command);
        assert_eq!(outcome, Outcome::Rejected(Reject::OutOfScope));
        assert_eq!(r.net.snapshot(0), before);
    }
}

#[test]
fn reassignment_maps_are_not_in_the_state_digest() {
    let mut r = rig();
    let command = r.good();
    assert_eq!(r.by_owner(command), Outcome::Accepted);
    let mut bare = r.net.domains[0].state.clone();
    assert!(!bare.outbound.is_empty());
    let with_maps = state_digest(&bare);
    bare.outbound.clear();
    bare.links.clear();
    assert_eq!(state_digest(&bare), with_maps);
}

#[test]
fn unassign_by_a_lane_scoped_to_exactly_the_contract_is_accepted() {
    // Rule 12 reads the moved contract's own template and amount.
    let mut r = rig();
    let scope = Scope {
        templates: vec!["Iou".into()],
        max_amount: Some(AMOUNT),
    };
    let mut narrow = r.net.chain_lane(0, &r.owner.clone(), scope);
    let command = r.good();
    let (outcome, _) = r.net.submit(0, &mut [&mut narrow], command);
    assert_eq!(outcome, Outcome::Accepted);
}
