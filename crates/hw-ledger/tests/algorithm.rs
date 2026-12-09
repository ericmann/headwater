// SPDX-License-Identifier: Apache-2.0

//! `E_ALGORITHM` (PROTO 4.1, 4.2, 6.3, 12) and the ledger reading `DomainParams` (SPEC 6.3, D13).

mod common;

use common::{START, V2Domain, cnsa_params, v2_domain};
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_crypto::traits::{KeyPair, RootScheme};
use hw_ledger::build::{
    DelegationParams, approve_quantum_day, id_of, new_delegation, new_quantum_day,
    new_registration, party_of,
};
use hw_ledger::hashes::party_id;
use hw_ledger::quantum_day::quantum_day_time;
use hw_ledger::state::{PartyRecord, genesis_state};
use hw_ledger::{Divergence, State, apply, verify_and_replay};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::PartyId;
use hw_types::records::{Delegation, DelegationKind, Envelope, PartyRegistration, Scope};
use hw_types::reject::{Outcome, Reject};

const ALGORITHM: Outcome = Outcome::Rejected(Reject::Algorithm);

fn v1_state() -> State {
    let g = Genesis {
        domain_label: "v1".into(),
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

struct Party {
    scheme: &'static dyn RootScheme,
    keys: KeyPair,
    id: PartyId,
}

fn party(alg: AlgId, seed: u8) -> Party {
    let scheme = root_scheme(alg).unwrap();
    let keys = scheme.keygen(&vec![seed; scheme.seed_len()]).unwrap();
    let id = party_of(scheme, &keys);
    Party { scheme, keys, id }
}

fn registration(p: &Party) -> PartyRegistration {
    new_registration(p.scheme, &p.keys, "p")
}

fn run(st: &mut State, t: u64, e: Envelope) -> Outcome {
    apply(st, t, &e)
}

fn register(st: &mut State, p: &Party) {
    assert_eq!(
        run(st, 1, Envelope::PartyRegistration(registration(p))),
        Outcome::Accepted
    );
}

fn delegation(st: &State, p: &Party, kind: DelegationKind, nonce: u8) -> Delegation {
    new_delegation(
        p.scheme,
        &p.keys,
        DelegationParams {
            party: p.id,
            domain: st.domain,
            kind,
            scope: Scope {
                templates: Vec::new(),
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: 1,
            supersedes: None,
            nonce: [nonce; 16],
        },
    )
}

fn chain(alg: u8) -> DelegationKind {
    DelegationKind::Chain { alg, c1: [9; 32] }
}

fn static_kind(alg: AlgId) -> DelegationKind {
    let pk = lane_scheme(alg)
        .unwrap()
        .keypair_from_bytes(&[5; 32])
        .unwrap()
        .pk;
    DelegationKind::Static {
        alg: alg.to_u8(),
        pk,
    }
}

fn delegate(st: &mut State, p: &Party, kind: DelegationKind) -> Outcome {
    let d = delegation(st, p, kind, 1);
    run(st, 2, Envelope::Delegation(d))
}

#[test]
fn rule_4_1_registration_with_an_unlisted_root_alg_is_e_algorithm() {
    // ml-dsa-87 on a version-1 domain; ml-dsa-65 and the hash-based root on a cnsa domain.
    let mut st = v1_state();
    let p = party(AlgId::MlDsa87, 1);
    assert_eq!(
        run(&mut st, 1, Envelope::PartyRegistration(registration(&p))),
        ALGORITHM
    );
    let mut d = v2_domain(&cnsa_params());
    for alg in [AlgId::MlDsa65, AlgId::SlhDsaSha2_128s] {
        let p = party(alg, 1);
        assert_eq!(
            run(
                &mut d.state,
                1,
                Envelope::PartyRegistration(registration(&p))
            ),
            ALGORITHM,
            "{alg}"
        );
    }
}

#[test]
fn rule_4_2_chain_delegation_with_an_unlisted_alg_is_e_algorithm() {
    let mut d = v2_domain(&cnsa_params());
    let p = party(AlgId::MlDsa87, 1);
    register(&mut d.state, &p);
    for alg in [AlgId::P256, AlgId::Ed25519] {
        assert_eq!(
            delegate(&mut d.state, &p, chain(alg.to_u8())),
            ALGORITHM,
            "{alg}"
        );
    }
    // A domain with no `Chain` algorithm accepts none.
    let mut params = cnsa_params();
    params.chain_algs = vec![];
    let mut d = v2_domain(&params);
    let p = party(AlgId::MlDsa87, 1);
    register(&mut d.state, &p);
    assert_eq!(
        delegate(&mut d.state, &p, chain(AlgId::P384.to_u8())),
        ALGORITHM
    );
}

#[test]
fn rule_4_2_static_delegation_with_an_unlisted_alg_is_e_algorithm() {
    let mut d = v2_domain(&cnsa_params());
    let p = party(AlgId::MlDsa87, 1);
    register(&mut d.state, &p);
    for alg in [AlgId::MlDsa44, AlgId::StaticMlDsa65] {
        assert_eq!(
            delegate(&mut d.state, &p, static_kind(alg)),
            ALGORITHM,
            "{alg}"
        );
    }
}

#[test]
fn v1_genesis_refuses_each_0_4_identifier() {
    let mut st = v1_state();
    let p = party(AlgId::MlDsa65, 1);
    register(&mut st, &p);
    assert_eq!(delegate(&mut st, &p, chain(AlgId::P384.to_u8())), ALGORITHM);
    for alg in [AlgId::StaticMlDsa65, AlgId::StaticMlDsa87] {
        assert_eq!(delegate(&mut st, &p, static_kind(alg)), ALGORITHM, "{alg}");
    }
    let root = party(AlgId::MlDsa87, 2);
    assert_eq!(
        run(&mut st, 1, Envelope::PartyRegistration(registration(&root))),
        ALGORITHM
    );
}

#[test]
fn an_identifier_that_names_no_row_is_e_algorithm() {
    let mut st = v1_state();
    let p = party(AlgId::MlDsa65, 1);
    let mut reg = registration(&p);
    reg.root_alg = 200;
    assert_eq!(run(&mut st, 1, Envelope::PartyRegistration(reg)), ALGORITHM);
    register(&mut st, &p);
    let pk = vec![0u8; 8];
    for kind in [
        chain(200),
        DelegationKind::Static { alg: 200, pk },
        chain(16),
    ] {
        assert_eq!(delegate(&mut st, &p, kind), ALGORITHM);
    }
}

#[test]
fn d13_registration_algorithm_before_bad_root_signature() {
    let mut st = v1_state();
    let p = party(AlgId::MlDsa87, 1);
    let mut reg = registration(&p);
    reg.self_sig = vec![0; 3];
    assert_eq!(run(&mut st, 1, Envelope::PartyRegistration(reg)), ALGORITHM);
}

#[test]
fn d13_registration_algorithm_before_duplicate() {
    let mut st = v1_state();
    let p = party(AlgId::MlDsa87, 1);
    // The party is on the ledger already (a record the domain would no longer accept).
    st.parties.insert(
        party_id(AlgId::MlDsa87.to_u8(), &p.keys.pk),
        PartyRecord {
            root_alg: AlgId::MlDsa87.to_u8(),
            root_pk: p.keys.pk.clone(),
        },
    );
    assert_eq!(
        run(&mut st, 1, Envelope::PartyRegistration(registration(&p))),
        ALGORITHM
    );
}

#[test]
fn d13_delegation_unknown_party_before_algorithm() {
    let mut st = v1_state();
    let p = party(AlgId::MlDsa65, 1);
    assert_eq!(
        delegate(&mut st, &p, chain(AlgId::P384.to_u8())),
        Outcome::Rejected(Reject::UnknownParty)
    );
}

#[test]
fn d13_delegation_wrong_domain_before_algorithm() {
    let mut st = v1_state();
    let p = party(AlgId::MlDsa65, 1);
    register(&mut st, &p);
    let mut d = delegation(&st, &p, chain(AlgId::P384.to_u8()), 1);
    d.domain = hw_types::ids::DomainId([0xee; 32]);
    assert_eq!(
        run(&mut st, 2, Envelope::Delegation(d)),
        Outcome::Rejected(Reject::WrongDomain)
    );
}

#[test]
fn d13_delegation_algorithm_before_bad_root_signature() {
    let mut st = v1_state();
    let p = party(AlgId::MlDsa65, 1);
    register(&mut st, &p);
    let mut d = delegation(&st, &p, chain(AlgId::P384.to_u8()), 1);
    d.root_sig = vec![0; 3];
    assert_eq!(run(&mut st, 2, Envelope::Delegation(d)), ALGORITHM);
}

#[test]
fn v2_domain_accepts_its_listed_algorithms() {
    let mut d = v2_domain(&cnsa_params());
    let p = party(AlgId::MlDsa87, 1);
    register(&mut d.state, &p);
    assert_eq!(
        delegate(&mut d.state, &p, chain(AlgId::P384.to_u8())),
        Outcome::Accepted
    );
    let del = delegation(&d.state, &p, static_kind(AlgId::StaticMlDsa87), 2);
    assert_eq!(
        run(&mut d.state, 3, Envelope::Delegation(del.clone())),
        Outcome::Accepted
    );
    assert!(d.state.lanes.contains_key(&id_of(&del)));
    // A domain that lists several rows accepts each of them.
    let mut params = cnsa_params();
    params.root_algs = vec![AlgId::MlDsa65, AlgId::MlDsa87];
    params.static_algs = vec![AlgId::MlDsa44, AlgId::StaticMlDsa65];
    let mut d = v2_domain(&params);
    for (i, alg) in [AlgId::MlDsa65, AlgId::MlDsa87].into_iter().enumerate() {
        let p = party(alg, 3 + i as u8);
        register(&mut d.state, &p);
    }
}

#[test]
fn v2_attestation_verifies_under_ml_dsa_87() {
    let mut d = v2_domain(&cnsa_params());
    let p = party(AlgId::MlDsa87, 1);
    let (outcome, first) = d.order(Envelope::PartyRegistration(registration(&p)));
    assert_eq!(outcome, Outcome::Accepted);
    assert_eq!(
        first.attestation.len(),
        AlgId::OrderingMlDsa87.sig_len().unwrap()
    );
    // A replica built from the same genesis replays it under the ordering key.
    let mut replica = replica_of(&d);
    assert_eq!(
        verify_and_replay(&mut replica, None, &first, &d.genesis.ordering_pk),
        Ok(())
    );
    // The same batch under another row's signature is refused before anything is replayed.
    let mut other = first.clone();
    let wrong = hw_crypto::registry::attestor(AlgId::OrderingMlDsa65, &[1; 32]).unwrap();
    other.attestation = wrong.attest(&hw_ledger::hashes::batch_hash(&other.header));
    let mut replica = replica_of(&d);
    assert_eq!(
        verify_and_replay(&mut replica, None, &other, &d.genesis.ordering_pk),
        Err(Divergence::BadAttestation)
    );
}

fn replica_of(d: &V2Domain) -> State {
    let params = hw_types::genesis::DomainParams::try_from(&d.genesis).unwrap();
    hw_ledger::state::genesis_state_params(d.state.domain, &params, &Config::default())
}

#[test]
fn v2_governance_verifies_under_ml_dsa_87() {
    // Governance keys are ml-dsa-87; the lanes stay on the 0.3 rows.
    let mut params = cnsa_params();
    params.root_algs = vec![AlgId::MlDsa65];
    params.chain_algs = vec![AlgId::P256, AlgId::Ed25519];
    params.static_algs = vec![AlgId::MlDsa44];
    let mut d = v2_domain(&params);
    let eff = START + d.state.rules.min_notice_ms * 1000 + 10;
    let affected = vec![AlgId::P256.to_u8(), AlgId::Ed25519.to_u8()];
    let record = |d: &V2Domain, members: &[u32], keys_of: &[KeyPair]| {
        let approvals = members
            .iter()
            .map(|m| {
                approve_quantum_day(
                    *m,
                    &keys_of[*m as usize],
                    d.state.domain,
                    eff,
                    affected.clone(),
                    [1; 16],
                )
            })
            .collect();
        new_quantum_day(d.state.domain, eff, affected.clone(), [1; 16], approvals)
    };
    // Members of another parameter set sign something that does not verify.
    let scheme65 = root_scheme(AlgId::MlDsa65).unwrap();
    let wrong: Vec<KeyPair> = (0..3u8)
        .map(|i| scheme65.keygen(&vec![i; scheme65.seed_len()]).unwrap())
        .collect();
    let bad = record(&d, &[0, 1], &wrong);
    assert_eq!(
        d.order(Envelope::QuantumDay(bad)).0,
        Outcome::Rejected(Reject::Governance)
    );
    let good = record(&d, &[0, 1], &d.governance);
    assert_eq!(d.order(Envelope::QuantumDay(good)).0, Outcome::Accepted);
    assert_eq!(quantum_day_time(&d.state), Some(eff));
    assert_eq!(d.state.retirement.len(), 2);
}

#[test]
fn e_algorithm_changes_no_state() {
    let mut st = v1_state();
    let p = party(AlgId::MlDsa65, 1);
    register(&mut st, &p);
    let before = st.clone();
    let root = party(AlgId::MlDsa87, 2);
    assert_eq!(
        run(&mut st, 5, Envelope::PartyRegistration(registration(&root))),
        ALGORITHM
    );
    assert_eq!(delegate(&mut st, &p, chain(AlgId::P384.to_u8())), ALGORITHM);
    assert_eq!(st, before);
}
