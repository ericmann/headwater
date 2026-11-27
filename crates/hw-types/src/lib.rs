// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

/// Implement `Encode`, `Decode` and `ListItem` for an existing struct from its
/// field list, in wire order.
macro_rules! codec {
    ($name:ident { $($f:ident : $t:ty),+ $(,)? }) => {
        impl $crate::canon::Encode for $name {
            fn encode(&self, w: &mut $crate::canon::Writer) {
                $($crate::canon::Encode::encode(&self.$f, w);)+
            }
        }

        impl $crate::canon::Decode for $name {
            fn decode(r: &mut $crate::canon::Reader) -> Result<Self, $crate::canon::CanonError> {
                Ok(Self { $($f: <$t as $crate::canon::Decode>::decode(r)?),+ })
            }
        }

        impl $crate::canon::ListItem for $name {}
    };
}

pub mod alg;
pub mod batch;
pub mod canon;
pub mod config;
pub mod contract;
pub mod genesis;
pub mod hash;
pub mod hexfmt;
pub mod ids;
pub mod records;
pub mod reject;
pub mod tags;
