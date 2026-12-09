// SPDX-License-Identifier: Apache-2.0

use hw_contracts::iou::IouArgs;
use hw_contracts::swap::{ByArg, SwapArgs};
use hw_contracts::{Effects, Registry, interpret};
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

type Store = BTreeMap<ContractId, Contract>;

const A: u8 = 1;
const B: u8 = 2;
const ISSUER_A: u8 = 11;
const ISSUER_B: u8 = 12;
const EXPIRES: u64 = 100;
const SWAP: ContractId = ContractId([20; 32]);
const IOU_A: ContractId = ContractId([21; 32]);
const IOU_B: ContractId = ContractId([22; 32]);

fn p(n: u8) -> PartyId {
    PartyId([n; 32])
}

fn auth(ids: &[u8]) -> BTreeSet<PartyId> {
    ids.iter().map(|n| p(*n)).collect()
}

fn iou(id: ContractId, issuer: u8, owner: u8) -> Contract {
    Contract {
        id,
        template: "Iou".into(),
        args: IouArgs {
            issuer: p(issuer),
            owner: p(owner),
            amount: 10,
        }
        .to_bytes(),
        signatories: auth(&[issuer]),
        observers: auth(&[owner]),
        created_at: 1,
    }
}

fn swap_args() -> SwapArgs {
    SwapArgs {
        party_a: p(A),
        party_b: p(B),
        iou_a: IOU_A,
        iou_b: IOU_B,
        expires_at: EXPIRES,
    }
}

fn store() -> Store {
    let swap = Contract {
        id: SWAP,
        template: "Swap".into(),
        args: swap_args().to_bytes(),
        signatories: auth(&[A, B]),
        observers: BTreeSet::new(),
        created_at: 1,
    };
    BTreeMap::from([
        (SWAP, swap),
        (IOU_A, iou(IOU_A, ISSUER_A, A)),
        (IOU_B, iou(IOU_B, ISSUER_B, B)),
    ])
}

fn choose(choice: &str, by: u8) -> Command {
    Command::Exercise {
        contract_id: SWAP,
        choice: choice.into(),
        args: ByArg { by: p(by) }.to_bytes(),
    }
}

fn run(store: &Store, time: u64, cmd: &Command, authority: &[u8]) -> Result<Effects, Reject> {
    interpret(
        &Registry::builtin(),
        store,
        &TestHash,
        &SubmissionId([3; 16]),
        time,
        cmd,
        &auth(authority),
    )
}

fn settle(store: &Store, time: u64, by: u8) -> Result<Effects, Reject> {
    run(store, time, &choose("Settle", by), &[by])
}

#[test]
fn rule_10_swap_settle_by_must_be_a_party() {
    assert_eq!(
        settle(&store(), 10, 3).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
    assert_eq!(
        run(&store(), 10, &choose("Cancel", 3), &[3]).map(|_| ()),
        Err(Reject::ChoiceFailed)
    );
    // The named party's own authority is needed.
    assert_eq!(
        run(&store(), 10, &choose("Settle", A), &[B]).map(|_| ()),
        Err(Reject::Authorization)
    );
    for by in [A, B] {
        assert!(settle(&store(), 10, by).is_ok(), "{by}");
    }
}

#[test]
fn rule_10_swap_settle_requires_record_time_before_expiry() {
    for t in [EXPIRES, EXPIRES + 1] {
        assert_eq!(
            settle(&store(), t, A).map(|_| ()),
            Err(Reject::ChoiceFailed)
        );
    }
    assert!(settle(&store(), EXPIRES - 1, A).is_ok());
}

#[test]
fn rule_10_swap_settle_requires_both_legs_active_and_owned() {
    let broken: Vec<(&str, Store)> = vec![
        ("iou_a gone", {
            let mut s = store();
            s.remove(&IOU_A);
            s
        }),
        ("iou_b gone", {
            let mut s = store();
            s.remove(&IOU_B);
            s
        }),
        ("iou_a owned by another", {
            let mut s = store();
            s.insert(IOU_A, iou(IOU_A, ISSUER_A, 3));
            s
        }),
        ("iou_b owned by party_a", {
            let mut s = store();
            s.insert(IOU_B, iou(IOU_B, ISSUER_B, A));
            s
        }),
        ("iou_a is not an Iou", {
            let mut s = store();
            let mut other = s[&SWAP].clone();
            other.id = IOU_A;
            s.insert(IOU_A, other);
            s
        }),
    ];
    for (what, s) in broken {
        assert_eq!(
            settle(&s, 10, A).map(|_| ()),
            Err(Reject::ChoiceFailed),
            "{what}"
        );
    }
}

#[test]
fn swap_settle_transfers_both_legs_in_one_transaction() {
    let fx = settle(&store(), 10, B).unwrap();
    let archived: BTreeSet<ContractId> = fx.archived.iter().copied().collect();
    assert_eq!(archived, BTreeSet::from([SWAP, IOU_A, IOU_B]));
    let owners: BTreeSet<(PartyId, PartyId)> = fx
        .created
        .iter()
        .map(|c| {
            assert_eq!(c.template, "Iou");
            let a: IouArgs = hw_contracts::iou::decode_args(&c.args).unwrap();
            (a.issuer, a.owner)
        })
        .collect();
    assert_eq!(
        owners,
        BTreeSet::from([(p(ISSUER_A), p(B)), (p(ISSUER_B), p(A))])
    );
}

#[test]
fn swap_create_needs_both_parties() {
    let create = Command::Create {
        template: "Swap".into(),
        args: swap_args().to_bytes(),
    };
    let empty = Store::new();
    for one in [A, B] {
        assert_eq!(
            run(&empty, 10, &create, &[one]).map(|_| ()),
            Err(Reject::Authorization)
        );
    }
    let fx = run(&empty, 10, &create, &[A, B]).unwrap();
    assert_eq!(fx.created[0].signatories, auth(&[A, B]));
    assert!(fx.created[0].observers.is_empty());
}

#[test]
fn swap_cancel_archives_and_moves_nothing() {
    // After the expiry too: cancelling has no deadline.
    let fx = run(&store(), EXPIRES + 5, &choose("Cancel", A), &[A]).unwrap();
    assert_eq!(fx.archived, vec![SWAP]);
    assert!(fx.created.is_empty());
}

#[test]
fn a_swap_has_no_observer_and_no_amount_and_refuses_other_bytes() {
    let registry = Registry::builtin();
    let swap = registry.get("Swap").unwrap();
    let args = swap_args().to_bytes();
    assert_eq!(swap.check_create(&args), Ok(()));
    assert_eq!(swap.observers(&args), Ok(BTreeSet::new()));
    assert_eq!(swap.amount(&args), Ok(None));
    let junk = b"not a swap".as_slice();
    assert!(swap.check_create(junk).is_err());
    assert!(swap.observers(junk).is_err());
    assert!(swap.amount(junk).is_err());
}
