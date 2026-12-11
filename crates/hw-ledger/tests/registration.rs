// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::root_scheme;
use hw_ledger::build::{new_registration, party_of};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::records::{Envelope, PartyRegistration};
use hw_types::reject::{Outcome, Reject};

fn state() -> State {
    let g = Genesis {
        domain_label: "test".into(),
        ordering_alg: 5,
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    };
    genesis_state(&g, &Config::default())
}

fn reg(alg: AlgId, seed: u8, label: &str) -> PartyRegistration {
    let s = root_scheme(alg).unwrap();
    let kp = s.keygen(&vec![seed; s.seed_len()]).unwrap();
    new_registration(s, &kp, label)
}

fn run(st: &mut State, r: PartyRegistration) -> Outcome {
    apply(st, 100, &Envelope::PartyRegistration(r))
}

#[test]
fn rule_4_1_accepts_valid_registration_for_both_root_algorithms() {
    for alg in [AlgId::MlDsa65, AlgId::SlhDsaSha2_128s] {
        let mut st = state();
        let s = root_scheme(alg).unwrap();
        let kp = s.keygen(&vec![3u8; s.seed_len()]).unwrap();
        let r = new_registration(s, &kp, "alice");
        assert_eq!(run(&mut st, r.clone()), Outcome::Accepted);
        let rec = &st.parties[&party_of(s, &kp)];
        assert_eq!(rec.root_alg, alg.to_u8());
        assert_eq!(rec.root_pk, r.root_pk);
    }
}

#[test]
fn rule_4_1_bad_self_signature() {
    let mut st = state();
    let mut r = reg(AlgId::MlDsa65, 1, "a");
    r.label = "b".into();
    assert_eq!(run(&mut st, r), Outcome::Rejected(Reject::BadRootSignature));
    let mut r = reg(AlgId::MlDsa65, 1, "a");
    r.self_sig[0] ^= 1;
    assert_eq!(run(&mut st, r), Outcome::Rejected(Reject::BadRootSignature));
}

#[test]
fn rule_4_1_duplicate_party() {
    let mut st = state();
    let r = reg(AlgId::MlDsa65, 1, "a");
    assert_eq!(run(&mut st, r.clone()), Outcome::Accepted);
    assert_eq!(run(&mut st, r), Outcome::Rejected(Reject::Duplicate));
    assert_eq!(st.parties.len(), 1);
}

#[test]
fn rule_4_1_label_too_long_is_malformed() {
    let mut st = state();
    let ok = reg(AlgId::MlDsa65, 1, &"x".repeat(64));
    assert_eq!(run(&mut st, ok), Outcome::Accepted);
    let long = reg(AlgId::MlDsa65, 2, &"x".repeat(65));
    assert_eq!(run(&mut st, long), Outcome::Rejected(Reject::Malformed));
}

#[test]
fn rule_4_1_non_root_algorithm_is_e_algorithm() {
    let mut st = state();
    for alg in [2u8, 3, 4, 5, 6, 7, 8, 9, 255] {
        let mut r = reg(AlgId::MlDsa65, 1, "a");
        r.root_alg = alg;
        assert_eq!(run(&mut st, r), Outcome::Rejected(Reject::Algorithm));
    }
}

#[test]
fn rule_4_1_wrong_length_public_key_does_not_panic() {
    let mut st = state();
    for pk in [vec![], vec![1u8; 3], vec![1u8; 100_000]] {
        let mut r = reg(AlgId::MlDsa65, 1, "a");
        r.root_pk = pk;
        assert_eq!(run(&mut st, r), Outcome::Rejected(Reject::BadRootSignature));
    }
}

#[test]
fn rejected_registration_leaves_state_unchanged() {
    let mut st = state();
    assert_eq!(run(&mut st, reg(AlgId::MlDsa65, 1, "a")), Outcome::Accepted);
    let before = st.clone();
    let mut bad = reg(AlgId::MlDsa65, 2, "b");
    bad.self_sig.clear();
    assert!(matches!(run(&mut st, bad), Outcome::Rejected(_)));
    assert!(matches!(
        run(&mut st, reg(AlgId::MlDsa65, 1, "a")),
        Outcome::Rejected(_)
    ));
    assert_eq!(st, before);
}
