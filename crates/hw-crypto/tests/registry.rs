// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::{lane_scheme, root_scheme, seal};
use hw_types::alg::AlgId;

#[test]
fn root_schemes_resolve_by_id_and_name() {
    for (id, name) in [(0u8, "slh-dsa-sha2-128s"), (1, "ml-dsa-65")] {
        let by_id = AlgId::from_u8(id).unwrap();
        let by_name = AlgId::from_name(name).unwrap();
        assert_eq!(by_id, by_name);
        assert_eq!(root_scheme(by_id).unwrap().alg(), by_id);
    }
}

#[test]
fn lane_schemes_resolve_by_id_and_name() {
    for (id, name) in [(2u8, "p256"), (3, "ed25519"), (4, "ml-dsa-44")] {
        let by_id = AlgId::from_u8(id).unwrap();
        assert_eq!(AlgId::from_name(name), Some(by_id));
        assert_eq!(lane_scheme(by_id).unwrap().alg(), by_id);
    }
}

#[test]
fn non_root_id_is_not_a_root_scheme() {
    for id in 2..=8u8 {
        assert!(root_scheme(AlgId::from_u8(id).unwrap()).is_none());
    }
    assert!(lane_scheme(AlgId::MlDsa65).is_none());
}

#[test]
fn falcon_is_not_registered() {
    let f = AlgId::from_name("fn-dsa-512").unwrap();
    assert!(root_scheme(f).is_none());
    assert!(lane_scheme(f).is_none());
}

/// Version-2 rows get their scheme in P0-10, after their known-answer tests pass.
#[test]
fn new_rows_have_no_scheme_yet() {
    for id in 9..=15u8 {
        let a = AlgId::from_u8(id).unwrap();
        assert!(root_scheme(a).is_none(), "{a} resolves as a root");
        assert!(lane_scheme(a).is_none(), "{a} resolves as a lane");
    }
    // The 0.3 seal is unchanged.
    let _ = seal();
}
