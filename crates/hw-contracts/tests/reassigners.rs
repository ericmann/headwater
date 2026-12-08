// SPDX-License-Identifier: Apache-2.0

//! PROTO 10: who may move a contract to another domain.

use hw_contracts::Registry;
use hw_contracts::iou::IouArgs;
use hw_contracts::proposal::{Action, ProposalArgs};
use hw_contracts::swap::SwapArgs;
use hw_contracts::treasury::TreasuryArgs;
use hw_types::ids::{ContractId, PartyId};
use hw_types::reject::Reject;
use std::collections::BTreeSet;

fn p(n: u8) -> PartyId {
    PartyId([n; 32])
}

fn reassigners(template: &str, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
    Registry::builtin()
        .get(template)
        .unwrap_or_else(|| panic!("{template} is not built in"))
        .reassigners(args)
}

#[test]
fn iou_reassigner_is_the_owner() {
    let args = IouArgs {
        issuer: p(1),
        owner: p(2),
        amount: 3,
    };
    assert_eq!(
        reassigners("Iou", &args.to_bytes()),
        Ok(BTreeSet::from([p(2)]))
    );
    assert_eq!(reassigners("Iou", &[1]), Err(Reject::BadArgs));
}

#[test]
fn treasury_proposal_and_swap_are_not_reassignable() {
    let treasury = TreasuryArgs {
        treasury_party: p(1),
        members: vec![p(2), p(3)],
        threshold: 2,
        label: "ops".into(),
    };
    let proposal = ProposalArgs {
        treasury: ContractId([4; 32]),
        treasury_party: p(1),
        members: vec![p(2), p(3)],
        threshold: 2,
        proposer: p(2),
        action: Action::IssueIou {
            owner: p(3),
            amount: 5,
        },
        expires_at: 6,
        approvals: vec![p(2)],
    };
    let swap = SwapArgs {
        party_a: p(1),
        party_b: p(2),
        iou_a: ContractId([7; 32]),
        iou_b: ContractId([8; 32]),
        expires_at: 9,
    };
    for (template, args) in [
        ("Treasury", treasury.to_bytes()),
        ("Proposal", proposal.to_bytes()),
        ("Swap", swap.to_bytes()),
    ] {
        assert_eq!(
            reassigners(template, &args),
            Ok(BTreeSet::new()),
            "{template}"
        );
        assert_eq!(reassigners(template, &[1]), Err(Reject::BadArgs));
    }
}
