// SPDX-License-Identifier: Apache-2.0

//! S6: authority follows the contract (`docs/scenarios.md`).

use super::env::{DemoEnv, Who, entries};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology, iou_create, new_party, submit_and_read};
use crate::client::CommandRequest;
use hw_contracts::iou::TransferArgs;
use hw_participant::LaneRequest;
use hw_types::canon::to_bytes;
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, PartyId};
use hw_types::records::{Command, DelegationKind, Envelope};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

pub const ID: &str = "S6";
pub const TITLE: &str = "authority follows the contract";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S6, in order.
pub const ASSERTIONS: &[&str] = &["S6-E1", "S6-E2", "S6-E3"];

/// scenarios.md S6: `Iou { issuer: A, owner: B, amount: 100 }`.
const IOU_AMOUNT: u64 = 100;
/// scenarios.md S6: the amount B tries to create directly.
const GREEDY_AMOUNT: u64 = 1_000_000;

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        topology: Topology::Single,
        run: Run::Single(run),
    }
}

fn name(p: &PartyId, known: &[(&'static str, PartyId)]) -> &'static str {
    known
        .iter()
        .find(|(_, q)| q == p)
        .map_or("unknown", |(n, _)| n)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let a = new_party(env, Who::A, "A")?;
    let b = new_party(env, Who::B, "B")?;
    let c = new_party(env, Who::C, "C")?;
    for (who, p) in [(Who::A, a), (Who::B, b), (Who::C, c)] {
        env.participant(who)
            .create_lanes(
                p,
                &LaneRequest {
                    count: 1,
                    ..LaneRequest::default()
                },
            )
            .map_err(|e| e.to_string())?;
    }
    env.settle();
    let known = [("A", a), ("B", b), ("C", c)];
    for (label, p) in &known {
        t.measured_id(
            &format!("party_{}", label.to_lowercase()),
            IdKind::Party,
            &p.0,
        );
    }

    // Setup: Iou { A, B, 100 }, created by A.
    let created = submit_and_read(
        env,
        Who::A,
        &CommandRequest::new(a, iou_create(a, b, IOU_AMOUNT)),
        t,
        "Iou.Create issuer=A owner=B",
    )?;
    t.expect_outcome(&created.outcome(), &Outcome::Accepted, "A creates the Iou");
    let original: ContractId = env
        .participant(Who::B)
        .contracts(Some("Iou"), Some(b))
        .map_err(|e| e.to_string())?
        .first()
        .ok_or("the Iou is not in B's contract list")?
        .id;
    t.measured_id("original_contract", IdKind::Contract, &original.0);

    let transfer = |to: PartyId| Command::Exercise {
        contract_id: original,
        choice: "Transfer".into(),
        args: TransferArgs { new_owner: to }.to_bytes(),
    };

    // C tries Transfer.
    let by_c = submit_and_read(
        env,
        Who::C,
        &CommandRequest::new(c, transfer(c)),
        t,
        "Iou.Transfer new_owner=C authorizing=C",
    )?;
    t.assert_outcome(
        "S6-E1",
        &by_c.outcome(),
        &Outcome::Rejected(Reject::Authorization),
        "C cannot transfer an Iou it does not own",
    );

    // B tries to create an Iou with A as issuer directly.
    let greedy = submit_and_read(
        env,
        Who::B,
        &CommandRequest::new(b, iou_create(a, b, GREEDY_AMOUNT)),
        t,
        "Iou.Create issuer=A owner=B authorizing=B",
    )?;
    t.assert_outcome(
        "S6-E1",
        &greedy.outcome(),
        &Outcome::Rejected(Reject::Authorization),
        "B cannot create an Iou issued by A",
    );

    // B transfers to C.
    let moved = submit_and_read(
        env,
        Who::B,
        &CommandRequest::new(b, transfer(c)),
        t,
        "Iou.Transfer new_owner=C authorizing=B",
    )?;
    t.assert_outcome(
        "S6-E1",
        &moved.outcome(),
        &Outcome::Accepted,
        "B transfers the Iou to C",
    );
    let authorizing: Vec<&str> = match &moved.entry.envelope {
        Envelope::Submission(s) => s
            .authorizations
            .iter()
            .map(|x| name(&x.party, &known))
            .collect(),
        _ => Vec::new(),
    };
    t.measured_text("authorizing_parties", &authorizing.join(","));

    // The new Iou has signatory A although A signed nothing in that transaction.
    let after = env
        .participant(Who::C)
        .contracts(Some("Iou"), Some(c))
        .map_err(|e| e.to_string())?;
    let new = after.first().ok_or("C holds no Iou after the transfer")?;
    let signatories: Vec<&str> = new.signatories.iter().map(|p| name(p, &known)).collect();
    t.measured_text("new_contract_signatories", &signatories.join(","));
    t.assert_that(
        "S6-E2",
        new.signatories == vec![a],
        "the new Iou has signatory A",
    );
    t.assert_that(
        "S6-E2",
        !authorizing.contains(&"A"),
        "A signed nothing in the transaction that created it",
    );

    // No contract contains any key, commitment or delegation id.
    let mut patterns: Vec<Vec<u8>> = Vec::new();
    for l in entries(env) {
        match &l.entry.envelope {
            Envelope::PartyRegistration(r) => patterns.push(r.root_pk.clone()),
            Envelope::Delegation(d) => {
                if let DelegationKind::Chain { c1, .. } = &d.kind {
                    patterns.push(c1.to_vec());
                }
                patterns.push(hw_ledger::hashes::delegation_id(d).0.to_vec());
            }
            Envelope::Submission(s) => {
                for x in &s.authorizations {
                    patterns.push(x.pk.clone());
                    patterns.push(x.c_next.to_vec());
                }
            }
            _ => {}
        }
    }
    let all = env
        .participant(Who::A)
        .contracts(None, None)
        .map_err(|e| e.to_string())?;
    t.measured_count("contracts_scanned", all.len() as u64);
    t.measured_count("patterns_scanned", patterns.len() as u64);
    let mut leaks = 0usize;
    for v in &all {
        let contract = Contract {
            id: v.id,
            template: v.template.clone(),
            args: v.args.clone(),
            signatories: v.signatories.iter().copied().collect::<BTreeSet<_>>(),
            observers: v.observers.iter().copied().collect::<BTreeSet<_>>(),
            created_at: v.created_at,
        };
        let bytes = to_bytes(&contract);
        leaks += patterns.iter().filter(|p| contains(&bytes, p)).count();
    }
    t.measured_count("leaks_found", leaks as u64);
    t.assert_that(
        "S6-E3",
        leaks == 0,
        "no contract contains a root key, a commitment, a revealed key or a delegation id",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
