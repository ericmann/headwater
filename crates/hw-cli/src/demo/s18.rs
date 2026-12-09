// SPDX-License-Identifier: Apache-2.0

//! S18: a credit-union member settles with a bank customer (`docs/scenarios.md`).
//! Their tributary domains have no link: each side brings its `Iou` to the shared
//! domain, where one `Swap` moves both legs or neither.

use super::env::{Located, Who};
use super::net_env::{
    Domain, NetEnv, active, establish_links, id_of, issue, lane, last_entry, on, register,
    submit_and_read,
};
use super::transcript::Transcript;
use super::{Run, Scenario, Topology};
use crate::client::CommandRequest;
use crate::commands::transfer_request;
use hw_contracts::iou::IouArgs;
use hw_contracts::swap::{ByArg, SwapArgs};
use hw_ledger::build::unassign_command;
use hw_ledger::hashes::contract_id;
use hw_participant::LaneKind;
use hw_types::canon::from_bytes;
use hw_types::contract::Contract;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeMap;

pub const ID: &str = "S18";
pub const TITLE: &str = "a credit-union member settles with a bank customer";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S18, in order.
pub const ASSERTIONS: &[&str] = &["S18-E1", "S18-E2", "S18-E3", "S18-E4", "S18-E5", "S18-E6"];

/// scenarios.md S18: each `Iou` is for 100.
const AMOUNT: u64 = 100;
const MICROS_PER_MS: u64 = 1_000;
/// How far ahead the swaps expire: never within the scenario.
const SWAP_EXPIRY_MS: u64 = 3_600_000;
/// The ids of the two submissions that create a `Swap`.
const FIRST_SWAP: SubmissionId = SubmissionId([18; 16]);
const SECOND_SWAP: SubmissionId = SubmissionId([81; 16]);
/// The outcome the ledger gives an accepted record.
const ACCEPTED: Outcome = Outcome::Accepted;

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        topology: Topology::Network,
        run: Run::Network(run),
    }
}

struct Parties {
    cu: PartyId,
    m: PartyId,
    bk: PartyId,
    k: PartyId,
}

impl Parties {
    fn name(&self, p: &PartyId) -> &'static str {
        [
            (self.cu, "CU"),
            (self.m, "M"),
            (self.bk, "BK"),
            (self.k, "K"),
        ]
        .iter()
        .find(|(id, _)| id == p)
        .map_or("?", |(_, n)| n)
    }
}

fn iou_args(c: &Contract) -> Option<IouArgs> {
    (c.template == "Iou")
        .then(|| from_bytes::<IouArgs>(&c.args, u32::MAX).ok())
        .flatten()
}

/// Each domain read from a participant that follows it.
const VIEWS: [(Who, Domain); 3] = [
    (Who::A, Domain::Coop),
    (Who::B, Domain::Bank),
    (Who::C, Domain::Main),
];

/// The active `Iou` amounts per issuer, summed over the three domains.
fn supply(env: &mut dyn NetEnv) -> Result<BTreeMap<PartyId, u64>, String> {
    let mut total = BTreeMap::new();
    for (who, domain) in VIEWS {
        for c in active(env, who, domain)? {
            if let Some(a) = iou_args(&c) {
                *total.entry(a.issuer).or_insert(0) += a.amount;
            }
        }
    }
    Ok(total)
}

/// One line per domain: its active contracts, by name.
fn table(env: &mut dyn NetEnv, p: &Parties, t: &mut Transcript) -> Result<(), String> {
    for (who, domain) in VIEWS {
        let mut rows: Vec<String> = active(env, who, domain)?
            .iter()
            .map(|c| match iou_args(c) {
                Some(a) => format!(
                    "Iou issuer={} owner={} amount={}",
                    p.name(&a.issuer),
                    p.name(&a.owner),
                    a.amount
                ),
                None => c.template.clone(),
            })
            .collect();
        rows.sort();
        if rows.is_empty() {
            rows.push("none".into());
        }
        t.measured_text(&format!("on_{}", domain.label()), &rows.join("; "));
    }
    Ok(())
}

/// The assign of `contract` that `domain` ordered.
fn assign_entry(env: &mut dyn NetEnv, domain: Domain, contract: ContractId) -> Option<Located> {
    last_entry(env, domain, |e| {
        matches!(e, Envelope::Submission(s)
            if matches!(&s.command, Command::Assign { contract: c, .. } if c.id == contract))
    })
}

/// Move `contract` with the orchestrator and print what each end produced.
fn move_to(
    env: &mut dyn NetEnv,
    who: Who,
    party: PartyId,
    contract: ContractId,
    ends: (Domain, Domain),
    t: &mut Transcript,
    what: &str,
) -> Result<Located, String> {
    let (from, to) = ends;
    on(env, who, from)?
        .reassign(contract, from.label(), to.label(), party)
        .map_err(|e| e.to_string())?;
    env.settle();
    let arrived = assign_entry(env, to, contract).ok_or("no assign reached the target")?;
    t.event(arrived.entry.record_time, what);
    t.outcome(
        arrived.entry.record_time,
        &arrived.outcome(),
        arrived.height,
    );
    Ok(arrived)
}

/// One submission on `main`, authorized by M and K, creating a `Swap` of their legs.
fn swap(
    env: &mut dyn NetEnv,
    p: &Parties,
    legs: (ContractId, ContractId),
    sid: SubmissionId,
    t: &mut Transcript,
) -> Result<(Outcome, ContractId), String> {
    let expires_at = env.now_micros(Domain::Main) + SWAP_EXPIRY_MS * MICROS_PER_MS;
    let deadline =
        env.now_micros(Domain::Main) + env.config().submit.max_sequencing_ms * MICROS_PER_MS;
    let create = Command::Create {
        template: "Swap".into(),
        args: SwapArgs {
            party_a: p.m,
            party_b: p.k,
            iou_a: legs.0,
            iou_b: legs.1,
            expires_at,
        }
        .to_bytes(),
    };
    let theirs = on(env, Who::B, Domain::Main)?
        .authorize(p.k, sid, deadline, &create)
        .map_err(|e| e.to_string())?;
    let request = CommandRequest {
        party: p.m,
        command: create,
        co: vec![theirs],
        fixed: Some((sid, deadline)),
        lane: None,
    };
    let created = submit_and_read(
        env,
        Who::A,
        Domain::Main,
        &request,
        t,
        "Swap.Create on main, authorized by M and K",
    )?;
    Ok((created.outcome(), contract_id(&sid, 0)))
}

/// K exercises `Settle`.
fn settle_swap(
    env: &mut dyn NetEnv,
    p: &Parties,
    swap: ContractId,
    t: &mut Transcript,
) -> Result<Located, String> {
    let command = Command::Exercise {
        contract_id: swap,
        choice: "Settle".into(),
        args: ByArg { by: p.k }.to_bytes(),
    };
    submit_and_read(
        env,
        Who::B,
        Domain::Main,
        &CommandRequest::new(p.k, command),
        t,
        "Swap.Settle by K on main",
    )
}

fn owner_of(contracts: &[Contract], id: ContractId) -> Option<PartyId> {
    contracts
        .iter()
        .find(|c| c.id == id)
        .and_then(iou_args)
        .map(|a| a.owner)
}

fn try_run(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
    establish_links(env)?;
    let p = Parties {
        cu: register(env, Who::A, "CU", Domain::Coop, &[Domain::Main])?,
        m: register(env, Who::A, "M", Domain::Coop, &[Domain::Main])?,
        bk: register(env, Who::B, "BK", Domain::Bank, &[Domain::Main])?,
        k: register(env, Who::B, "K", Domain::Bank, &[Domain::Main])?,
    };
    for (who, party, home) in [
        (Who::A, p.cu, Domain::Coop),
        (Who::A, p.m, Domain::Coop),
        (Who::B, p.bk, Domain::Bank),
        (Who::B, p.k, Domain::Bank),
    ] {
        lane(env, who, party, home, LaneKind::Chain)?;
        lane(env, who, party, Domain::Main, LaneKind::Chain)?;
    }
    let ours = issue(
        env,
        Who::A,
        Domain::Coop,
        (p.cu, p.m, AMOUNT),
        t,
        "Iou.Create by CU for M on coop",
    )?;
    let theirs = issue(
        env,
        Who::B,
        Domain::Bank,
        (p.bk, p.k, AMOUNT),
        t,
        "Iou.Create by BK for K on bank",
    )?;
    let at_setup = supply(env)?;

    let bank = id_of(env, Domain::Bank);
    let direct = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &CommandRequest::new(p.m, unassign_command(&ours, bank)),
        t,
        "Unassign by M on coop, toward bank",
    )?;
    t.assert_outcome(
        "S18-E1",
        &direct.outcome(),
        &Outcome::Rejected(Reject::UnknownDomain),
        "there is no link between the tributary domains",
    );

    let m_arrives = move_to(
        env,
        Who::A,
        p.m,
        ours.id,
        (Domain::Coop, Domain::Main),
        t,
        "M moves its Iou from coop to main",
    )?;
    let k_arrives = move_to(
        env,
        Who::B,
        p.k,
        theirs.id,
        (Domain::Bank, Domain::Main),
        t,
        "K moves its Iou from bank to main",
    )?;
    t.assert_that(
        "S18-E2",
        m_arrives.outcome() == ACCEPTED && k_arrives.outcome() == ACCEPTED,
        "both reassignments to main are accepted",
    );

    let (created, deal) = swap(env, &p, (ours.id, theirs.id), FIRST_SWAP, t)?;
    let settled = settle_swap(env, &p, deal, t)?;
    let after = active(env, Who::C, Domain::Main)?;
    let sid = match &settled.entry.envelope {
        Envelope::Submission(s) => s.submission_id,
        _ => return Err("not a submission".into()),
    };
    // The two new contracts are the first two this one submission created.
    let (to_k, to_m) = (contract_id(&sid, 0), contract_id(&sid, 1));
    let crossed = owner_of(&after, to_k) == Some(p.k)
        && owner_of(&after, to_m) == Some(p.m)
        && after
            .iter()
            .filter_map(iou_args)
            .all(|a| a.amount == AMOUNT);
    let archived = after.iter().all(|c| c.id != ours.id && c.id != theirs.id);
    t.assert_that(
        "S18-E3",
        created == ACCEPTED && settled.outcome() == ACCEPTED && crossed && archived,
        "one transaction archives both legs: K holds CU's paper and M holds BK's",
    );

    let registration = on(env, Who::B, Domain::Bank)?
        .registration(p.bk)
        .map_err(|e| e.to_string())?;
    on(env, Who::A, Domain::Coop)?
        .relay_registration(&registration)
        .map_err(|e| e.to_string())?;
    env.settle();
    let home = move_to(
        env,
        Who::A,
        p.m,
        to_m,
        (Domain::Main, Domain::Coop),
        t,
        "M moves the Iou BK issued from main to coop",
    )?;
    let there = active(env, Who::A, Domain::Coop)?
        .iter()
        .any(|c| c.id == to_m);
    t.assert_that(
        "S18-E4",
        home.outcome() == ACCEPTED && there,
        "the bank's paper is active on the credit union's domain",
    );

    table(env, &p, t)?;
    let now = supply(env)?;
    t.assert_that(
        "S18-E5",
        now == at_setup,
        "per issuer, the three domains hold what was issued at setup",
    );

    // A fresh pair, and one leg gone before the swap settles.
    let mine = issue(
        env,
        Who::A,
        Domain::Main,
        (p.cu, p.m, AMOUNT),
        t,
        "Iou.Create by CU for M on main",
    )?;
    let yours = issue(
        env,
        Who::B,
        Domain::Main,
        (p.bk, p.k, AMOUNT),
        t,
        "Iou.Create by BK for K on main",
    )?;
    let (_, again) = swap(env, &p, (mine.id, yours.id), SECOND_SWAP, t)?;
    let away = submit_and_read(
        env,
        Who::A,
        Domain::Main,
        &transfer_request(p.m, mine.id, p.cu),
        t,
        "Iou.Transfer by M of its leg back to CU",
    )?;
    t.expect_outcome(&away.outcome(), &ACCEPTED, "one leg is transferred away");
    let before = active(env, Who::C, Domain::Main)?;
    let failed = settle_swap(env, &p, again, t)?;
    let unmoved = active(env, Who::C, Domain::Main)? == before;
    t.assert_that(
        "S18-E6",
        failed.outcome() == Outcome::Rejected(Reject::ChoiceFailed) && unmoved,
        "the settle fails and neither leg moves",
    );
    Ok(())
}

pub fn run(env: &mut dyn NetEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.expect(false, &e);
    }
}
