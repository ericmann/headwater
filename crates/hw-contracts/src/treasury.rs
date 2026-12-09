// SPDX-License-Identifier: Apache-2.0

//! The `Treasury` template and its `Propose` choice (PROTO section 10).

use crate::interpreter::Ctx;
use crate::iou::decode_args;
use crate::proposal::{Action, ProposalArgs};
use crate::template::{Choice, Template};
use hw_types::canon::{CanonError, Decode, Encode, Reader, Writer, to_bytes};
use hw_types::contract::Contract;
use hw_types::ids::PartyId;
use hw_types::reject::Reject;
use std::collections::BTreeSet;

/// Arguments of a `Treasury`, in canonical order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreasuryArgs {
    pub treasury_party: PartyId,
    pub members: Vec<PartyId>,
    pub threshold: u32,
    pub label: String,
}

impl Encode for TreasuryArgs {
    fn encode(&self, w: &mut Writer) {
        self.treasury_party.encode(w);
        self.members.encode(w);
        w.u32(self.threshold);
        self.label.encode(w);
    }
}

impl Decode for TreasuryArgs {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(TreasuryArgs {
            treasury_party: r.get()?,
            members: r.get()?,
            threshold: r.u32()?,
            label: r.get()?,
        })
    }
}

impl TreasuryArgs {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

/// `Propose { member, action, expires_at }`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposeArgs {
    pub member: PartyId,
    pub action: Action,
    pub expires_at: u64,
}

impl Encode for ProposeArgs {
    fn encode(&self, w: &mut Writer) {
        self.member.encode(w);
        self.action.encode(w);
        w.u64(self.expires_at);
    }
}

impl Decode for ProposeArgs {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(ProposeArgs {
            member: r.get()?,
            action: r.get()?,
            expires_at: r.u64()?,
        })
    }
}

impl ProposeArgs {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

pub struct Treasury;
struct Propose;

pub static TREASURY: Treasury = Treasury;

impl Template for Treasury {
    fn name(&self) -> &'static str {
        "Treasury"
    }

    fn signatories(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        let a: TreasuryArgs = decode_args(args)?;
        let mut s: BTreeSet<PartyId> = a.members.into_iter().collect();
        s.insert(a.treasury_party);
        Ok(s)
    }

    fn observers(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        decode_args::<TreasuryArgs>(args)?;
        Ok(BTreeSet::new())
    }

    fn amount(&self, args: &[u8]) -> Result<Option<u64>, Reject> {
        decode_args::<TreasuryArgs>(args)?;
        Ok(None)
    }

    fn reassigners(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        decode_args::<TreasuryArgs>(args)?;
        Ok(BTreeSet::new())
    }

    fn check_create(&self, args: &[u8]) -> Result<(), Reject> {
        let a: TreasuryArgs = decode_args(args)?;
        let distinct: BTreeSet<&PartyId> = a.members.iter().collect();
        let in_range = usize::try_from(a.threshold)
            .map(|t| t >= 1 && t <= a.members.len())
            .unwrap_or(false);
        if !in_range || distinct.len() != a.members.len() {
            return Err(Reject::BadArgs);
        }
        Ok(())
    }

    fn choice(&self, name: &str) -> Option<&dyn Choice> {
        match name {
            "Propose" => Some(&Propose),
            _ => None,
        }
    }
}

impl Choice for Propose {
    fn consuming(&self) -> bool {
        false
    }

    fn controllers(
        &self,
        contract_args: &[u8],
        choice_args: &[u8],
    ) -> Result<BTreeSet<PartyId>, Reject> {
        let t: TreasuryArgs = decode_args(contract_args)?;
        let p: ProposeArgs = decode_args(choice_args)?;
        if t.members.contains(&p.member) {
            Ok(BTreeSet::from([p.member]))
        } else {
            Ok(BTreeSet::new())
        }
    }

    fn body(
        &self,
        ctx: &mut Ctx<'_>,
        contract: &Contract,
        choice_args: &[u8],
    ) -> Result<(), Reject> {
        let t: TreasuryArgs = decode_args(&contract.args)?;
        let p: ProposeArgs = decode_args(choice_args)?;
        let proposal = ProposalArgs {
            treasury: contract.id,
            treasury_party: t.treasury_party,
            members: t.members,
            threshold: t.threshold,
            proposer: p.member,
            action: p.action,
            expires_at: p.expires_at,
            approvals: Vec::new(),
        };
        ctx.create("Proposal", &proposal.to_bytes()).map(|_| ())
    }
}
