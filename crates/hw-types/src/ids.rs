// SPDX-License-Identifier: Apache-2.0

//! Identifier newtypes (PROTO section 1). Each is a fixed-size byte array.

use crate::canon::{CanonError, Decode, Encode, ListItem, Reader, Writer};
use crate::hexfmt;

macro_rules! id_type {
    ($name:ident, $n:expr) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
        pub struct $name(pub [u8; $n]);

        impl $name {
            pub const LEN: usize = $n;

            pub fn as_bytes(&self) -> &[u8; $n] {
                &self.0
            }

            pub fn to_hex(&self) -> String {
                hexfmt::encode(&self.0)
            }

            pub fn from_hex(s: &str) -> Option<Self> {
                let v = hexfmt::decode(s)?;
                let a: [u8; $n] = v.try_into().ok()?;
                Some(Self(a))
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({})", stringify!($name), self.to_hex())
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.to_hex())
            }
        }

        impl Encode for $name {
            fn encode(&self, w: &mut Writer) {
                w.array(&self.0);
            }
        }

        impl Decode for $name {
            fn decode(r: &mut Reader) -> Result<Self, CanonError> {
                Ok(Self(r.array()?))
            }
        }

        impl ListItem for $name {}

        impl From<[u8; $n]> for $name {
            fn from(a: [u8; $n]) -> Self {
                Self(a)
            }
        }
    };
}

id_type!(PartyId, 32);
id_type!(DelegationId, 32);
id_type!(ContractId, 32);
id_type!(DomainId, 32);
id_type!(SubmissionId, 16);
id_type!(ReassignmentId, 32);
