// SPDX-License-Identifier: Apache-2.0

//! Domain links (PROTO 14.2): this domain's governance accepts a peer's ordering
//! attestations as fact (PROTO 14.3).

use crate::hashes::{domain_id, domain_id_v2, domain_link_hash, domain_link2_hash};
use crate::quantum_day::meets_threshold;
use crate::state::{LinkState, State};
use hw_types::alg::{self, AlgId, Role};
use hw_types::ids::DomainId;
use hw_types::records::{Approval, DomainLink, DomainLink2, Inbound};
use hw_types::reject::{Outcome, Reject};

/// What the five conditions read, whichever kind of record carries it.
struct Record<'a> {
    domain: DomainId,
    peer: DomainId,
    peer_ordering_alg: u8,
    peer_ordering_pk: &'a [u8],
    /// Which ordering rows the record may name for the peer.
    accepts_alg: fn(AlgId) -> bool,
    digest: [u8; 32],
    approvals: &'a [Approval],
    inbound: Inbound,
    active: bool,
    nonce: [u8; 16],
}

/// A `DomainLink` accepts only the version-1 ordering row; a `DomainLink2` any ordering row.
fn v1_row(a: AlgId) -> bool {
    a == alg::V1_ORDERING
}

fn any_ordering_row(a: AlgId) -> bool {
    a.role() == Role::Ordering
}

/// The five conditions of PROTO 14.2, in the order it states them. A rejection changes
/// nothing.
pub fn apply_domain_link(state: &mut State, link: &DomainLink) -> Outcome {
    apply_record(
        state,
        &Record {
            domain: link.domain,
            peer: domain_id(&link.peer_genesis),
            peer_ordering_alg: link.peer_genesis.ordering_alg,
            peer_ordering_pk: &link.peer_genesis.ordering_pk,
            accepts_alg: v1_row,
            digest: domain_link_hash(link),
            approvals: &link.approvals,
            inbound: link.inbound,
            active: link.active,
            nonce: link.nonce,
        },
    )
}

/// The same conditions for a `DomainLink2`, whose peer has a version-2 genesis.
pub fn apply_domain_link2(state: &mut State, link: &DomainLink2) -> Outcome {
    apply_record(
        state,
        &Record {
            domain: link.domain,
            peer: domain_id_v2(&link.peer_genesis),
            peer_ordering_alg: link.peer_genesis.ordering_alg,
            peer_ordering_pk: &link.peer_genesis.ordering_pk,
            accepts_alg: any_ordering_row,
            digest: domain_link2_hash(link),
            approvals: &link.approvals,
            inbound: link.inbound,
            active: link.active,
            nonce: link.nonce,
        },
    )
}

fn apply_record(state: &mut State, rec: &Record) -> Outcome {
    let ordering_alg = match check(state, rec) {
        Ok(a) => a,
        Err(code) => return Outcome::Rejected(code),
    };
    // An accepted record replaces the peer's entry; its nonces are kept.
    let mut used_nonces = state
        .links
        .remove(&rec.peer)
        .map(|l| l.used_nonces)
        .unwrap_or_default();
    used_nonces.insert(rec.nonce);
    state.links.insert(
        rec.peer,
        LinkState {
            ordering_pk: rec.peer_ordering_pk.to_vec(),
            ordering_alg,
            inbound: rec.inbound,
            active: rec.active,
            used_nonces,
        },
    );
    Outcome::Accepted
}

/// The conditions in order; on success, the peer's ordering row.
fn check(state: &State, rec: &Record) -> Result<AlgId, Reject> {
    if rec.domain != state.domain {
        return Err(Reject::WrongDomain);
    }
    if rec.peer == state.domain {
        return Err(Reject::BadArgs);
    }
    let ordering_alg = AlgId::from_u8(rec.peer_ordering_alg)
        .filter(|a| (rec.accepts_alg)(*a))
        .ok_or(Reject::BadArgs)?;
    if !meets_threshold(state, &rec.digest, rec.approvals) {
        return Err(Reject::Governance);
    }
    let used = state
        .links
        .get(&rec.peer)
        .is_some_and(|l| l.used_nonces.contains(&rec.nonce));
    if used {
        return Err(Reject::Duplicate);
    }
    Ok(ordering_alg)
}
