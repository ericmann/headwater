// SPDX-License-Identifier: Apache-2.0

//! The in-process environment of a cnsa scenario: a version-2 genesis under the cnsa
//! profile, and sealed bodies in the form of that genesis.

use hw_cli::demo::env::DemoEnv;
use hw_cli::demo::inproc::InProcEnv;
use hw_cli::demo::{Scenario, Topology, settings_of};
use hw_crypto::registry::root_scheme;
use hw_ledger::build::{new_registration, seal_for};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::genesis::{DomainGenesis, SealedForm};
use hw_types::records::Envelope;

fn cnsa_settings() -> Vec<(String, String)> {
    // The settings a cnsa scenario starts from: the defaults and the cnsa profile.
    let sc = Scenario {
        id: "T",
        title: "t",
        settings: "",
        assertions: &[],
        topology: Topology::Cnsa,
        run: hw_cli::demo::Run::Single(|_, _| {}),
    };
    settings_of(&sc)
}

fn env() -> InProcEnv {
    InProcEnv::new(&cnsa_settings()).unwrap()
}

#[test]
fn cnsa_environment_has_a_version_2_genesis_with_the_cnsa_lists() {
    let mut e = env();
    let DomainGenesis::V2(g) = e.domain_genesis() else {
        panic!("a version-2 genesis");
    };
    assert_eq!(g.root_algs, vec![AlgId::MlDsa87.to_u8()]);
    assert_eq!(g.chain_algs, vec![AlgId::P384.to_u8()]);
    assert_eq!(g.static_algs, vec![AlgId::StaticMlDsa87.to_u8()]);
    assert_eq!(g.ordering_alg, AlgId::OrderingMlDsa87.to_u8());
    assert_eq!(g.governance_alg, AlgId::GovernanceMlDsa87.to_u8());
    assert_eq!(g.seal_alg, AlgId::HybridSealP384.to_u8());
    // The governance keys of the environment are ml-dsa-87 keys.
    assert!(g.governance.iter().all(|k| k.len() == 2592));
    // `genesis()` is the version-1 view and says so on a version-2 domain.
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| e.genesis()));
    let message = caught
        .err()
        .and_then(|p| {
            p.downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        })
        .unwrap_or_default();
    assert!(
        message.contains("version-2 domain: use domain_genesis()"),
        "{message}"
    );
}

#[test]
fn cnsa_environment_seals_with_sealed2() {
    let mut e = env();
    let params = e.domain_genesis().params().unwrap();
    let scheme = root_scheme(AlgId::MlDsa87).unwrap();
    let keys = scheme.keygen(&vec![9; scheme.seed_len()]).unwrap();
    let registration = to_bytes(&Envelope::PartyRegistration(new_registration(
        scheme, &keys, "p",
    )));
    let mut n = 0u8;
    let mut entropy = move |b: &mut [u8]| {
        for x in b.iter_mut() {
            n = n.wrapping_add(1);
            *x = n;
        }
    };
    let (form, body) = seal_for(&params, &registration, &mut entropy).unwrap();
    assert_eq!(form, SealedForm::Sealed2);
    e.submit_sealed_raw(form, &body).unwrap();
    assert_eq!(e.sequencer().lock().unwrap().queue_snapshot().len(), 1);
    // The version-1 form is refused by this domain, with its code.
    let refused = e.submit_sealed_raw(SealedForm::Sealed, &body).unwrap_err();
    assert_eq!(refused, "E_ALGORITHM");
    assert_eq!(e.sequencer().lock().unwrap().queue_snapshot().len(), 1);
}
