// SPDX-License-Identifier: Apache-2.0

//! Known answers for the three hashes of PROTO 14.2 and 15 (SPEC 6.1). The second
//! implementation below is written from PROTO 1, 2 and 15 by hand: it assembles the
//! bytes itself and calls only `H`, whose own known-answer test is in `hw-crypto`.

use hw_crypto::hash::h;
use hw_ledger::hashes::{contract_digest, domain_link_hash, reassignment_id};
use hw_types::contract::Contract;
use hw_types::genesis::Genesis;
use hw_types::hexfmt;
use hw_types::ids::{ContractId, DomainId, PartyId};
use hw_types::records::{DomainLink, Inbound};

const VECTORS: &str = include_str!("vectors/reassign.txt");

fn committed(name: &str) -> &'static str {
    VECTORS
        .lines()
        .filter_map(|l| l.split_once(" = "))
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no vector named {name}"))
        .1
}

/// `u32(len) || bytes`.
fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(&(b.len() as u32).to_be_bytes());
    out.extend_from_slice(b);
}

/// `u32(count) || items`, for a set of parties in ascending order.
fn put_parties(out: &mut Vec<u8>, parties: &[[u8; 32]]) {
    out.extend_from_slice(&(parties.len() as u32).to_be_bytes());
    for p in parties {
        out.extend_from_slice(p);
    }
}

struct ContractInput {
    id: u8,
    template: &'static str,
    args: Vec<u8>,
    signatories: Vec<[u8; 32]>,
    observers: Vec<[u8; 32]>,
    created_at: u64,
}

fn contract_inputs() -> Vec<ContractInput> {
    vec![
        ContractInput {
            id: 1,
            template: "Iou",
            args: vec![2; 72],
            signatories: vec![[3; 32]],
            observers: vec![[4; 32]],
            created_at: 5,
        },
        ContractInput {
            id: 0,
            template: "",
            args: Vec::new(),
            signatories: Vec::new(),
            observers: Vec::new(),
            created_at: 0,
        },
        ContractInput {
            id: 255,
            template: "Treasury",
            args: vec![6, 7, 8],
            signatories: vec![[9; 32], [10; 32]],
            observers: vec![[11; 32], [12; 32], [13; 32]],
            created_at: u64::MAX,
        },
    ]
}

fn independent_contract_digest(c: &ContractInput) -> [u8; 32] {
    let mut b = Vec::new();
    b.extend_from_slice(&[c.id; 32]);
    put_bytes(&mut b, c.template.as_bytes());
    put_bytes(&mut b, &c.args);
    put_parties(&mut b, &c.signatories);
    put_parties(&mut b, &c.observers);
    b.extend_from_slice(&c.created_at.to_be_bytes());
    h("hw/contract/v1", &b)
}

fn typed(c: &ContractInput) -> Contract {
    Contract {
        id: ContractId([c.id; 32]),
        template: c.template.to_string(),
        args: c.args.clone(),
        signatories: c.signatories.iter().map(|p| PartyId(*p)).collect(),
        observers: c.observers.iter().map(|p| PartyId(*p)).collect(),
        created_at: c.created_at,
    }
}

#[test]
fn contract_digest_known_answers() {
    for (i, input) in contract_inputs().iter().enumerate() {
        let want = committed(&format!("contract_digest_{i}"));
        assert_eq!(hexfmt::encode(&independent_contract_digest(input)), want);
        assert_eq!(hexfmt::encode(&contract_digest(&typed(input))), want);
    }
}

/// `(S, T, contract_id, t_u)`, each id as the byte it repeats.
const ID_INPUTS: [(u8, u8, u8, u64); 3] = [
    (1, 2, 3, 4),
    (2, 1, 3, 4),
    (255, 0, 128, 1_764_612_000_000_000),
];

#[test]
fn reassignment_id_known_answers() {
    for (i, (s, t, c, t_u)) in ID_INPUTS.into_iter().enumerate() {
        let want = committed(&format!("reassignment_id_{i}"));
        let mut b = Vec::new();
        b.extend_from_slice(&[s; 32]);
        b.extend_from_slice(&[t; 32]);
        b.extend_from_slice(&[c; 32]);
        b.extend_from_slice(&t_u.to_be_bytes());
        assert_eq!(hexfmt::encode(&h("hw/reassign-id/v1", &b)), want);
        let got = reassignment_id(
            &DomainId([s; 32]),
            &DomainId([t; 32]),
            &ContractId([c; 32]),
            t_u,
        );
        assert_eq!(got.to_hex(), want);
    }
}

/// `(domain, peer label, inbound, active, nonce)`.
const LINK_INPUTS: [(u8, &str, u8, bool, u8); 3] = [
    (1, "bank", 0, true, 2),
    (3, "coop", 1, true, 4),
    (5, "", 0, false, 6),
];

#[test]
fn domain_link_hash_known_answers() {
    for (i, (domain, label, inbound, active, nonce)) in LINK_INPUTS.into_iter().enumerate() {
        let want = committed(&format!("domain_link_hash_{i}"));

        let mut genesis = Vec::new();
        put_bytes(&mut genesis, label.as_bytes());
        genesis.push(5);
        put_bytes(&mut genesis, &[7; 40]);
        genesis.extend_from_slice(&[8; 32]);
        put_bytes(&mut genesis, &[9; 24]);
        genesis.extend_from_slice(&1u32.to_be_bytes());
        put_bytes(&mut genesis, &[10; 16]);
        genesis.extend_from_slice(&1u32.to_be_bytes());
        genesis.extend_from_slice(&11u64.to_be_bytes());
        let peer_id = h("hw/domain/v1", &genesis);

        let mut b = Vec::new();
        b.extend_from_slice(&[domain; 32]);
        b.extend_from_slice(&peer_id);
        b.push(inbound);
        b.push(u8::from(active));
        b.extend_from_slice(&[nonce; 16]);
        assert_eq!(hexfmt::encode(&h("hw/domain-link/v1", &b)), want);

        let link = DomainLink {
            domain: DomainId([domain; 32]),
            peer_genesis: Genesis {
                domain_label: label.to_string(),
                ordering_alg: 5,
                ordering_pk: vec![7; 40],
                seal_classical_pk: [8; 32],
                seal_kem_pk: vec![9; 24],
                governance: vec![vec![10; 16]],
                threshold: 1,
                created_at: 11,
            },
            inbound: if inbound == 0 {
                Inbound::Any
            } else {
                Inbound::PqOnly
            },
            active,
            nonce: [nonce; 16],
            approvals: Vec::new(),
        };
        assert_eq!(hexfmt::encode(&domain_link_hash(&link)), want);
    }
}
