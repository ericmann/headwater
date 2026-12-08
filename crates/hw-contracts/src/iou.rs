// SPDX-License-Identifier: Apache-2.0

//! The `Iou` template: signatory issuer, observer owner, `Transfer` and `Redeem`.

use crate::interpreter::Ctx;
use crate::template::{Choice, Template};
use hw_types::canon::{CanonError, Decode, Encode, Reader, Writer, from_bytes, to_bytes};
use hw_types::contract::Contract;
use hw_types::ids::PartyId;
use hw_types::reject::Reject;
use std::collections::BTreeSet;

/// Decode canonical arguments; anything undecodable is `E_BAD_ARGS`.
pub fn decode_args<T: Decode>(bytes: &[u8]) -> Result<T, Reject> {
    from_bytes::<T>(bytes, u32::MAX).map_err(|_| Reject::BadArgs)
}

/// `issuer || owner || u64(amount)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IouArgs {
    pub issuer: PartyId,
    pub owner: PartyId,
    pub amount: u64,
}

impl Encode for IouArgs {
    fn encode(&self, w: &mut Writer) {
        self.issuer.encode(w);
        self.owner.encode(w);
        w.u64(self.amount);
    }
}

impl Decode for IouArgs {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(IouArgs {
            issuer: r.get()?,
            owner: r.get()?,
            amount: r.u64()?,
        })
    }
}

impl IouArgs {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

/// `Transfer { new_owner }`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferArgs {
    pub new_owner: PartyId,
}

impl Encode for TransferArgs {
    fn encode(&self, w: &mut Writer) {
        self.new_owner.encode(w);
    }
}

impl Decode for TransferArgs {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(TransferArgs {
            new_owner: r.get()?,
        })
    }
}

impl TransferArgs {
    pub fn to_bytes(&self) -> Vec<u8> {
        to_bytes(self)
    }
}

pub struct Iou;
struct Transfer;
struct Redeem;

pub static IOU: Iou = Iou;

impl Template for Iou {
    fn name(&self) -> &'static str {
        "Iou"
    }

    fn signatories(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok(BTreeSet::from([decode_args::<IouArgs>(args)?.issuer]))
    }

    fn observers(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok(BTreeSet::from([decode_args::<IouArgs>(args)?.owner]))
    }

    fn amount(&self, args: &[u8]) -> Result<Option<u64>, Reject> {
        Ok(Some(decode_args::<IouArgs>(args)?.amount))
    }

    fn reassigners(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok(BTreeSet::from([decode_args::<IouArgs>(args)?.owner]))
    }

    fn check_create(&self, args: &[u8]) -> Result<(), Reject> {
        decode_args::<IouArgs>(args).map(|_| ())
    }

    fn choice(&self, name: &str) -> Option<&dyn Choice> {
        match name {
            "Transfer" => Some(&Transfer),
            "Redeem" => Some(&Redeem),
            _ => None,
        }
    }
}

impl Choice for Transfer {
    fn consuming(&self) -> bool {
        true
    }

    fn controllers(&self, contract_args: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok(BTreeSet::from([
            decode_args::<IouArgs>(contract_args)?.owner
        ]))
    }

    fn body(
        &self,
        ctx: &mut Ctx<'_>,
        contract: &Contract,
        choice_args: &[u8],
    ) -> Result<(), Reject> {
        let t: TransferArgs = decode_args(choice_args)?;
        let iou: IouArgs = decode_args(&contract.args)?;
        let next = IouArgs {
            issuer: iou.issuer,
            owner: t.new_owner,
            amount: iou.amount,
        };
        ctx.create("Iou", &next.to_bytes()).map(|_| ())
    }
}

impl Choice for Redeem {
    fn consuming(&self) -> bool {
        true
    }

    fn controllers(&self, contract_args: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok(BTreeSet::from([
            decode_args::<IouArgs>(contract_args)?.owner
        ]))
    }

    fn body(&self, _: &mut Ctx<'_>, _: &Contract, choice_args: &[u8]) -> Result<(), Reject> {
        if choice_args.is_empty() {
            Ok(())
        } else {
            Err(Reject::BadArgs)
        }
    }
}
