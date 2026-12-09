// SPDX-License-Identifier: Apache-2.0

use hw_contracts::{Choice, Ctx, Registry, Template, command_scope, interpret};
use hw_types::contract::Contract;
use hw_types::hash::HashFn;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::Command;
use hw_types::reject::Reject;
use hw_types::tags;
use std::collections::{BTreeMap, BTreeSet};

/// A deterministic stand-in for the protocol hash; the crate may not depend on hw-crypto.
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

/// `Asset { owner, co, amount }`: signatory owner, observer co.
fn asset_args(owner: u8, co: u8, amount: u64) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&[owner; 32]);
    v.extend_from_slice(&[co; 32]);
    v.extend_from_slice(&amount.to_be_bytes());
    v
}

fn party_at(args: &[u8], at: usize) -> Result<PartyId, Reject> {
    let s = args.get(at..at + 32).ok_or(Reject::BadArgs)?;
    let mut a = [0u8; 32];
    a.copy_from_slice(s);
    Ok(PartyId(a))
}

struct Asset;
struct Give;
struct Look;
struct Twice;
struct Spawn;
struct SelfExercise;
struct CreateThenFail;
struct CreateThenMissing;
struct BothControl;
struct NoOne;

static ASSET: Asset = Asset;

impl Template for Asset {
    fn name(&self) -> &'static str {
        "Asset"
    }
    fn signatories(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok([party_at(args, 0)?].into())
    }
    fn observers(&self, args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok([party_at(args, 32)?].into())
    }
    fn amount(&self, args: &[u8]) -> Result<Option<u64>, Reject> {
        let s = args.get(64..72).ok_or(Reject::BadArgs)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(s);
        Ok(Some(u64::from_be_bytes(a)))
    }
    fn reassigners(&self, _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok(BTreeSet::new())
    }

    fn check_create(&self, args: &[u8]) -> Result<(), Reject> {
        if args.len() == 72 {
            Ok(())
        } else {
            Err(Reject::BadArgs)
        }
    }
    fn choice(&self, name: &str) -> Option<&dyn Choice> {
        match name {
            "Give" => Some(&Give),
            "Look" => Some(&Look),
            "Twice" => Some(&Twice),
            "Spawn" => Some(&Spawn),
            "SelfExercise" => Some(&SelfExercise),
            "CreateThenFail" => Some(&CreateThenFail),
            "CreateThenMissing" => Some(&CreateThenMissing),
            "BothControl" => Some(&BothControl),
            "NoOne" => Some(&NoOne),
            _ => None,
        }
    }
}

fn co_of(args: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
    Ok([party_at(args, 32)?].into())
}

impl Choice for Give {
    fn consuming(&self) -> bool {
        true
    }
    fn controllers(&self, c: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        co_of(c)
    }
    fn body(&self, ctx: &mut Ctx<'_>, contract: &Contract, _: &[u8]) -> Result<(), Reject> {
        // Recreate the asset for the same owner (the owner is a signatory, so in authority).
        ctx.create("Asset", &contract.args).map(|_| ())
    }
}

impl Choice for Look {
    fn consuming(&self) -> bool {
        false
    }
    fn controllers(&self, c: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        co_of(c)
    }
    fn body(&self, _: &mut Ctx<'_>, _: &Contract, _: &[u8]) -> Result<(), Reject> {
        Ok(())
    }
}

impl Choice for Twice {
    fn consuming(&self) -> bool {
        false
    }
    fn controllers(&self, c: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        co_of(c)
    }
    fn body(&self, ctx: &mut Ctx<'_>, contract: &Contract, _: &[u8]) -> Result<(), Reject> {
        ctx.create("Asset", &contract.args)?;
        ctx.create("Asset", &contract.args).map(|_| ())
    }
}

impl Choice for Spawn {
    fn consuming(&self) -> bool {
        false
    }
    fn controllers(&self, c: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        co_of(c)
    }
    fn body(
        &self,
        ctx: &mut Ctx<'_>,
        contract: &Contract,
        choice_args: &[u8],
    ) -> Result<(), Reject> {
        let who = party_at(choice_args, 0)?;
        let co = party_at(&contract.args, 32)?;
        let mut args = Vec::new();
        args.extend_from_slice(&who.0);
        args.extend_from_slice(&co.0);
        args.extend_from_slice(&0u64.to_be_bytes());
        ctx.create("Asset", &args).map(|_| ())
    }
}

impl Choice for SelfExercise {
    fn consuming(&self) -> bool {
        true
    }
    fn controllers(&self, c: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        co_of(c)
    }
    fn body(&self, ctx: &mut Ctx<'_>, contract: &Contract, _: &[u8]) -> Result<(), Reject> {
        ctx.exercise(&contract.id, "Look", &[])
    }
}

impl Choice for CreateThenFail {
    fn consuming(&self) -> bool {
        true
    }
    fn controllers(&self, c: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        co_of(c)
    }
    fn body(&self, ctx: &mut Ctx<'_>, contract: &Contract, _: &[u8]) -> Result<(), Reject> {
        ctx.create("Asset", &contract.args)?;
        Err(Reject::ChoiceFailed)
    }
}

impl Choice for CreateThenMissing {
    fn consuming(&self) -> bool {
        true
    }
    fn controllers(&self, c: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        co_of(c)
    }
    fn body(&self, ctx: &mut Ctx<'_>, contract: &Contract, _: &[u8]) -> Result<(), Reject> {
        ctx.create("Asset", &contract.args)?;
        ctx.exercise(&ContractId([0xEE; 32]), "Look", &[])
    }
}

impl Choice for BothControl {
    fn consuming(&self) -> bool {
        false
    }
    fn controllers(&self, c: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok([party_at(c, 0)?, party_at(c, 32)?].into())
    }
    fn body(&self, _: &mut Ctx<'_>, _: &Contract, _: &[u8]) -> Result<(), Reject> {
        Ok(())
    }
}

impl Choice for NoOne {
    fn consuming(&self) -> bool {
        false
    }
    fn controllers(&self, _: &[u8], _: &[u8]) -> Result<BTreeSet<PartyId>, Reject> {
        Ok(BTreeSet::new())
    }
    fn body(&self, _: &mut Ctx<'_>, _: &Contract, _: &[u8]) -> Result<(), Reject> {
        Ok(())
    }
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(&ASSET);
    r
}

fn auth(ids: &[u8]) -> BTreeSet<PartyId> {
    ids.iter().map(|n| p(*n)).collect()
}

fn create(args: Vec<u8>) -> Command {
    Command::Create {
        template: "Asset".into(),
        args,
    }
}

fn run(
    store: &BTreeMap<ContractId, Contract>,
    sid: u8,
    cmd: &Command,
    authority: &[u8],
) -> Result<hw_contracts::Effects, Reject> {
    interpret(
        &registry(),
        store,
        &TestHash,
        &SubmissionId([sid; 16]),
        77,
        cmd,
        &auth(authority),
    )
}

/// A store holding one `Asset { owner 1, co 2, 5 }`.
fn store_with_asset() -> (BTreeMap<ContractId, Contract>, ContractId) {
    let fx = run(&BTreeMap::new(), 1, &create(asset_args(1, 2, 5)), &[1]).unwrap();
    let c = fx.created[0].clone();
    let id = c.id;
    let mut store = BTreeMap::new();
    store.insert(id, c);
    (store, id)
}

fn exercise(id: ContractId, choice: &str, args: Vec<u8>) -> Command {
    Command::Exercise {
        contract_id: id,
        choice: choice.into(),
        args,
    }
}

#[test]
fn create_requires_every_signatory_in_authority() {
    let ok = run(&BTreeMap::new(), 1, &create(asset_args(1, 2, 5)), &[1]).unwrap();
    assert_eq!(ok.created.len(), 1);
    assert!(ok.created[0].signatories.contains(&p(1)));
    assert!(ok.created[0].observers.contains(&p(2)));
    assert_eq!(ok.created[0].created_at, 77);
    // The observer alone is not enough.
    assert_eq!(
        run(&BTreeMap::new(), 1, &create(asset_args(1, 2, 5)), &[2]),
        Err(Reject::Authorization)
    );
}

#[test]
fn create_assigns_ids_by_submission_and_index() {
    let a = run(&BTreeMap::new(), 1, &create(asset_args(1, 2, 5)), &[1]).unwrap();
    let again = run(&BTreeMap::new(), 1, &create(asset_args(1, 2, 5)), &[1]).unwrap();
    let other = run(&BTreeMap::new(), 2, &create(asset_args(1, 2, 5)), &[1]).unwrap();
    assert_eq!(a.created[0].id, again.created[0].id);
    assert_ne!(a.created[0].id, other.created[0].id);
    let mut pre = Vec::new();
    pre.extend_from_slice(&[1u8; 16]);
    pre.extend_from_slice(&0u32.to_be_bytes());
    assert_eq!(a.created[0].id.0, TestHash.h(tags::CONTRACT_ID, &pre));

    // Two creates in one transaction get indexes 0 and 1.
    let (store, id) = store_with_asset();
    let fx = run(&store, 3, &exercise(id, "Twice", vec![]), &[2]).unwrap();
    assert_eq!(fx.created.len(), 2);
    for (i, c) in fx.created.iter().enumerate() {
        let mut pre = vec![3u8; 16];
        pre.extend_from_slice(&(i as u32).to_be_bytes());
        assert_eq!(c.id.0, TestHash.h(tags::CONTRACT_ID, &pre));
    }
}

#[test]
fn unknown_template_rejected() {
    let cmd = Command::Create {
        template: "Nope".into(),
        args: vec![],
    };
    assert_eq!(
        run(&BTreeMap::new(), 1, &cmd, &[1]),
        Err(Reject::UnknownTemplate)
    );
}

#[test]
fn bad_args_rejected() {
    assert_eq!(
        run(&BTreeMap::new(), 1, &create(vec![1, 2, 3]), &[1]),
        Err(Reject::BadArgs)
    );
    let (store, id) = store_with_asset();
    assert_eq!(
        run(&store, 2, &exercise(id, "Spawn", vec![9]), &[2]),
        Err(Reject::BadArgs)
    );
}

#[test]
fn exercise_requires_active_contract() {
    let (store, _) = store_with_asset();
    assert_eq!(
        run(
            &store,
            2,
            &exercise(ContractId([9; 32]), "Look", vec![]),
            &[2]
        ),
        Err(Reject::ContractNotActive)
    );
}

#[test]
fn unknown_choice_rejected() {
    let (store, id) = store_with_asset();
    assert_eq!(
        run(&store, 2, &exercise(id, "Dance", vec![]), &[2]),
        Err(Reject::UnknownChoice)
    );
}

#[test]
fn exercise_requires_all_controllers() {
    let (store, id) = store_with_asset();
    assert_eq!(
        run(&store, 2, &exercise(id, "BothControl", vec![]), &[2]),
        Err(Reject::Authorization)
    );
    assert_eq!(
        run(&store, 2, &exercise(id, "BothControl", vec![]), &[1]),
        Err(Reject::Authorization)
    );
    assert!(run(&store, 2, &exercise(id, "BothControl", vec![]), &[1, 2]).is_ok());
}

#[test]
fn empty_controller_set_is_authorization_failure() {
    let (store, id) = store_with_asset();
    assert_eq!(
        run(&store, 2, &exercise(id, "NoOne", vec![]), &[1, 2]),
        Err(Reject::Authorization)
    );
}

#[test]
fn body_runs_with_signatories_plus_controllers() {
    let (store, id) = store_with_asset();
    // The exerciser holds authority {2}; the body acts as {1 (signatory), 2 (controller)}.
    let for_owner = run(&store, 2, &exercise(id, "Spawn", [1u8; 32].to_vec()), &[2]).unwrap();
    assert_eq!(for_owner.created[0].signatories, auth(&[1]));
    let for_controller = run(&store, 2, &exercise(id, "Spawn", [2u8; 32].to_vec()), &[2]).unwrap();
    assert_eq!(for_controller.created[0].signatories, auth(&[2]));
    // A party outside the set cannot be made a signatory.
    assert_eq!(
        run(&store, 2, &exercise(id, "Spawn", [3u8; 32].to_vec()), &[2]),
        Err(Reject::Authorization)
    );
    // Authority held by the caller beyond the controller does not leak into the body.
    assert_eq!(
        run(
            &store,
            2,
            &exercise(id, "Spawn", [3u8; 32].to_vec()),
            &[2, 3]
        ),
        Err(Reject::Authorization)
    );
}

#[test]
fn consuming_choice_archives_before_body() {
    let (store, id) = store_with_asset();
    assert_eq!(
        run(&store, 2, &exercise(id, "SelfExercise", vec![]), &[2]),
        Err(Reject::ContractNotActive)
    );
    let fx = run(&store, 2, &exercise(id, "Give", vec![]), &[2]).unwrap();
    assert_eq!(fx.archived, vec![id]);
    assert_eq!(fx.created.len(), 1);
}

#[test]
fn nested_failure_discards_every_create_and_archive() {
    let (store, id) = store_with_asset();
    let before = store.clone();
    assert_eq!(
        run(&store, 2, &exercise(id, "CreateThenFail", vec![]), &[2]),
        Err(Reject::ChoiceFailed)
    );
    assert_eq!(
        run(&store, 2, &exercise(id, "CreateThenMissing", vec![]), &[2]),
        Err(Reject::ContractNotActive)
    );
    assert_eq!(store, before);
    assert!(run(&store, 3, &exercise(id, "Look", vec![]), &[2]).is_ok());
}

#[test]
fn nonconsuming_choice_leaves_contract_active() {
    let (store, id) = store_with_asset();
    let fx = run(&store, 2, &exercise(id, "Look", vec![]), &[2]).unwrap();
    assert!(fx.archived.is_empty());
    assert!(fx.created.is_empty());
}

#[test]
fn command_scope_reports_template_and_amount() {
    let r = registry();
    let (store, id) = store_with_asset();
    assert_eq!(
        command_scope(&r, &store, &create(asset_args(1, 2, 9))),
        Ok(("Asset".to_string(), Some(9)))
    );
    assert_eq!(
        command_scope(&r, &store, &exercise(id, "Look", vec![])),
        Ok(("Asset".to_string(), Some(5)))
    );
    assert_eq!(
        command_scope(&r, &store, &exercise(ContractId([9; 32]), "Look", vec![])),
        Err(Reject::ContractNotActive)
    );
}
