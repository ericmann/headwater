// SPDX-License-Identifier: Apache-2.0

//! PROTO 14.2: domain links. One test per condition, asserting the code and that no
//! state changed, and one per adjacent pair for the order.

use hw_crypto::registry::root_scheme;
use hw_crypto::traits::KeyPair;
use hw_ledger::build::{approve_domain_link, new_domain_link};
use hw_ledger::hashes::domain_id;
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply, state_digest};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::DomainId;
use hw_types::records::{DomainLink, Envelope, Inbound};
use hw_types::reject::{Outcome, Reject};

fn keys(n: u8) -> Vec<KeyPair> {
    let s = root_scheme(AlgId::MlDsa65).unwrap();
    (0..n)
        .map(|i| s.keygen(&vec![i + 1; s.seed_len()]).unwrap())
        .collect()
}

fn genesis(label: &str, governance: &[KeyPair]) -> Genesis {
    Genesis {
        domain_label: label.into(),
        ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
        ordering_pk: label.as_bytes().to_vec(),
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: governance.iter().map(|k| k.pk.clone()).collect(),
        threshold: 2,
        created_at: 0,
    }
}

struct Rig {
    state: State,
    keys: Vec<KeyPair>,
    own: Genesis,
    peer: Genesis,
}

fn rig() -> Rig {
    let keys = keys(3);
    let own = genesis("here", &keys);
    let peer = genesis("there", &keys);
    Rig {
        state: genesis_state(&own, &Config::default()),
        keys,
        own,
        peer,
    }
}

impl Rig {
    /// A record about `peer`, approved by `who`.
    fn link(
        &self,
        domain: DomainId,
        peer: &Genesis,
        active: bool,
        nonce: u8,
        who: &[u32],
    ) -> DomainLink {
        let mut l = new_domain_link(domain, peer.clone(), Inbound::Any, active, [nonce; 16]);
        for m in who {
            approve_domain_link(&mut l, *m, &self.keys[*m as usize]);
        }
        l
    }

    fn good(&self, nonce: u8) -> DomainLink {
        self.link(self.state.domain, &self.peer, true, nonce, &[0, 1])
    }

    fn run(&mut self, link: DomainLink) -> Outcome {
        apply(&mut self.state, 10, &Envelope::DomainLink(link))
    }

    /// Apply a record that must be refused with `code` and change nothing.
    fn refused(&mut self, link: DomainLink, code: Reject) {
        let before = self.state.clone();
        assert_eq!(self.run(link), Outcome::Rejected(code));
        assert_eq!(self.state, before);
    }
}

const ELSEWHERE: DomainId = DomainId([9; 32]);

#[test]
fn link_rule_1_wrong_domain() {
    let mut r = rig();
    let l = r.link(ELSEWHERE, &r.peer, true, 1, &[0, 1]);
    r.refused(l, Reject::WrongDomain);
}

#[test]
fn link_rule_2_peer_is_this_domain() {
    let mut r = rig();
    let l = r.link(r.state.domain, &r.own, true, 1, &[0, 1]);
    r.refused(l, Reject::BadArgs);
}

#[test]
fn link_rule_3_peer_ordering_alg_not_ml_dsa_65() {
    let mut r = rig();
    // ML-DSA-65 as a root algorithm is not the ordering identifier either.
    for alg in [AlgId::MlDsa65, AlgId::P256, AlgId::GovernanceMlDsa65] {
        let mut peer = r.peer.clone();
        peer.ordering_alg = alg.to_u8();
        let l = r.link(r.state.domain, &peer, true, 1, &[0, 1]);
        r.refused(l, Reject::BadArgs);
    }
}

#[test]
fn link_rule_3_v1_link_refuses_an_ml_dsa_87_peer() {
    // A `DomainLink` keeps its 0.3 meaning: only the version-1 ordering row. The
    // ml-dsa-87 ordering row is for a `DomainLink2`.
    let mut r = rig();
    let mut peer = r.peer.clone();
    peer.ordering_alg = AlgId::OrderingMlDsa87.to_u8();
    let l = r.link(r.state.domain, &peer, true, 1, &[0, 1]);
    r.refused(l, Reject::BadArgs);
    let good = r.good(2);
    assert_eq!(r.run(good), Outcome::Accepted);
    let link = &r.state.links[&domain_id(&r.peer)];
    assert_eq!(link.ordering_alg, AlgId::OrderingMlDsa65);
}

#[test]
fn link_rule_4_below_threshold() {
    let mut r = rig();
    let one = r.link(r.state.domain, &r.peer, true, 1, &[0]);
    r.refused(one, Reject::Governance);
    // A signature over a different record does not count.
    let mut altered = r.good(1);
    altered.inbound = Inbound::PqOnly;
    r.refused(altered, Reject::Governance);
    // Nor does a member number outside the genesis list.
    let mut outsider = r.link(r.state.domain, &r.peer, true, 1, &[0, 1]);
    outsider.approvals[1].member = 7;
    r.refused(outsider, Reject::Governance);
}

#[test]
fn link_rule_5_nonce_reused() {
    let mut r = rig();
    assert_eq!(r.run(r.good(1)), Outcome::Accepted);
    assert_eq!(r.run(r.good(2)), Outcome::Accepted);
    // The first nonce stays recorded after a replacement.
    r.refused(r.good(1), Reject::Duplicate);
    // The same nonce for another peer is a different record.
    let other = genesis("third", &r.keys);
    let l = r.link(r.state.domain, &other, true, 1, &[0, 1]);
    assert_eq!(r.run(l), Outcome::Accepted);
}

#[test]
fn link_rules_1_and_2_yield_rule_1() {
    let mut r = rig();
    let l = r.link(ELSEWHERE, &r.own, true, 1, &[0, 1]);
    r.refused(l, Reject::WrongDomain);
}

#[test]
fn link_rules_2_and_3_yield_rule_2() {
    let mut r = rig();
    // This domain's own genesis cannot also have a wrong algorithm and keep its id, so
    // the pair is a domain whose genesis already names another algorithm.
    let mut own = r.own.clone();
    own.ordering_alg = AlgId::P256.to_u8();
    r.state = genesis_state(&own, &Config::default());
    let l = r.link(r.state.domain, &own, true, 1, &[0]);
    r.refused(l, Reject::BadArgs);
}

#[test]
fn link_rules_3_and_4_yield_rule_3() {
    let mut r = rig();
    let mut peer = r.peer.clone();
    peer.ordering_alg = AlgId::P256.to_u8();
    let l = r.link(r.state.domain, &peer, true, 1, &[0]);
    r.refused(l, Reject::BadArgs);
}

#[test]
fn link_rules_4_and_5_yield_rule_4() {
    let mut r = rig();
    assert_eq!(r.run(r.good(1)), Outcome::Accepted);
    let l = r.link(r.state.domain, &r.peer, true, 1, &[0]);
    r.refused(l, Reject::Governance);
}

#[test]
fn accepted_link_replaces_the_earlier_record_for_the_peer() {
    let mut r = rig();
    assert_eq!(r.run(r.good(1)), Outcome::Accepted);
    let peer_id = domain_id(&r.peer);
    assert_eq!(r.state.links[&peer_id].inbound, Inbound::Any);
    let mut l = new_domain_link(
        r.state.domain,
        r.peer.clone(),
        Inbound::PqOnly,
        true,
        [2; 16],
    );
    approve_domain_link(&mut l, 1, &r.keys[1]);
    approve_domain_link(&mut l, 2, &r.keys[2]);
    assert_eq!(r.run(l), Outcome::Accepted);
    assert_eq!(r.state.links.len(), 1);
    let link = &r.state.links[&peer_id];
    assert_eq!(link.inbound, Inbound::PqOnly);
    assert!(link.active);
    assert_eq!(link.used_nonces.len(), 2);
}

#[test]
fn unlink_keeps_the_ordering_key() {
    let mut r = rig();
    assert_eq!(r.run(r.good(1)), Outcome::Accepted);
    let off = r.link(r.state.domain, &r.peer, false, 2, &[0, 1]);
    assert_eq!(r.run(off), Outcome::Accepted);
    let link = &r.state.links[&domain_id(&r.peer)];
    assert!(!link.active);
    assert_eq!(link.ordering_pk, r.peer.ordering_pk);
}

#[test]
fn one_member_signing_twice_counts_once() {
    let mut r = rig();
    let l = r.link(r.state.domain, &r.peer, true, 1, &[0, 0]);
    r.refused(l, Reject::Governance);
}

#[test]
fn link_does_not_change_state_digest() {
    let mut r = rig();
    let before = state_digest(&r.state);
    assert_eq!(r.run(r.good(1)), Outcome::Accepted);
    assert_eq!(state_digest(&r.state), before);
}
