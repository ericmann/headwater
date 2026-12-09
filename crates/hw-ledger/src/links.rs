// SPDX-License-Identifier: Apache-2.0

//! Domain links (PROTO 14.2): this domain's governance accepts a peer's ordering
//! attestations as fact (PROTO 14.3).

use crate::hashes::{domain_id, domain_link_hash};
use crate::quantum_day::meets_threshold;
use crate::state::{LinkState, State};
use hw_types::alg::AlgId;
use hw_types::records::DomainLink;
use hw_types::reject::{Outcome, Reject};

/// The five conditions of PROTO 14.2, in the order it states them. A rejection changes
/// nothing.
pub fn apply_domain_link(state: &mut State, link: &DomainLink) -> Outcome {
    match check(state, link) {
        Ok(()) => {
            let peer = domain_id(&link.peer_genesis);
            // An accepted record replaces the peer's entry; its nonces are kept.
            let mut used_nonces = state
                .links
                .remove(&peer)
                .map(|l| l.used_nonces)
                .unwrap_or_default();
            used_nonces.insert(link.nonce);
            state.links.insert(
                peer,
                LinkState {
                    ordering_pk: link.peer_genesis.ordering_pk.clone(),
                    inbound: link.inbound,
                    active: link.active,
                    used_nonces,
                },
            );
            Outcome::Accepted
        }
        Err(code) => Outcome::Rejected(code),
    }
}

fn check(state: &State, link: &DomainLink) -> Result<(), Reject> {
    if link.domain != state.domain {
        return Err(Reject::WrongDomain);
    }
    let peer = domain_id(&link.peer_genesis);
    if peer == state.domain {
        return Err(Reject::BadArgs);
    }
    if link.peer_genesis.ordering_alg != AlgId::OrderingMlDsa65.to_u8() {
        return Err(Reject::BadArgs);
    }
    if !meets_threshold(state, &domain_link_hash(link), &link.approvals) {
        return Err(Reject::Governance);
    }
    let used = state
        .links
        .get(&peer)
        .is_some_and(|l| l.used_nonces.contains(&link.nonce));
    if used {
        return Err(Reject::Duplicate);
    }
    Ok(())
}
