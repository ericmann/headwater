// SPDX-License-Identifier: Apache-2.0

//! The closed rejection vocabulary of PROTO section 6.3.

use crate::canon::{CanonError, Decode, Encode, Reader, Writer};

macro_rules! rejects {
    ($($v:ident => $code:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Reject { $($v),+ }

        impl Reject {
            pub const ALL: [Reject; 29] = [$(Reject::$v),+];

            /// The exact code string.
            pub fn as_str(self) -> &'static str {
                match self { $(Reject::$v => $code),+ }
            }
        }
    };
}

rejects!(
    WrongDomain => "E_WRONG_DOMAIN",
    UnknownParty => "E_UNKNOWN_PARTY",
    UnknownDelegation => "E_UNKNOWN_DELEGATION",
    DuplicateParty => "E_DUPLICATE_PARTY",
    Replay => "E_REPLAY",
    LaneClosed => "E_LANE_CLOSED",
    Revoked => "E_REVOKED",
    CommitmentMismatch => "E_COMMITMENT_MISMATCH",
    BadSignature => "E_BAD_SIGNATURE",
    MaxSequencingTime => "E_MAX_SEQUENCING_TIME",
    NotYetValid => "E_NOT_YET_VALID",
    Expired => "E_EXPIRED",
    MaxUses => "E_MAX_USES",
    QuantumDay => "E_QUANTUM_DAY",
    OutOfScope => "E_OUT_OF_SCOPE",
    Authorization => "E_AUTHORIZATION",
    ContractNotActive => "E_CONTRACT_NOT_ACTIVE",
    UnknownTemplate => "E_UNKNOWN_TEMPLATE",
    UnknownChoice => "E_UNKNOWN_CHOICE",
    BadArgs => "E_BAD_ARGS",
    ChoiceFailed => "E_CHOICE_FAILED",
    BadRootSignature => "E_BAD_ROOT_SIGNATURE",
    Duplicate => "E_DUPLICATE",
    Governance => "E_GOVERNANCE",
    Malformed => "E_MALFORMED",
    UnknownDomain => "E_UNKNOWN_DOMAIN",
    NotReassignable => "E_NOT_REASSIGNABLE",
    BadEvidence => "E_BAD_EVIDENCE",
    Algorithm => "E_ALGORITHM",
);

impl Reject {
    /// 1 for `E_WRONG_DOMAIN` up to 29 for `E_ALGORITHM`, in PROTO 6.3 order.
    pub fn index(self) -> u8 {
        self as u8 + 1
    }

    pub fn from_index(i: u8) -> Option<Reject> {
        if i == 0 {
            return None;
        }
        Reject::ALL.get(i as usize - 1).copied()
    }

    pub fn from_code(s: &str) -> Option<Reject> {
        Reject::ALL.iter().copied().find(|r| r.as_str() == s)
    }
}

impl std::fmt::Display for Reject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    Accepted,
    Rejected(Reject),
}

impl Outcome {
    /// 0 for `Accepted`, else `Reject::index()`.
    pub fn to_u8(self) -> u8 {
        match self {
            Outcome::Accepted => 0,
            Outcome::Rejected(r) => r.index(),
        }
    }

    pub fn from_u8(v: u8) -> Option<Outcome> {
        if v == 0 {
            Some(Outcome::Accepted)
        } else {
            Reject::from_index(v).map(Outcome::Rejected)
        }
    }

    pub fn is_accepted(self) -> bool {
        self == Outcome::Accepted
    }
}

impl std::fmt::Display for Outcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Outcome::Accepted => f.write_str("Accepted"),
            Outcome::Rejected(r) => f.write_str(r.as_str()),
        }
    }
}

impl Encode for Outcome {
    fn encode(&self, w: &mut Writer) {
        w.u8(self.to_u8());
    }
}

impl Decode for Outcome {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Outcome::from_u8(r.u8()?).ok_or(CanonError::UnknownVariant)
    }
}
