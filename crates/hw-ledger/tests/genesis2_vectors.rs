// SPDX-License-Identifier: Apache-2.0

//! Known answers for `domain_id_v2` (PROTO 12, SPEC 6.3). The second implementation below
//! is written from PROTO 1, 2 and 12 by hand: it assembles the bytes itself and calls only
//! `H`, never `canon` or the function under test. The committed values in
//! `vectors/genesis2.txt` were also computed outside this crate.

use hw_crypto::hash::h;
use hw_ledger::hashes::{domain_id, domain_id_v2, genesis_id};
use hw_types::genesis::{DomainGenesis, Genesis, Genesis2};
use hw_types::hexfmt;

const VECTORS: &str = include_str!("vectors/genesis2.txt");

fn committed(name: &str) -> &'static str {
    VECTORS
        .lines()
        .filter_map(|l| l.split_once(" = "))
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no vector named {name}"))
        .1
}

/// `u32(len) || bytes`; also a `list<u8>` (`u32(count)` then one byte per item).
fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(&(b.len() as u32).to_be_bytes());
    out.extend_from_slice(b);
}

/// A `list<bytes>`: `u32(count)` then each item length-prefixed.
fn put_byte_list(out: &mut Vec<u8>, items: &[Vec<u8>]) {
    out.extend_from_slice(&(items.len() as u32).to_be_bytes());
    for i in items {
        put_bytes(out, i);
    }
}

/// PROTO 12 field order, by hand.
fn preimage(g: &Genesis2) -> Vec<u8> {
    let mut o = Vec::new();
    put_bytes(&mut o, g.domain_label.as_bytes());
    o.push(g.ordering_alg);
    put_bytes(&mut o, &g.ordering_pk);
    o.push(g.seal_alg);
    put_bytes(&mut o, &g.seal_classical_pk);
    put_bytes(&mut o, &g.seal_kem_pk);
    o.push(g.governance_alg);
    put_byte_list(&mut o, &g.governance);
    o.extend_from_slice(&g.threshold.to_be_bytes());
    put_bytes(&mut o, &g.root_algs);
    put_bytes(&mut o, &g.chain_algs);
    put_bytes(&mut o, &g.static_algs);
    o.extend_from_slice(&g.created_at.to_be_bytes());
    o
}

fn inputs() -> Vec<Genesis2> {
    vec![
        Genesis2 {
            domain_label: "d0".into(),
            ordering_alg: 5,
            ordering_pk: vec![1; 8],
            seal_alg: 7,
            seal_classical_pk: vec![2; 32],
            seal_kem_pk: vec![3; 16],
            governance_alg: 6,
            governance: vec![vec![4; 8], vec![5; 8]],
            threshold: 2,
            root_algs: vec![0, 1],
            chain_algs: vec![2, 3],
            static_algs: vec![4],
            created_at: 100,
        },
        Genesis2 {
            domain_label: "cnsa-domain".into(),
            ordering_alg: 13,
            ordering_pk: vec![6; 8],
            seal_alg: 15,
            seal_classical_pk: vec![7; 49],
            seal_kem_pk: vec![8; 16],
            governance_alg: 14,
            governance: vec![vec![9; 8]],
            threshold: 1,
            root_algs: vec![9],
            chain_algs: vec![10],
            static_algs: vec![12],
            created_at: 200,
        },
        Genesis2 {
            domain_label: String::new(),
            ordering_alg: 5,
            ordering_pk: vec![],
            seal_alg: 7,
            seal_classical_pk: vec![],
            seal_kem_pk: vec![],
            governance_alg: 6,
            governance: vec![],
            threshold: 0,
            root_algs: vec![1],
            chain_algs: vec![],
            static_algs: vec![4, 11, 12],
            created_at: 0,
        },
    ]
}

#[test]
fn domain_id_v2_known_answers() {
    for (i, g) in inputs().iter().enumerate() {
        let want = h("hw/domain/v2", &preimage(g));
        assert_eq!(domain_id_v2(g).0, want, "second implementation, input {i}");
        assert_eq!(
            hexfmt::encode(&want),
            committed(&format!("domain_id_v2_{i}")),
            "committed value, input {i}"
        );
        assert_eq!(genesis_id(&DomainGenesis::V2(g.clone())), domain_id_v2(g));
    }
}

#[test]
fn v2_id_differs_from_the_v1_id_of_the_same_shared_fields() {
    let g2 = &inputs()[0];
    let g1 = Genesis {
        domain_label: g2.domain_label.clone(),
        ordering_alg: g2.ordering_alg,
        ordering_pk: g2.ordering_pk.clone(),
        seal_classical_pk: [2; 32],
        seal_kem_pk: g2.seal_kem_pk.clone(),
        governance: g2.governance.clone(),
        threshold: g2.threshold,
        created_at: g2.created_at,
    };
    assert_ne!(domain_id(&g1), domain_id_v2(g2));
    assert_eq!(genesis_id(&DomainGenesis::V1(g1.clone())), domain_id(&g1));
}
