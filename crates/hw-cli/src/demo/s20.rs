// SPDX-License-Identifier: Apache-2.0

//! S20: accumulating authorization, and a proposal that lapses (`docs/scenarios.md`).
//! The approvals gather in ledger state, one single-party transaction each, and a
//! lapsed proposal is renewed with none of them.

use super::env::{DemoEnv, Who, entries, submission_entry};
use super::s08::{submit_when_ready, wait_until};
use super::s10::{Members, act, assemble, exercise, lane_uses, only};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology, new_party};
use crate::client::{CommandRequest, ContractView};
use hw_contracts::iou::IouArgs;
use hw_contracts::proposal::{Action, MemberArg, ProposalArgs, RenewArg};
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_ledger::evidence::verify_evidence;
use hw_participant::LaneRequest;
use hw_types::canon::from_bytes;
use hw_types::ids::{ContractId, PartyId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S20";
pub const TITLE: &str = "accumulating authorization, and a proposal that lapses";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S20, in order.
pub const ASSERTIONS: &[&str] = &[
    "S20-E1", "S20-E2", "S20-E3", "S20-E4", "S20-E5", "S20-E6", "S20-E7",
];

/// scenarios.md S20, the treasury of S10: two approvals out of three members.
const THRESHOLD: u32 = 2;
/// scenarios.md S20: `IssueIou { owner: C, amount: 50 }`.
const ISSUE_AMOUNT: u64 = 50;
/// scenarios.md S20: the proposal's short expiry.
const SHORT_EXPIRY_MS: u64 = 3_000;
/// How far past the short expiry the scenario waits.
const PAST_EXPIRY_MS: u64 = 500;
/// The renewed proposal's expiry, which must still be ahead when it is executed.
const LONG_EXPIRY_MS: u64 = 3_600_000;
const MICROS_PER_MS: u64 = 1_000;
const LABEL: &str = "ops";
/// The outcome the ledger gives an accepted record.
const ACCEPTED: Outcome = Outcome::Accepted;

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

fn proposals(env: &mut dyn DemoEnv, who: Who) -> Result<Vec<ContractView>, String> {
    env.participant(who)
        .contracts(Some("Proposal"), None)
        .map_err(|e| e.to_string())
}

/// The approvals of the one active proposal, as `who` sees it.
fn approvals(env: &mut dyn DemoEnv, who: Who) -> Result<(ContractId, usize), String> {
    let list = proposals(env, who)?;
    let c = list.first().ok_or("no active Proposal in the store")?;
    let args: ProposalArgs =
        from_bytes(&c.args, env.config().limits.max_record_bytes).map_err(|e| e.to_string())?;
    Ok((c.id, args.approvals.len()))
}

/// Print the proposal after a step and check that its id is new and every earlier id
/// is gone. Participant c is the observer; the commands read participant a.
fn show_step(
    env: &mut dyn DemoEnv,
    t: &mut Transcript,
    seen: &mut Vec<ContractId>,
    what: &str,
) -> Result<(), String> {
    let (id, count) = approvals(env, Who::C)?;
    t.measured_id("proposal", IdKind::Contract, &id.0);
    t.measured_count("approvals", count as u64);
    let active = proposals(env, Who::C)?;
    let archived = seen.iter().all(|old| active.iter().all(|c| c.id != *old));
    let new = !seen.contains(&id);
    t.assert_that(
        "S20-E1",
        new && archived,
        &format!("after {what} the proposal has a new id and every earlier one is archived"),
    );
    seen.push(id);
    Ok(())
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let tp = new_party(env, Who::A, "T")?;
    let a = new_party(env, Who::A, "A")?;
    let b = new_party(env, Who::B, "B")?;
    let c = new_party(env, Who::C, "C")?;
    let m = Members { t: tp, a, b, c };
    for (who, p) in [(Who::A, tp), (Who::A, a), (Who::B, b), (Who::C, c)] {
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

    let command = Command::Create {
        template: "Treasury".into(),
        args: TreasuryArgs {
            treasury_party: tp,
            members: vec![a, b, c],
            threshold: THRESHOLD,
            label: LABEL.into(),
        }
        .to_bytes(),
    };
    let create_sid = assemble(env, &m, &command)?;
    env.settle();
    let created =
        submission_entry(env, &create_sid).ok_or("the create is not in the batch feed")?;
    t.event(
        created.entry.record_time,
        "Treasury.Create authorizing=T,A,B,C",
    );
    t.outcome(
        created.entry.record_time,
        &created.outcome(),
        created.height,
    );
    t.expect_outcome(
        &created.outcome(),
        &ACCEPTED,
        "one submission creates the Treasury",
    );
    let treasury = only(env, "Treasury")?;

    // A proposes with a short expiry; B approves.
    let mut seen = Vec::new();
    let expires = env.now_micros() + SHORT_EXPIRY_MS * MICROS_PER_MS;
    t.measured_time("expires_at", expires);
    let propose = ProposeArgs {
        member: a,
        action: Action::IssueIou {
            owner: c,
            amount: ISSUE_AMOUNT,
        },
        expires_at: expires,
    };
    let o = act(
        env,
        t,
        &m,
        a,
        exercise(treasury, "Propose", propose.to_bytes()),
        "Treasury.Propose by A",
    )?;
    t.expect_outcome(&o, &ACCEPTED, "A proposes");
    show_step(env, t, &mut seen, "Propose")?;

    let p = only(env, "Proposal")?;
    let approve = CommandRequest::new(
        b,
        exercise(p, "Approve", MemberArg { member: b }.to_bytes()),
    );
    let (b_approval, loc) = submit_when_ready(env, Who::B, &approve, t, "Proposal.Approve by B")?;
    t.expect_outcome(&loc.outcome(), &ACCEPTED, "B approves");
    show_step(env, t, &mut seen, "B's approval")?;

    // The bundle is checked with the genesis ordering key and nothing else.
    let ordering_pk = env.genesis().ordering_pk;
    let evidence = env
        .participant(Who::B)
        .evidence(b_approval)
        .map_err(|e| e.to_string())?
        .ok_or("participant b has no evidence for the approval")?;
    let is_the_approval = matches!(
        &evidence.entry.envelope,
        Envelope::Submission(s) if s.submission_id == b_approval
    );
    t.assert_that(
        "S20-E2",
        is_the_approval
            && verify_evidence(&evidence, hw_types::alg::V1_ORDERING, &ordering_pk).is_ok(),
        "the evidence bundle for B's approval verifies offline",
    );

    // Record time passes the expiry. The registration moves record time on.
    wait_until(env, expires, PAST_EXPIRY_MS);
    new_party(env, Who::C, "D")?;
    env.settle();
    let p = only(env, "Proposal")?;
    let o = act(
        env,
        t,
        &m,
        b,
        exercise(p, "Execute", MemberArg { member: b }.to_bytes()),
        "Proposal.Execute by B after expires_at",
    )?;
    t.assert_outcome(
        "S20-E3",
        &o,
        &Outcome::Rejected(Reject::ChoiceFailed),
        "Execute after expires_at",
    );

    // C renews: first to a time already past, then to a later one.
    let renew = |expires_at: u64| {
        exercise(
            p,
            "Renew",
            RenewArg {
                member: c,
                expires_at,
            }
            .to_bytes(),
        )
    };
    let o = act(
        env,
        t,
        &m,
        c,
        renew(expires),
        "Proposal.Renew by C with a past expires_at",
    )?;
    t.assert_outcome(
        "S20-E4",
        &o,
        &Outcome::Rejected(Reject::ChoiceFailed),
        "Renew to a time that is not later than the record time",
    );
    let later = env.now_micros() + LONG_EXPIRY_MS * MICROS_PER_MS;
    t.measured_time("renewed_expires_at", later);
    let o = act(
        env,
        t,
        &m,
        c,
        renew(later),
        "Proposal.Renew by C with a later expires_at",
    )?;
    t.assert_outcome("S20-E4", &o, &ACCEPTED, "Renew to a later time");
    let (_, count) = approvals(env, Who::B)?;
    t.assert_that(
        "S20-E4",
        count == 0,
        "the recreated proposal has no approvals",
    );
    show_step(env, t, &mut seen, "Renew")?;

    // The earlier approval no longer counts.
    let p = only(env, "Proposal")?;
    let o = act(
        env,
        t,
        &m,
        a,
        exercise(p, "Execute", MemberArg { member: a }.to_bytes()),
        "Proposal.Execute by A",
    )?;
    t.assert_outcome(
        "S20-E5",
        &o,
        &Outcome::Rejected(Reject::ChoiceFailed),
        "Execute on the renewed proposal",
    );

    for (name, member) in [("A", a), ("C", c)] {
        let p = only(env, "Proposal")?;
        let o = act(
            env,
            t,
            &m,
            member,
            exercise(p, "Approve", MemberArg { member }.to_bytes()),
            &format!("Proposal.Approve by {name}"),
        )?;
        t.assert_outcome("S20-E6", &o, &ACCEPTED, &format!("{name} approves"));
        show_step(env, t, &mut seen, &format!("{name}'s approval"))?;
    }
    let p = only(env, "Proposal")?;
    let o = act(
        env,
        t,
        &m,
        c,
        exercise(p, "Execute", MemberArg { member: c }.to_bytes()),
        "Proposal.Execute by C",
    )?;
    t.assert_outcome("S20-E6", &o, &ACCEPTED, "C executes");
    let want = IouArgs {
        issuer: tp,
        owner: c,
        amount: ISSUE_AMOUNT,
    }
    .to_bytes();
    let issued = env
        .participant(Who::C)
        .contracts(Some("Iou"), None)
        .map_err(|e| e.to_string())?
        .iter()
        .any(|k| k.args == want);
    t.assert_that("S20-E6", issued, "an Iou issued by T to C for 50 exists");

    single_authorizations(env, t, &m, (created.height, created.index), tp)
}

/// Every submission after the `Treasury` create, read from the batch feed, carried
/// one authorization, and T signed nothing more.
fn single_authorizations(
    env: &mut dyn DemoEnv,
    t: &mut Transcript,
    m: &Members,
    create_at: (u64, usize),
    tp: PartyId,
) -> Result<(), String> {
    let counts: Vec<usize> = entries(env)
        .iter()
        .filter(|l| (l.height, l.index) > create_at)
        .filter_map(|l| match &l.entry.envelope {
            Envelope::Submission(s) => Some(s.authorizations.len()),
            _ => None,
        })
        .collect();
    let most = counts.iter().copied().max().unwrap_or(0);
    t.measured_count("submissions_after_create", counts.len() as u64);
    t.measured_count("most_authorizations_in_one", most as u64);
    let t_uses = lane_uses(env, m.host(m.t), tp)?;
    t.measured_count("lane_uses_T", t_uses);
    t.assert_that(
        "S20-E7",
        !counts.is_empty() && counts.iter().all(|n| *n == 1) && t_uses == 1,
        "one authorization per submission, and T's lane was used once",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
