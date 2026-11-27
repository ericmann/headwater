// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_contracts::{Registry, command_scope, interpret};
use hw_types::contract::Contract;
use hw_types::hash::HashFn;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::Command;
use hw_types::reject::Reject;
use std::collections::{BTreeMap, BTreeSet};

struct TestHash;

impl HashFn for TestHash {
    fn h(&self, tag: &str, data: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        for (i, b) in tag.bytes().chain(data.iter().copied()).enumerate() {
            out[i % 32] = out[i % 32]
                .wrapping_mul(31)
                .wrapping_add(b)
                .wrapping_add(i as u8);
        }
        out
    }
}

fn p(n: u8) -> PartyId {
    PartyId([n; 32])
}

fn auth(ids: &[u8]) -> BTreeSet<PartyId> {
    ids.iter().map(|n| p(*n)).collect()
}

fn iou(issuer: u8, owner: u8, amount: u64) -> Vec<u8> {
    IouArgs {
        issuer: p(issuer),
        owner: p(owner),
        amount,
    }
    .to_bytes()
}

fn create(args: Vec<u8>) -> Command {
    Command::Create {
        template: "Iou".into(),
        args,
    }
}

type Store = BTreeMap<ContractId, Contract>;

fn run(
    store: &Store,
    sid: u8,
    cmd: &Command,
    authority: &[u8],
) -> Result<hw_contracts::Effects, Reject> {
    interpret(
        &Registry::builtin(),
        store,
        &TestHash,
        &SubmissionId([sid; 16]),
        10,
        cmd,
        &auth(authority),
    )
}

/// Store with `Iou { issuer 1, owner 2, 100 }`, created by the issuer.
fn store_with_iou() -> (Store, ContractId) {
    let fx = run(&Store::new(), 1, &create(iou(1, 2, 100)), &[1]).unwrap();
    let c = fx.created[0].clone();
    let id = c.id;
    (BTreeMap::from([(id, c)]), id)
}

fn transfer(id: ContractId, to: u8) -> Command {
    Command::Exercise {
        contract_id: id,
        choice: "Transfer".into(),
        args: TransferArgs { new_owner: p(to) }.to_bytes(),
    }
}

#[test]
fn issuer_creates_iou() {
    let (store, id) = store_with_iou();
    let c = &store[&id];
    assert_eq!(c.template, "Iou");
    assert_eq!(c.signatories, auth(&[1]));
    assert_eq!(c.observers, auth(&[2]));
}

#[test]
fn non_issuer_cannot_create() {
    assert_eq!(
        run(&Store::new(), 1, &create(iou(1, 2, 100)), &[2]).map(|_| ()),
        Err(Reject::Authorization)
    );
}

#[test]
fn owner_transfers_and_new_iou_keeps_issuer_as_signatory() {
    let (store, id) = store_with_iou();
    // Only the owner (2) authorizes; the issuer (1) signs nothing in this transaction.
    let fx = run(&store, 2, &transfer(id, 3), &[2]).unwrap();
    assert_eq!(fx.created.len(), 1);
    let new = &fx.created[0];
    assert_eq!(new.signatories, auth(&[1]));
    assert_eq!(new.observers, auth(&[3]));
    assert_eq!(new.args, iou(1, 3, 100));
}

#[test]
fn non_owner_cannot_transfer() {
    let (store, id) = store_with_iou();
    assert_eq!(
        run(&store, 2, &transfer(id, 3), &[3]).map(|_| ()),
        Err(Reject::Authorization)
    );
    assert_eq!(
        run(&store, 2, &transfer(id, 3), &[1]).map(|_| ()),
        Err(Reject::Authorization)
    );
}

#[test]
fn transfer_archives_the_old_contract() {
    let (store, id) = store_with_iou();
    let fx = run(&store, 2, &transfer(id, 3), &[2]).unwrap();
    assert_eq!(fx.archived, vec![id]);
    assert_ne!(fx.created[0].id, id);
}

#[test]
fn redeem_archives_and_creates_nothing() {
    let (store, id) = store_with_iou();
    let cmd = Command::Exercise {
        contract_id: id,
        choice: "Redeem".into(),
        args: vec![],
    };
    let fx = run(&store, 2, &cmd, &[2]).unwrap();
    assert_eq!(fx.archived, vec![id]);
    assert!(fx.created.is_empty());
}

#[test]
fn transfer_with_undecodable_args_is_bad_args() {
    let (store, id) = store_with_iou();
    for args in [vec![], vec![1; 31], vec![1; 33]] {
        let cmd = Command::Exercise {
            contract_id: id,
            choice: "Transfer".into(),
            args,
        };
        assert_eq!(run(&store, 2, &cmd, &[2]).map(|_| ()), Err(Reject::BadArgs));
    }
    assert_eq!(
        run(&Store::new(), 1, &create(vec![0; 10]), &[1]).map(|_| ()),
        Err(Reject::BadArgs)
    );
}

#[test]
fn iou_amount_is_declared() {
    let r = Registry::builtin();
    let (store, id) = store_with_iou();
    assert_eq!(
        command_scope(&r, &store, &create(iou(1, 2, 42))),
        Ok(("Iou".to_string(), Some(42)))
    );
    assert_eq!(
        command_scope(&r, &store, &transfer(id, 3)),
        Ok(("Iou".to_string(), Some(100)))
    );
}

#[test]
fn builtin_registry_contains_iou() {
    let r = Registry::builtin();
    assert!(r.get("Iou").is_some());
    assert!(r.names().contains(&"Iou"));
}
