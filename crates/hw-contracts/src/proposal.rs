// SPDX-License-Identifier: Apache-2.0

//! The `Proposal` template: `Approve`, `Execute`, `Expire` and `Renew` (PROTO section 10).

use crate::interpreter::Ctx;
use crate::iou::{IouArgs, decode_args};
use crate::template::{Choice, Template};
use hw_types::canon::{CanonError, Decode, Encode, Reader, Writer, to_bytes};
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, PartyId};
use hw_types::reject::Reject;
use std::collections::BTreeSet;

/// What an executed proposal does. One variant in the proof of concept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Creates `Iou { issuer: treasury_party, owner, amount }`.
    IssueIou { owner: PartyId, amount: u64 },
}

impl Encode for Action {
    fn encode(&self, w: &mut Writer) {
        match self {
            Action::IssueIou { owner, amount } => {
                w.u8(0);
                owner.encode(w);
                w.u64(*amount);
            }
        }
    }
}

impl Decode for Action {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        match r.u8()? {
            0 => Ok(Action::IssueIou {
                owner: r.get()?,
                amount: r.u64()?,
            }),
            _ => Err(CanonError::UnknownVariant),
        }
    }
}

impl Action {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

/// Arguments of a `Proposal`, in canonical order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposalArgs {
    pub treasury: ContractId,
    pub treasury_party: PartyId,
    pub members: Vec<PartyId>,
    pub threshold: u32,
    pub proposer: PartyId,
    pub action: Action,
    pub expires_at: u64,
    pub approvals: Vec<PartyId>,
}

impl Encode for ProposalArgs {
    fn encode(&self, w: &mut Writer) {
        self.treasury.encode(w);
        self.treasury_party.encode(w);
        self.members.encode(w);
        w.u32(self.threshold);
        self.proposer.encode(w);
        self.action.encode(w);
        w.u64(self.expires_at);
        self.approvals.encode(w);
    }
}

impl Decode for ProposalArgs {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(ProposalArgs {
            treasury: r.get()?,
            treasury_party: r.get()?,
            members: r.get()?,
            threshold: r.u32()?,
            proposer: r.get()?,
            action: r.get()?,
            expires_at: r.u64()?,
            approvals: r.get()?,
        })
    }
}

impl ProposalArgs {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

/// Choice argument of `Approve`, `Execute` and `Expire`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberArg {
    pub member: PartyId,
}

impl Encode for MemberArg {
    fn encode(&self, w: &mut Writer) {
        self.member.encode(w);
    }
}

impl Decode for MemberArg {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(MemberArg { member: r.get()? })
    }
}

impl MemberArg {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

/// Choice argument of `Renew`, in canonical order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenewArg {
    pub member: PartyId,
    pub expires_at: u64,
}

impl Encode for RenewArg {
    fn encode(&self, w: &mut Writer) {
        self.member.encode(w);
        w.u64(self.expires_at);
    }
}

impl Decode for RenewArg {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(RenewArg {
            member: r.get()?,
            expires_at: r.u64()?,
        })
    }
}

impl RenewArg {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

pub struct Proposal;
struct Renew;
struct Approve;
struct Execute;
struct Expire;

pub static PROPOSAL: Proposal = Proposal;

impl Template for Proposal {
    fn name(&self) -> &'static str {
        "Proposal"
    }

    fn signatories(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        let a: ProposalArgs = decode_args(args)?;
        let mut s: BTreeSet<PartyId> = a.members.into_iter().collect();
        s.insert(a.treasury_party);
        Ok(s)
    }

    fn observers(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        decode_args::<ProposalArgs>(args)?;
        Ok(BTreeSet::new())
    }

    fn amount(&self, args: &[u8]) -> Result<Option<u64>, Reject> {
        match decode_args::<ProposalArgs>(args)?.action {
            Action::IssueIou { amount, .. } => Ok(Some(amount)),
        }
    }

    fn reassigners(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        decode_args::<ProposalArgs>(args)?;
        Ok(BTreeSet::new())
    }

    fn check_create(&self, args: &[u8]) -> Result<(), Reject> {
        decode_args::<ProposalArgs>(args).map(|_| ())
    }

    fn choice(&self, name: &str) -> Option<&dyn Choice> {
        match name {
            "Approve" => Some(&Approve),
            "Execute" => Some(&Execute),
            "Expire" => Some(&Expire),
            "Renew" => Some(&Renew),
            _ => None,
        }
    }
}

fn member_controller(choice_args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
    Ok(BTreeSet::from([
        decode_args::<MemberArg>(choice_args)?.member
    ]))
}

fn parse(contract: &Contract, choice_args: &[u8]) -> Result<(ProposalArgs, PartyId), Reject> {
    let a: ProposalArgs = decode_args(&contract.args)?;
    let m: MemberArg = decode_args(choice_args)?;
    if !a.members.contains(&m.member) {
        return Err(Reject::ChoiceFailed);
    }
    Ok((a, m.member))
}

impl Choice for Approve {
    fn consuming(&self) -> bool {
        true
    }

    fn controllers(&self, _: &[u8], choice_args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        member_controller(choice_args)
    }

    fn body(
        &self,
        ctx: &mut Ctx<'_>,
        contract: &Contract,
        choice_args: &[u8],
    ) -> Result<(), Reject> {
        let (mut a, member) = parse(contract, choice_args)?;
        if a.approvals.contains(&member) {
            return Err(Reject::ChoiceFailed);
        }
        a.approvals.push(member);
        ctx.create("Proposal", &a.to_bytes()).map(|_| ())
    }
}

impl Choice for Execute {
    fn consuming(&self) -> bool {
        true
    }

    fn controllers(&self, _: &[u8], choice_args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        member_controller(choice_args)
    }

    fn body(
        &self,
        ctx: &mut Ctx<'_>,
        contract: &Contract,
        choice_args: &[u8],
    ) -> Result<(), Reject> {
        let (a, _) = parse(contract, choice_args)?;
        let approved = u32::try_from(a.approvals.len()).unwrap_or(u32::MAX);
        if approved < a.threshold || ctx.record_time() >= a.expires_at {
            return Err(Reject::ChoiceFailed);
        }
        match a.action {
            Action::IssueIou { owner, amount } => {
                let iou = IouArgs {
                    issuer: a.treasury_party,
                    owner,
                    amount,
                };
                ctx.create("Iou", &iou.to_bytes()).map(|_| ())
            }
        }
    }
}

impl Choice for Expire {
    fn consuming(&self) -> bool {
        true
    }

    fn controllers(&self, _: &[u8], choice_args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        member_controller(choice_args)
    }

    fn body(
        &self,
        ctx: &mut Ctx<'_>,
        contract: &Contract,
        choice_args: &[u8],
    ) -> Result<(), Reject> {
        let (a, _) = parse(contract, choice_args)?;
        if ctx.record_time() < a.expires_at {
            return Err(Reject::ChoiceFailed);
        }
        Ok(())
    }
}

impl Choice for Renew {
    fn consuming(&self) -> bool {
        true
    }

    fn controllers(&self, _: &[u8], choice_args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok(BTreeSet::from([
            decode_args::<RenewArg>(choice_args)?.member
        ]))
    }

    fn body(
        &self,
        ctx: &mut Ctx<'_>,
        contract: &Contract,
        choice_args: &[u8],
    ) -> Result<(), Reject> {
        let mut a: ProposalArgs = decode_args(&contract.args)?;
        let renew: RenewArg = decode_args(choice_args)?;
        if !a.members.contains(&renew.member) {
            return Err(Reject::ChoiceFailed);
        }
        // Only a lapsed proposal is renewed, and only to a time still to come.
        if ctx.record_time() < a.expires_at {
            return Err(Reject::ChoiceFailed);
        }
        if renew.expires_at <= ctx.record_time() {
            return Err(Reject::ChoiceFailed);
        }
        a.approvals.clear();
        a.expires_at = renew.expires_at;
        ctx.create("Proposal", &a.to_bytes()).map(|_| ())
    }
}
