// SPDX-License-Identifier: Apache-2.0

//! The in-process network the network scenarios run on.

use hw_cli::commands::issue_request;
use hw_cli::demo::env::Who;
use hw_cli::demo::net_env::{Domain, NetEnv, establish_links};
use hw_cli::demo::net_inproc::NetInProcEnv;
use hw_cli::demo::{DEFAULT_SETTINGS, parse_settings};
use hw_ledger::hashes::domain_id;
use hw_participant::LaneRequest;
use hw_types::alg::AlgId;
use hw_types::ids::PartyId;
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

fn env() -> NetInProcEnv {
    NetInProcEnv::new(&parse_settings(DEFAULT_SETTINGS)).unwrap()
}

#[test]
fn network_has_three_domains_with_distinct_ids_and_labels() {
    let mut env = env();
    let mut ids = BTreeSet::new();
    let mut starts = BTreeSet::new();
    for d in Domain::ALL {
        let genesis = env.genesis(d);
        assert_eq!(genesis.domain_label, d.label());
        ids.insert(domain_id(&genesis));
        starts.insert(env.now_micros(d));
        // Each has its own governance.
        let keys = env.governance_keys(d);
        assert_eq!(
            keys.iter().map(|k| k.pk.clone()).collect::<Vec<_>>(),
            genesis.governance
        );
    }
    assert_eq!(ids.len(), 3);
    assert_eq!(starts.len(), 3, "no two domains share a clock");
}

#[test]
fn participants_follow_the_documented_domains() {
    let mut env = env();
    for (who, want) in [
        (Who::A, vec!["coop", "main"]),
        (Who::B, vec!["bank", "main"]),
        (Who::C, vec!["main"]),
    ] {
        let api = env.participant(who);
        let labels: Vec<String> = api
            .domains()
            .unwrap()
            .into_iter()
            .map(|d| d.label)
            .collect();
        assert_eq!(labels, want);
        // A route that needs a domain is refused without one when there are two.
        assert_eq!(api.health().is_ok(), want.len() == 1);
        api.select_domain(Some("main")).unwrap();
        assert!(api.health().is_ok());
    }
}

#[test]
fn establish_links_links_coop_and_bank_with_main_both_ways() {
    let mut env = env();
    establish_links(&mut env).unwrap();
    let ids: Vec<_> = Domain::ALL
        .iter()
        .map(|d| domain_id(&env.genesis(*d)))
        .collect();
    let (coop, bank, main) = (ids[0], ids[1], ids[2]);
    for (who, label, peers) in [
        (Who::A, "coop", vec![main]),
        (Who::B, "bank", vec![main]),
        (Who::C, "main", vec![coop, bank]),
    ] {
        let api = env.participant(who);
        api.select_domain(Some(label)).unwrap();
        let links = api.links().unwrap();
        let got: BTreeSet<_> = links.iter().map(|l| l.peer_id).collect();
        assert_eq!(got, peers.into_iter().collect::<BTreeSet<_>>(), "{label}");
        assert!(links.iter().all(|l| l.active && l.inbound == "any"));
    }
}

/// A party of participant a, registered on `coop` and `main` with a lane on each.
fn member(env: &mut NetInProcEnv) -> PartyId {
    let api = env.participant(Who::A);
    api.select_domain(Some("coop")).unwrap();
    let party = api.create_party("M").unwrap();
    let registration = api.registration(party).unwrap();
    api.select_domain(Some("main")).unwrap();
    api.relay_registration(&registration).unwrap();
    env.settle();
    for label in ["coop", "main"] {
        let api = env.participant(Who::A);
        api.select_domain(Some(label)).unwrap();
        let request = LaneRequest {
            count: 1,
            ..LaneRequest::default()
        };
        api.create_lanes(party, &request).unwrap();
    }
    env.settle();
    party
}

#[test]
fn a_reassignment_runs_end_to_end_in_process() {
    let mut env = env();
    establish_links(&mut env).unwrap();
    let party = member(&mut env);
    let api = env.participant(Who::A);
    api.select_domain(Some("coop")).unwrap();
    api.submit_command(&issue_request(party, party, 100))
        .unwrap();
    env.settle();
    let api = env.participant(Who::A);
    let contract = api.contracts(None, None).unwrap()[0].id;
    let entry = api.reassign(contract, "coop", "main", party).unwrap();
    assert_eq!(entry.state, "Started");
    env.settle();
    let api = env.participant(Who::A);
    let seen = api.reassignments().unwrap();
    assert_eq!(seen.journal[0].state, "Assigned", "{:?}", seen.journal);
    assert_eq!(seen.outbound.len(), 1);
    assert!(api.contracts(None, None).unwrap().is_empty());
    // Every participant that follows `main` holds it, under the same digest.
    let digests: BTreeSet<[u8; 32]> = [Who::A, Who::B, Who::C]
        .into_iter()
        .map(|who| {
            let api = env.participant(who);
            api.select_domain(Some("main")).unwrap();
            assert!(
                api.contracts(None, None)
                    .unwrap()
                    .iter()
                    .any(|c| c.id == contract)
            );
            api.health().unwrap().state_digest
        })
        .collect();
    assert_eq!(digests.len(), 1);
}

#[test]
fn a_quantum_day_is_scheduled_on_one_domain_only() {
    let mut env = env();
    let signers: Vec<u32> = (0..env.config().governance.threshold).collect();
    let notice = env.config().quantum_day.min_notice_ms;
    let effective = env.now_micros(Domain::Main) + (notice + 1000) * 1000;
    assert_eq!(
        env.schedule_quantum_day(Domain::Main, effective, &signers),
        Outcome::Accepted
    );
    // Short of approvals it is the ledger that says no.
    assert_eq!(
        env.schedule_quantum_day(Domain::Coop, effective, &signers[..1]),
        Outcome::Rejected(Reject::Governance)
    );
    for d in Domain::ALL {
        let days = env
            .batches(d, 1)
            .iter()
            .flat_map(|b| b.entries.clone())
            .filter(|e| {
                matches!(e.envelope, hw_types::records::Envelope::QuantumDay(_))
                    && e.outcome() == Some(Outcome::Accepted)
            })
            .count();
        assert_eq!(days, usize::from(d == Domain::Main), "{}", d.label());
    }
}

#[test]
fn domain_settings_apply_to_their_domain_only() {
    let settings = parse_settings(DEFAULT_SETTINGS);
    let own: &[(&str, &[&str])] = &[("main", &["HW_ALGS_PROFILE=cnsa"])];
    let mut env = NetInProcEnv::with_domain_settings(&settings, own).unwrap();
    for d in Domain::ALL {
        let genesis = env.domain_genesis(d);
        let params = genesis.params().unwrap();
        if d == Domain::Main {
            assert_eq!(genesis.version(), 2);
            assert_eq!(params.root_algs, vec![AlgId::MlDsa87]);
            assert_eq!(params.chain_algs, vec![AlgId::P384]);
            assert_eq!(params.ordering_alg, AlgId::OrderingMlDsa87);
        } else {
            assert_eq!(genesis.version(), 1, "{}", d.label());
            assert_eq!(params.ordering_alg, AlgId::OrderingMlDsa65);
        }
        // Its governance signs with the algorithm its genesis names.
        let keys = env.governance_keys(d);
        assert_eq!(
            Some(keys[0].pk.len()),
            params.governance_alg.pk_len(),
            "{}",
            d.label()
        );
    }
    // The participants, on the shared settings, follow both kinds of domain.
    assert!(env.participant(Who::C).health().is_ok());
    // A label that names no domain is refused, not ignored.
    let unknown: &[(&str, &[&str])] = &[("mian", &["HW_ALGS_PROFILE=cnsa"])];
    assert!(NetInProcEnv::with_domain_settings(&settings, unknown).is_err());
}
