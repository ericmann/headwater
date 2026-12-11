// SPDX-License-Identifier: Apache-2.0

//! `DomainLink2` and the peer's ordering algorithm (PROTO 14.2, D14): the five conditions,
//! the algorithm kept in link state, and evidence verified under it inside `Assign` and
//! `Reclaim`.

mod common;

use common::{Net, V2Domain, cnsa_params, v2_domain};
use hw_contracts::iou::IouArgs;
use hw_crypto::registry::{attestor, root_scheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, approve_domain_link, approve_domain_link2, assign_command,
    first_commitment, id_of, new_delegation, new_domain_link, new_domain_link2, new_registration,
    new_submission, party_of, reclaim_command, unassign_command,
};
use hw_ledger::evidence::evidence;
use hw_ledger::hashes::{batch_hash, domain_id, domain_id_v2};
use hw_ledger::{InboundDecision, apply};
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::contract::Contract;
use hw_types::genesis::Genesis2;
use hw_types::ids::{DomainId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, DomainLink2, Envelope, Inbound, Scope};
use hw_types::reject::{Outcome, Reject};

fn rejected(r: Reject) -> Outcome {
    Outcome::Rejected(r)
}

fn peer_genesis(label: &str, ordering: AlgId) -> Genesis2 {
    let mut params = cnsa_params();
    params.domain_label = label.into();
    params.ordering_alg = ordering;
    v2_domain(&params).genesis
}

fn domain(label: &str) -> V2Domain {
    let mut params = cnsa_params();
    params.domain_label = label.into();
    v2_domain(&params)
}

fn link2(
    d: &V2Domain,
    domain: DomainId,
    peer: &Genesis2,
    inbound: Inbound,
    active: bool,
    nonce: u8,
    who: &[u32],
) -> DomainLink2 {
    let mut l = new_domain_link2(domain, peer.clone(), inbound, active, [nonce; 16]);
    for m in who {
        approve_domain_link2(&mut l, *m, &d.governance[*m as usize]);
    }
    l
}

fn good(d: &V2Domain, peer: &Genesis2, nonce: u8) -> DomainLink2 {
    link2(d, d.state.domain, peer, Inbound::Any, true, nonce, &[0, 1])
}

fn run(d: &mut V2Domain, l: DomainLink2) -> Outcome {
    apply(&mut d.state, 10, &Envelope::DomainLink2(l))
}

fn refused(d: &mut V2Domain, l: DomainLink2, code: Reject) {
    let before = d.state.clone();
    assert_eq!(run(d, l), rejected(code));
    assert_eq!(d.state, before);
}

#[test]
fn link2_rule_1_wrong_domain() {
    let mut d = domain("here");
    let peer = peer_genesis("there", AlgId::OrderingMlDsa87);
    let l = link2(&d, DomainId([9; 32]), &peer, Inbound::Any, true, 1, &[0, 1]);
    refused(&mut d, l, Reject::WrongDomain);
}

#[test]
fn link2_rule_2_peer_is_this_domain() {
    let mut d = domain("here");
    let own = d.genesis.clone();
    let l = good(&d, &own, 1);
    refused(&mut d, l, Reject::BadArgs);
}

#[test]
fn link2_rule_3_peer_ordering_alg_not_an_ordering_row() {
    let mut d = domain("here");
    for alg in [
        AlgId::MlDsa65,
        AlgId::MlDsa87,
        AlgId::GovernanceMlDsa87,
        AlgId::HybridSealP384,
    ] {
        let mut peer = peer_genesis("there", AlgId::OrderingMlDsa87);
        peer.ordering_alg = alg.to_u8();
        let l = good(&d, &peer, 1);
        refused(&mut d, l, Reject::BadArgs);
    }
    let mut peer = peer_genesis("there", AlgId::OrderingMlDsa87);
    peer.ordering_alg = 200;
    let l = good(&d, &peer, 1);
    refused(&mut d, l, Reject::BadArgs);
}

#[test]
fn link2_rule_3_accepts_both_ordering_rows() {
    for alg in [AlgId::OrderingMlDsa65, AlgId::OrderingMlDsa87] {
        let mut d = domain("here");
        let peer = peer_genesis("there", alg);
        let l = good(&d, &peer, 1);
        assert_eq!(run(&mut d, l), Outcome::Accepted, "{alg}");
    }
}

#[test]
fn link2_rule_4_below_threshold() {
    let mut d = domain("here");
    let peer = peer_genesis("there", AlgId::OrderingMlDsa87);
    let one = link2(&d, d.state.domain, &peer, Inbound::Any, true, 1, &[0]);
    refused(&mut d, one, Reject::Governance);
    // A signature over another record does not count.
    let mut altered = good(&d, &peer, 1);
    altered.active = false;
    refused(&mut d, altered, Reject::Governance);
}

#[test]
fn link2_rule_5_nonce_reused() {
    let mut d = domain("here");
    let peer = peer_genesis("there", AlgId::OrderingMlDsa87);
    let l = good(&d, &peer, 1);
    assert_eq!(run(&mut d, l.clone()), Outcome::Accepted);
    refused(&mut d, l, Reject::Duplicate);
}

#[test]
fn link_state_keeps_the_peer_ordering_alg() {
    let mut d = domain("here");
    for (label, alg) in [("a", AlgId::OrderingMlDsa87), ("b", AlgId::OrderingMlDsa65)] {
        let peer = peer_genesis(label, alg);
        let l = good(&d, &peer, 1);
        assert_eq!(run(&mut d, l), Outcome::Accepted);
        let state = &d.state.links[&domain_id_v2(&peer)];
        assert_eq!(state.ordering_alg, alg);
        assert_eq!(state.ordering_pk, peer.ordering_pk);
    }
}

#[test]
fn v1_link_records_ml_dsa_65_as_the_peer_ordering_alg() {
    let mut net = Net::new(2);
    net.link(0, 1, Inbound::Any, true);
    let link = &net.domains[0].state.links[&net.id(1)];
    assert_eq!(link.ordering_alg, AlgId::OrderingMlDsa65);
}

#[test]
fn either_kind_replaces_the_peer_entry() {
    // A `DomainLink2` replaces the entry its own earlier record made, nonces kept.
    let mut d = domain("here");
    let peer = peer_genesis("there", AlgId::OrderingMlDsa87);
    let id = domain_id_v2(&peer);
    let first = good(&d, &peer, 1);
    assert_eq!(run(&mut d, first), Outcome::Accepted);
    let off = link2(
        &d,
        d.state.domain,
        &peer,
        Inbound::PqOnly,
        false,
        2,
        &[0, 1],
    );
    assert_eq!(run(&mut d, off), Outcome::Accepted);
    let l = &d.state.links[&id];
    assert!(!l.active && l.inbound == Inbound::PqOnly);
    assert_eq!(l.used_nonces.len(), 2);
    // A `DomainLink` replaces the entry of a version-1 peer in the same way.
    let mut net = Net::new(2);
    net.link(0, 1, Inbound::Any, true);
    net.link(0, 1, Inbound::PqOnly, false);
    let l = &net.domains[0].state.links[&net.id(1)];
    assert!(!l.active && l.inbound == Inbound::PqOnly);
    assert_eq!(l.used_nonces.len(), 2);
}

#[test]
fn v1_domain_links_a_v2_peer_and_v2_links_a_v1_peer() {
    // A version-1 domain records a version-2 peer with a `DomainLink2`.
    let mut net = Net::new(2);
    let peer = peer_genesis("there", AlgId::OrderingMlDsa87);
    let mut l = new_domain_link2(net.id(0), peer.clone(), Inbound::Any, true, [1; 16]);
    for m in 0..2 {
        approve_domain_link2(&mut l, m, &net.domains[0].governance[m as usize]);
    }
    let (outcome, _) = net.apply(0, Envelope::DomainLink2(l));
    assert_eq!(outcome, Outcome::Accepted);
    assert_eq!(
        net.domains[0].state.links[&domain_id_v2(&peer)].ordering_alg,
        AlgId::OrderingMlDsa87
    );
    // A version-2 domain records a version-1 peer with a `DomainLink`.
    let mut d = domain("here");
    let v1 = net.domains[1].genesis.clone();
    let mut l = new_domain_link(d.state.domain, v1.clone(), Inbound::Any, true, [2; 16]);
    for m in 0..2 {
        approve_domain_link(&mut l, m, &d.governance[m as usize]);
    }
    assert_eq!(
        apply(&mut d.state, 10, &Envelope::DomainLink(l)),
        Outcome::Accepted
    );
    assert_eq!(
        d.state.links[&domain_id(&v1)].ordering_alg,
        AlgId::OrderingMlDsa65
    );
}

/// Two version-2 domains linked both ways, one party registered on both with a `Chain`
/// lane of its own on each, and an `Iou` on the source.
struct Pair {
    src: V2Domain,
    dst: V2Domain,
    lane_src: ChainSigner,
    lane_dst: ChainSigner,
    iou: Contract,
}

fn registered(d: &mut V2Domain, scheme: &dyn hw_crypto::traits::RootScheme) -> PartyId {
    let keys = scheme.keygen(&vec![9; scheme.seed_len()]).unwrap();
    let reg = new_registration(scheme, &keys, "a");
    assert_eq!(
        d.order(Envelope::PartyRegistration(reg)).0,
        Outcome::Accepted
    );
    party_of(scheme, &keys)
}

fn lane(d: &mut V2Domain, id: PartyId, seed: u8) -> ChainSigner {
    let scheme = root_scheme(AlgId::MlDsa87).unwrap();
    let keys = scheme.keygen(&vec![9; scheme.seed_len()]).unwrap();
    let seed = [seed; 32];
    let del = new_delegation(
        scheme,
        &keys,
        DelegationParams {
            party: id,
            domain: d.state.domain,
            kind: DelegationKind::Chain {
                alg: AlgId::P384.to_u8(),
                c1: first_commitment(AlgId::P384, &seed),
            },
            scope: Scope {
                templates: Vec::new(),
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: u64::MAX,
            supersedes: None,
            nonce: [seed[0]; 16],
        },
    );
    let did = id_of(&del);
    assert_eq!(d.order(Envelope::Delegation(del)).0, Outcome::Accepted);
    ChainSigner::new(AlgId::P384, seed, id, did)
}

fn submit(
    d: &mut V2Domain,
    signer: &mut ChainSigner,
    n: u8,
    command: Command,
) -> (Outcome, Evidence) {
    let sid = SubmissionId([n; 16]);
    let auth = signer.authorize(&d.state.domain, &sid, u64::MAX, &command);
    let s = new_submission(d.state.domain, sid, u64::MAX, command, vec![auth]);
    let (outcome, batch) = d.order(Envelope::Submission(s));
    (outcome, evidence(&batch, 0))
}

fn pair(inbound_at_dst: Inbound) -> Pair {
    let mut src = domain("source");
    let mut dst = domain("target");
    let (sg, dg) = (src.genesis.clone(), dst.genesis.clone());
    let l = link2(&src, src.state.domain, &dg, Inbound::Any, true, 1, &[0, 1]);
    assert_eq!(src.order(Envelope::DomainLink2(l)).0, Outcome::Accepted);
    let l = link2(
        &dst,
        dst.state.domain,
        &sg,
        inbound_at_dst,
        true,
        1,
        &[0, 1],
    );
    assert_eq!(dst.order(Envelope::DomainLink2(l)).0, Outcome::Accepted);
    let scheme = root_scheme(AlgId::MlDsa87).unwrap();
    let id = registered(&mut src, scheme);
    assert_eq!(registered(&mut dst, scheme), id);
    let mut lane_src = lane(&mut src, id, 1);
    let lane_dst = lane(&mut dst, id, 2);
    let create = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: id,
            owner: id,
            amount: 5,
        }
        .to_bytes(),
    };
    assert_eq!(
        submit(&mut src, &mut lane_src, 1, create).0,
        Outcome::Accepted
    );
    let iou = src.state.contracts.values().next().unwrap().clone();
    Pair {
        src,
        dst,
        lane_src,
        lane_dst,
        iou,
    }
}

impl Pair {
    fn leave(&mut self) -> Evidence {
        let command = unassign_command(&self.iou, self.dst.state.domain);
        let (outcome, e) = submit(&mut self.src, &mut self.lane_src, 2, command);
        assert_eq!(outcome, Outcome::Accepted);
        e
    }

    fn arrive(&mut self, evidence: Evidence) -> (Outcome, Evidence) {
        let command = assign_command(self.iou.clone(), evidence);
        submit(&mut self.dst, &mut self.lane_dst, 3, command)
    }
}

/// The same bundle, re-attested under another algorithm.
fn reattested(e: &Evidence, alg: AlgId) -> Evidence {
    let mut forged = e.clone();
    forged.attestation = attestor(alg, &[1; 32])
        .unwrap()
        .attest(&batch_hash(&forged.header));
    forged
}

#[test]
fn assign_verifies_evidence_attested_with_ml_dsa_87() {
    let mut p = pair(Inbound::Any);
    let e = p.leave();
    assert_eq!(
        e.attestation.len(),
        AlgId::OrderingMlDsa87.sig_len().unwrap()
    );
    assert_eq!(p.arrive(e).0, Outcome::Accepted);
    assert!(p.dst.state.contracts.contains_key(&p.iou.id));
}

#[test]
fn assign_with_evidence_under_the_wrong_ordering_alg_is_e_bad_evidence() {
    let mut p = pair(Inbound::Any);
    let e = p.leave();
    let forged = reattested(&e, AlgId::OrderingMlDsa65);
    let before = p.dst.state.clone();
    assert_eq!(p.arrive(forged).0, rejected(Reject::BadEvidence));
    assert_eq!(p.dst.state.contracts, before.contracts);
    assert!(p.dst.state.inbound.is_empty());
    // The genuine bundle is still accepted.
    assert_eq!(p.arrive(e).0, Outcome::Accepted);
}

#[test]
fn reclaim_verifies_under_the_link_ordering_alg() {
    // The target accepts post-quantum moves only, so a classical authorization is refused
    // and the refusal is recorded; the source reclaims on that evidence.
    let mut p = pair(Inbound::PqOnly);
    let e = p.leave();
    let (outcome, refusal) = p.arrive(e);
    assert_eq!(outcome, rejected(Reject::QuantumDay));
    assert!(
        p.dst
            .state
            .inbound
            .values()
            .all(|d| *d == InboundDecision::Refused)
    );
    assert_eq!(
        refusal.attestation.len(),
        AlgId::OrderingMlDsa87.sig_len().unwrap()
    );
    let forged = reattested(&refusal, AlgId::OrderingMlDsa65);
    let (outcome, _) = submit(&mut p.src, &mut p.lane_src, 4, reclaim_command(forged));
    assert_eq!(outcome, rejected(Reject::BadEvidence));
    let (outcome, _) = submit(&mut p.src, &mut p.lane_src, 5, reclaim_command(refusal));
    assert_eq!(outcome, Outcome::Accepted);
    assert!(p.src.state.contracts.contains_key(&p.iou.id));
}
