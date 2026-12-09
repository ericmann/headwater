// SPDX-License-Identifier: Apache-2.0

//! The `Swap` template: two `Iou`s change hands in one transaction (PROTO section 10).

use crate::interpreter::Ctx;
use crate::iou::{IouArgs, TransferArgs, decode_args};
use crate::template::{Choice, Template};
use hw_types::canon::{CanonError, Decode, Encode, Reader, Writer, to_bytes};
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, PartyId};
use hw_types::reject::Reject;
use std::collections::BTreeSet;

/// Arguments of a `Swap`, in canonical order: `party_a` gives `iou_a` and takes `iou_b`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwapArgs {
    pub party_a: PartyId,
    pub party_b: PartyId,
    pub iou_a: ContractId,
    pub iou_b: ContractId,
    pub expires_at: u64,
}

impl Encode for SwapArgs {
    fn encode(&self, w: &mut Writer) {
        self.party_a.encode(w);
        self.party_b.encode(w);
        self.iou_a.encode(w);
        self.iou_b.encode(w);
        w.u64(self.expires_at);
    }
}

impl Decode for SwapArgs {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(SwapArgs {
            party_a: r.get()?,
            party_b: r.get()?,
            iou_a: r.get()?,
            iou_b: r.get()?,
            expires_at: r.u64()?,
        })
    }
}

impl SwapArgs {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

/// Choice argument of `Settle` and `Cancel`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByArg {
    pub by: PartyId,
}

impl Encode for ByArg {
    fn encode(&self, w: &mut Writer) {
        self.by.encode(w);
    }
}

impl Decode for ByArg {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(ByArg { by: r.get()? })
    }
}

impl ByArg {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

pub struct Swap;
struct Settle;
struct Cancel;

pub static SWAP: Swap = Swap;

impl Template for Swap {
    fn name(&self) -> &'static str {
        "Swap"
    }

    fn signatories(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        let a: SwapArgs = decode_args(args)?;
        Ok(BTreeSet::from([a.party_a, a.party_b]))
    }

    fn observers(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        decode_args::<SwapArgs>(args)?;
        Ok(BTreeSet::new())
    }

    fn amount(&self, args: &[u8]) -> Result<Option<u64>, Reject> {
        decode_args::<SwapArgs>(args)?;
        Ok(None)
    }

    fn reassigners(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        decode_args::<SwapArgs>(args)?;
        Ok(BTreeSet::new())
    }

    fn check_create(&self, args: &[u8]) -> Result<(), Reject> {
        decode_args::<SwapArgs>(args).map(|_| ())
    }

    fn choice(&self, name: &str) -> Option<&dyn Choice> {
        match name {
            "Settle" => Some(&Settle),
            "Cancel" => Some(&Cancel),
            _ => None,
        }
    }
}

fn by_controller(choice_args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
    Ok(BTreeSet::from([decode_args::<ByArg>(choice_args)?.by]))
}

/// The swap's arguments, once `by` has been checked to be one of its two parties.
fn parse(contract: &Contract, choice_args: &[u8]) -> Result<SwapArgs, Reject> {
    let a: SwapArgs = decode_args(&contract.args)?;
    let by = decode_args::<ByArg>(choice_args)?.by;
    if by != a.party_a && by != a.party_b {
        return Err(Reject::ChoiceFailed);
    }
    Ok(a)
}

/// `id` is an active `Iou` owned by `owner`.
fn owns(ctx: &Ctx<'_>, id: &ContractId, owner: PartyId) -> bool {
    ctx.fetch(id).is_some_and(|c| {
        c.template == "Iou" && decode_args::<IouArgs>(&c.args).is_ok_and(|a| a.owner == owner)
    })
}

impl Choice for Settle {
    fn consuming(&self) -> bool {
        true
    }

    fn controllers(&self, _: &[u8], choice_args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        by_controller(choice_args)
    }

    fn body(
        &self,
        ctx: &mut Ctx<'_>,
        contract: &Contract,
        choice_args: &[u8],
    ) -> Result<(), Reject> {
        let a = parse(contract, choice_args)?;
        if ctx.record_time() >= a.expires_at {
            return Err(Reject::ChoiceFailed);
        }
        if !owns(ctx, &a.iou_a, a.party_a) || !owns(ctx, &a.iou_b, a.party_b) {
            return Err(Reject::ChoiceFailed);
        }
        // Both legs run in this transaction, so either both move or neither does.
        for (iou, new_owner) in [(a.iou_a, a.party_b), (a.iou_b, a.party_a)] {
            ctx.exercise(&iou, "Transfer", &TransferArgs { new_owner }.to_bytes())?;
        }
        Ok(())
    }
}

impl Choice for Cancel {
    fn consuming(&self) -> bool {
        true
    }

    fn controllers(&self, _: &[u8], choice_args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        by_controller(choice_args)
    }

    fn body(&self, _: &mut Ctx<'_>, contract: &Contract, choice_args: &[u8]) -> Result<(), Reject> {
        parse(contract, choice_args).map(|_| ())
    }
}
