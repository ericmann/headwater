// SPDX-License-Identifier: Apache-2.0

use hw_types::alg::{AlgId, Role};
use hw_types::hexfmt;
use hw_types::reject::{Outcome, Reject};
use hw_types::tags;
use std::collections::BTreeSet;

/// PROTO section 6.3, in order.
const PROTO_CODES: [&str; 29] = [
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
    "E_ALGORITHM",
];

#[test]
fn reject_strings_match_protocol_list() {
    assert_eq!(Reject::ALL.len(), 29);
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
    assert_eq!(Reject::Algorithm.index(), 29);
    for (i, r) in Reject::ALL.iter().enumerate() {
        assert_eq!(r.index() as usize, i + 1);
        assert_eq!(Reject::from_index(r.index()), Some(*r));
    }
    assert_eq!(Reject::from_index(0), None);
    assert_eq!(Reject::from_index(30), None);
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
    assert_eq!(
        Outcome::from_u8(29),
        Some(Outcome::Rejected(Reject::Algorithm))
    );
    assert_eq!(Outcome::from_u8(30), None);
}

/// The sixteen rows: (index, role, name as `name()` writes it, identifier as PROTO section 3 writes it).
const ROWS: [(u8, Role, &str, &str); 16] = [
    (0, Role::Root, "slh-dsa-sha2-128s", "slh-dsa-sha2-128s"),
    (1, Role::Root, "ml-dsa-65", "ml-dsa-65"),
    (2, Role::ChainLane, "p256", "p256"),
    (3, Role::ChainLane, "ed25519", "ed25519"),
    (4, Role::StaticLane, "ml-dsa-44", "ml-dsa-44"),
    (5, Role::Ordering, "ordering-ml-dsa-65", "ml-dsa-65"),
    (6, Role::Governance, "governance-ml-dsa-65", "ml-dsa-65"),
    (7, Role::Seal, "x25519+ml-kem-768", "x25519+ml-kem-768"),
    (8, Role::Baseline, "fn-dsa-512", "fn-dsa-512"),
    (9, Role::Root, "ml-dsa-87", "ml-dsa-87"),
    (10, Role::ChainLane, "p384", "p384"),
    (11, Role::StaticLane, "ml-dsa-65", "ml-dsa-65"),
    (12, Role::StaticLane, "ml-dsa-87", "ml-dsa-87"),
    (13, Role::Ordering, "ordering-ml-dsa-87", "ml-dsa-87"),
    (14, Role::Governance, "governance-ml-dsa-87", "ml-dsa-87"),
    (15, Role::Seal, "p384+ml-kem-1024", "p384+ml-kem-1024"),
];

#[test]
fn alg_ids_match_protocol_rows() {
    assert_eq!(AlgId::ALL.len(), 16);
    for (i, role, name, ident) in ROWS {
        let a = AlgId::from_u8(i).unwrap();
        assert_eq!(a.to_u8(), i);
        assert_eq!(a.name(), name);
        assert_eq!(a.role(), role);
        assert_eq!(a.bare_name(), ident);
        // Resolved in its role, a name finds exactly this row.
        assert_eq!(AlgId::by_role(role, name), Some(a), "{name}");
        assert_eq!(AlgId::by_role(role, ident), Some(a), "{ident}");
        // `from_name` keeps its 0.3 meaning: the first row of that name.
        let first = ROWS.iter().find(|r| r.2 == name).unwrap().0;
        assert_eq!(AlgId::from_name(name), AlgId::from_u8(first));
    }
    assert_eq!(AlgId::from_u8(16), None);
    assert_eq!(AlgId::from_name("rsa"), None);
    assert!(AlgId::SlhDsaSha2_128s.is_root() && AlgId::MlDsa65.is_root());
    assert!(!AlgId::P256.is_root());
    assert!(AlgId::P256.is_chain_lane() && AlgId::Ed25519.is_chain_lane());
    assert!(!AlgId::MlDsa44.is_chain_lane());
    // The predicates are role tests from 0.4 on.
    assert!(AlgId::MlDsa87.is_root() && AlgId::P384.is_chain_lane());
    for a in [AlgId::StaticMlDsa65, AlgId::StaticMlDsa87, AlgId::MlDsa87] {
        assert!(!a.is_chain_lane(), "{a}");
    }
    for a in [AlgId::P384, AlgId::StaticMlDsa65, AlgId::StaticMlDsa87] {
        assert!(!a.is_root(), "{a}");
    }
}

/// The `(role, identifier, notes)` of every row of the PROTO section 3 table.
fn proto_rows() -> Vec<(Role, Vec<String>, String)> {
    let proto = include_str!("../../../docs/protocol.md");
    let section = proto
        .split("## 3. Algorithms")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap();
    let mut out = Vec::new();
    for line in section.lines().filter(|l| l.starts_with('|')) {
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        let role = match cols[1] {
            "Party root" => Role::Root,
            "Chain lane" => Role::ChainLane,
            "Static lane" => Role::StaticLane,
            "Ordering attestation" => Role::Ordering,
            "Governance" => Role::Governance,
            "Sealed submission" => Role::Seal,
            "Baseline only" => Role::Baseline,
            _ => continue,
        };
        // Identifiers are the backticked words of the cell.
        let idents: Vec<String> = cols[2]
            .split('`')
            .enumerate()
            .filter(|(i, _)| i % 2 == 1)
            .map(|(_, w)| w.to_string())
            .collect();
        out.push((role, idents, cols[4].to_string()));
    }
    out
}

/// `<n> B` quantities of a notes cell, in order.
fn sizes_in(notes: &str) -> Vec<usize> {
    let words: Vec<&str> = notes.split_whitespace().collect();
    words
        .windows(2)
        .filter(|w| w[1] == "B")
        .map(|w| w[0].replace(',', "").parse().unwrap())
        .collect()
}

#[test]
fn every_row_has_its_protocol_role_and_sizes() {
    let rows = proto_rows();
    let mut rows_checked = 0;
    for (role, idents, notes) in &rows {
        for ident in idents {
            let a = AlgId::by_role(*role, ident)
                .unwrap_or_else(|| panic!("{role:?} {ident} is not a row"));
            assert_eq!(a.role(), *role);
            rows_checked += 1;
            if notes.ends_with("signature") {
                let s = sizes_in(notes);
                assert_eq!(s.len(), 2, "{notes}");
                assert_eq!((a.pk_len(), a.sig_len()), (Some(s[0]), Some(s[1])), "{a}");
            }
        }
    }
    // Sixteen rows, with the two shared-name pairs counted once per role.
    assert_eq!(rows_checked, 16, "{rows:?}");
    // The ordering and governance rows have the signature sizes of the scheme they use.
    for (a, root) in [
        (AlgId::OrderingMlDsa65, AlgId::MlDsa65),
        (AlgId::GovernanceMlDsa65, AlgId::MlDsa65),
        (AlgId::OrderingMlDsa87, AlgId::MlDsa87),
        (AlgId::GovernanceMlDsa87, AlgId::MlDsa87),
        (AlgId::StaticMlDsa65, AlgId::MlDsa65),
        (AlgId::StaticMlDsa87, AlgId::MlDsa87),
    ] {
        assert_eq!((a.pk_len(), a.sig_len()), (root.pk_len(), root.sig_len()));
    }
    // PROTO section 11: the seal rows.
    let v1 = AlgId::HybridSeal;
    assert_eq!(v1.classical_pk_len(), Some(32));
    assert_eq!(v1.classical_ephemeral_len(), Some(32));
    assert_eq!((v1.kem_pk_len(), v1.kem_ct_len()), (Some(1184), Some(1088)));
    let v2 = AlgId::HybridSealP384;
    assert_eq!(v2.classical_pk_len(), Some(49));
    assert_eq!(v2.classical_ephemeral_len(), Some(49));
    assert_eq!((v2.kem_pk_len(), v2.kem_ct_len()), (Some(1568), Some(1568)));
    assert_eq!(AlgId::P256.kem_ct_len(), None);
    assert_eq!(v1.pk_len(), None);
}

#[test]
fn by_role_resolves_shared_names_in_their_role() {
    for (name, root, stat, ord, gov) in [
        (
            "ml-dsa-65",
            AlgId::MlDsa65,
            AlgId::StaticMlDsa65,
            AlgId::OrderingMlDsa65,
            AlgId::GovernanceMlDsa65,
        ),
        (
            "ml-dsa-87",
            AlgId::MlDsa87,
            AlgId::StaticMlDsa87,
            AlgId::OrderingMlDsa87,
            AlgId::GovernanceMlDsa87,
        ),
    ] {
        assert_eq!(AlgId::by_role(Role::Root, name), Some(root));
        assert_eq!(AlgId::by_role(Role::StaticLane, name), Some(stat));
        assert_eq!(AlgId::by_role(Role::Ordering, name), Some(ord));
        assert_eq!(AlgId::by_role(Role::Governance, name), Some(gov));
        // Not a chain lane, a seal or the baseline.
        assert_eq!(AlgId::by_role(Role::ChainLane, name), None);
        assert_eq!(AlgId::by_role(Role::Seal, name), None);
        assert_eq!(AlgId::by_role(Role::Baseline, name), None);
    }
    // A name from another role does not resolve.
    assert_eq!(AlgId::by_role(Role::Root, "p256"), None);
    assert_eq!(AlgId::by_role(Role::Root, "ml-dsa-44"), None);
    assert_eq!(AlgId::by_role(Role::StaticLane, "slh-dsa-sha2-128s"), None);
    assert_eq!(AlgId::by_role(Role::ChainLane, "p384"), Some(AlgId::P384));
}

#[test]
fn classical_is_p256_ed25519_and_p384() {
    for a in AlgId::ALL {
        assert_eq!(
            a.is_classical(),
            matches!(a, AlgId::P256 | AlgId::Ed25519 | AlgId::P384),
            "{a}"
        );
    }
}

#[test]
fn profiles_match_the_protocol_section_3_table() {
    use hw_types::alg::Profile;
    assert_eq!(Profile::from_name("default"), Some(Profile::Default));
    assert_eq!(Profile::from_name("cnsa"), Some(Profile::Cnsa));
    assert_eq!(Profile::from_name("other"), None);
    assert_eq!(Profile::Default.name(), "default");
    assert_eq!(Profile::Cnsa.name(), "cnsa");
    let rows = |p: Profile| {
        [
            Role::Root,
            Role::ChainLane,
            Role::StaticLane,
            Role::Ordering,
            Role::Governance,
            Role::Seal,
        ]
        .map(|r| p.row(r).to_u8())
    };
    // Root, chain lane, static lane, ordering, governance, sealing.
    assert_eq!(rows(Profile::Default), [0, 2, 4, 5, 6, 7]);
    assert_eq!(rows(Profile::Cnsa), [9, 10, 12, 13, 14, 15]);
    for p in Profile::ALL {
        for r in [
            Role::Root,
            Role::ChainLane,
            Role::StaticLane,
            Role::Ordering,
        ] {
            assert_eq!(p.row(r).role(), r);
        }
    }
}

#[test]
fn all_twenty_one_tags_present_and_distinct() {
    assert_eq!(tags::ALL.len(), 21);
    let set: BTreeSet<&str> = tags::ALL.iter().copied().collect();
    assert_eq!(set.len(), 21);
    for t in tags::ALL {
        assert!(
            t.starts_with("hw/") && (t.ends_with("/v1") || t.ends_with("/v2")),
            "{t}"
        );
    }
    assert!(tags::ALL.contains(&"hw/domain/v2") && tags::ALL.contains(&"hw/seal/v2"));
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

#[test]
fn version_1_sets_are_the_protocol_section_12_lists() {
    use hw_types::alg::{
        V1_CHAIN_ALGS, V1_GOVERNANCE, V1_KEM_CT_LEN, V1_ORDERING, V1_ROOT_ALGS, V1_SEAL,
        V1_STATIC_ALGS,
    };
    let ids = |v: &[AlgId]| v.iter().map(|a| a.to_u8()).collect::<Vec<_>>();
    assert_eq!(ids(&V1_ROOT_ALGS), [0, 1]);
    assert_eq!(ids(&V1_CHAIN_ALGS), [2, 3]);
    assert_eq!(ids(&V1_STATIC_ALGS), [4]);
    assert_eq!(V1_ORDERING.to_u8(), 5);
    assert_eq!(V1_GOVERNANCE.to_u8(), 6);
    assert_eq!(V1_SEAL.to_u8(), 7);
    assert_eq!(V1_SEAL.kem_ct_len(), Some(V1_KEM_CT_LEN));
    for a in V1_ROOT_ALGS {
        assert_eq!(a.role(), Role::Root);
    }
    for a in V1_CHAIN_ALGS {
        assert_eq!(a.role(), Role::ChainLane);
    }
    assert_eq!(V1_STATIC_ALGS[0].role(), Role::StaticLane);
    assert_eq!(V1_ORDERING.role(), Role::Ordering);
    assert_eq!(V1_GOVERNANCE.role(), Role::Governance);
    assert_eq!(V1_SEAL.role(), Role::Seal);
}

#[test]
fn only_the_slh_dsa_row_is_slow_to_sign() {
    for a in AlgId::ALL {
        assert_eq!(a.is_slow_to_sign(), a == AlgId::SlhDsaSha2_128s, "{a}");
    }
}
