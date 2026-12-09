// SPDX-License-Identifier: Apache-2.0

use hw_types::alg::AlgId;
use hw_types::hexfmt;
use hw_types::reject::{Outcome, Reject};
use hw_types::tags;
use std::collections::BTreeSet;

/// PROTO section 6.3, in order.
const PROTO_CODES: [&str; 28] = [
    "E_WRONG_DOMAIN",
    "E_UNKNOWN_PARTY",
    "E_UNKNOWN_DELEGATION",
    "E_DUPLICATE_PARTY",
    "E_REPLAY",
    "E_LANE_CLOSED",
    "E_REVOKED",
    "E_COMMITMENT_MISMATCH",
    "E_BAD_SIGNATURE",
    "E_MAX_SEQUENCING_TIME",
    "E_NOT_YET_VALID",
    "E_EXPIRED",
    "E_MAX_USES",
    "E_QUANTUM_DAY",
    "E_OUT_OF_SCOPE",
    "E_AUTHORIZATION",
    "E_CONTRACT_NOT_ACTIVE",
    "E_UNKNOWN_TEMPLATE",
    "E_UNKNOWN_CHOICE",
    "E_BAD_ARGS",
    "E_CHOICE_FAILED",
    "E_BAD_ROOT_SIGNATURE",
    "E_DUPLICATE",
    "E_GOVERNANCE",
    "E_MALFORMED",
    "E_UNKNOWN_DOMAIN",
    "E_NOT_REASSIGNABLE",
    "E_BAD_EVIDENCE",
];

#[test]
fn reject_strings_match_protocol_list() {
    assert_eq!(Reject::ALL.len(), 28);
    for (r, want) in Reject::ALL.iter().zip(PROTO_CODES) {
        assert_eq!(r.as_str(), want);
        assert_eq!(r.to_string(), want);
        assert_eq!(Reject::from_code(want), Some(*r));
    }
    assert_eq!(Reject::from_code("E_NOPE"), None);
}

#[test]
fn reject_index_roundtrip() {
    assert_eq!(Reject::WrongDomain.index(), 1);
    // `E_MALFORMED` keeps its index, so a 0.2 log's outcome bytes keep their meaning.
    assert_eq!(Reject::Malformed.index(), 25);
    assert_eq!(Reject::UnknownDomain.index(), 26);
    assert_eq!(Reject::NotReassignable.index(), 27);
    assert_eq!(Reject::BadEvidence.index(), 28);
    for (i, r) in Reject::ALL.iter().enumerate() {
        assert_eq!(r.index() as usize, i + 1);
        assert_eq!(Reject::from_index(r.index()), Some(*r));
    }
    assert_eq!(Reject::from_index(0), None);
    assert_eq!(Reject::from_index(29), None);
}

#[test]
fn outcome_u8_roundtrip() {
    assert_eq!(Outcome::Accepted.to_u8(), 0);
    assert_eq!(Outcome::from_u8(0), Some(Outcome::Accepted));
    assert_eq!(Outcome::Accepted.to_string(), "Accepted");
    for r in Reject::ALL {
        let o = Outcome::Rejected(r);
        assert_eq!(o.to_u8(), r.index());
        assert_eq!(Outcome::from_u8(o.to_u8()), Some(o));
        assert_eq!(o.to_string(), r.as_str());
    }
    assert_eq!(Outcome::from_u8(29), None);
}

#[test]
fn alg_ids_match_protocol_rows() {
    let names = [
        "slh-dsa-sha2-128s",
        "ml-dsa-65",
        "p256",
        "ed25519",
        "ml-dsa-44",
        "ordering-ml-dsa-65",
        "governance-ml-dsa-65",
        "x25519+ml-kem-768",
        "fn-dsa-512",
    ];
    for (i, n) in names.iter().enumerate() {
        let a = AlgId::from_u8(i as u8).unwrap();
        assert_eq!(a.to_u8() as usize, i);
        assert_eq!(a.name(), *n);
        assert_eq!(AlgId::from_name(n), Some(a));
    }
    assert_eq!(AlgId::from_u8(9), None);
    assert_eq!(AlgId::from_name("rsa"), None);
    assert!(AlgId::SlhDsaSha2_128s.is_root() && AlgId::MlDsa65.is_root());
    assert!(!AlgId::P256.is_root());
    assert!(AlgId::P256.is_chain_lane() && AlgId::Ed25519.is_chain_lane());
    assert!(!AlgId::MlDsa44.is_chain_lane());
}

#[test]
fn only_p256_and_ed25519_are_classical() {
    for a in AlgId::ALL {
        assert_eq!(
            a.is_classical(),
            matches!(a, AlgId::P256 | AlgId::Ed25519),
            "{a}"
        );
    }
}

#[test]
fn all_nineteen_tags_present_and_distinct() {
    assert_eq!(tags::ALL.len(), 19);
    let set: BTreeSet<&str> = tags::ALL.iter().copied().collect();
    assert_eq!(set.len(), 19);
    for t in tags::ALL {
        assert!(t.starts_with("hw/") && t.ends_with("/v1"), "{t}");
    }
}

#[test]
fn hex_roundtrip_and_rejects_odd_length() {
    let b = [0u8, 1, 0xab, 0xff];
    assert_eq!(hexfmt::encode(&b), "0001abff");
    assert_eq!(hexfmt::decode("0001abff"), Some(b.to_vec()));
    assert_eq!(hexfmt::decode("0001ABFF"), Some(b.to_vec()));
    assert_eq!(hexfmt::decode("abc"), None);
    assert_eq!(hexfmt::decode("zz"), None);
    assert_eq!(hexfmt::decode(""), Some(vec![]));
}
