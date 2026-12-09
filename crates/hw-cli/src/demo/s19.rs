// SPDX-License-Identifier: Apache-2.0

//! S19: domains reach quantum day at different times (`docs/scenarios.md`, PROTO 16).
//! Each domain's day is its own record, judged by its own record time. A move that is
//! classical at either end is refused by a target past its day, and the refusal is
//! what lets the source take the contract back.

use super::env::{Located, Who};
use super::net_env::{
    Domain, NetEnv, active, entries, establish_links, evidence, id_of, issue, lane, on, register,
    submission_id, submit_and_read,
};
use super::transcript::Transcript;
use super::{Run, Scenario, Topology, iou_create};
use crate::client::CommandRequest;
use hw_ledger::build::{assign_command, reclaim_command, unassign_command};
use hw_ledger::hashes::reassignment_id;
use hw_participant::LaneKind;
use hw_types::contract::Contract;
use hw_types::ids::{DelegationId, PartyId};
use hw_types::records::{Command, Envelope, QuantumDay};
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S19";
pub const TITLE: &str = "domains reach quantum day at different times";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S19, in order.
pub const ASSERTIONS: &[&str] = &[
    "S19-E1", "S19-E2", "S19-E3", "S19-E4", "S19-E5", "S19-E6", "S19-E7", "S19-E8",
];

const AMOUNT: u64 = 100;
/// What the classical submissions after the cutover try to issue.
const SMALL_AMOUNT: u64 = 1;
const MICROS_PER_MS: u64 = 1_000;
/// How far past the required notice a quantum day is set.
const NOTICE_MARGIN_MS: u64 = 1_000;
/// How far past the effective time the scenario waits.
const PAST_EFFECTIVE_MS: u64 = 500;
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

fn quantum_day() -> Outcome {
    Outcome::Rejected(Reject::QuantumDay)
}

/// One party's lanes on one domain.
#[derive(Clone, Copy)]
struct Lanes {
    chain: DelegationId,
    pq: DelegationId,
}

fn lanes(env: &mut dyn NetEnv, party: PartyId, domain: Domain) -> Result<Lanes, String> {
    Ok(Lanes {
        chain: lane(env, Who::A, party, domain, LaneKind::Chain)?,
        pq: lane(env, Who::A, party, domain, LaneKind::Static)?,
    })
}

/// Submit `command` as `party`, signed on exactly `lane`.
fn on_lane(
    env: &mut dyn NetEnv,
    who: Who,
    domain: Domain,
    signer: (PartyId, DelegationId),
    command: Command,
    t: &mut Transcript,
    what: &str,
) -> Result<Located, String> {
    let mut request = CommandRequest::new(signer.0, command);
    request.lane = Some(signer.1);
    submit_and_read(env, who, domain, &request, t, what)
}

fn digest(env: &mut dyn NetEnv, who: Who, domain: Domain) -> Result<[u8; 32], String> {
    on(env, who, domain)?
        .health()
        .map(|h| h.state_digest)
        .map_err(|e| e.to_string())
}

/// The effective time of a day set now on every one of `domains`.
fn effective_on(env: &mut dyn NetEnv, domains: &[Domain]) -> u64 {
    let now = domains
        .iter()
        .map(|d| env.now_micros(*d))
        .max()
        .unwrap_or_default();
    now + (env.config().quantum_day.min_notice_ms + NOTICE_MARGIN_MS) * MICROS_PER_MS
}

/// Let `domain`'s record time pass `effective`, and order a registration after it so
/// that its participants learn of it.
fn pass(env: &mut dyn NetEnv, who: Who, domain: Domain, effective: u64) -> Result<(), String> {
    let now = env.now_micros(domain);
    env.wait_ms(effective.saturating_sub(now) / MICROS_PER_MS + PAST_EFFECTIVE_MS);
    on(env, who, domain)?
        .create_party("after")
        .map_err(|e| e.to_string())?;
    env.settle();
    Ok(())
}

/// Whether `domain` records the reassignment of `unassigned` as refused.
fn refused_on(
    env: &mut dyn NetEnv,
    source: Domain,
    domain: Domain,
    contract: &Contract,
    unassigned: &Located,
) -> Result<bool, String> {
    let from = id_of(env, source);
    let to = id_of(env, domain);
    let id = reassignment_id(&from, &to, &contract.id, unassigned.entry.record_time);
    let seen = on(env, Who::C, domain)?
        .reassignments()
        .map_err(|e| e.to_string())?;
    Ok(seen.inbound.iter().any(|(r, d)| *r == id && d == "Refused"))
}

/// M's two reassignments the shared domain refuses, and the one it takes (E1 to E6).
struct Moves<'a> {
    m: PartyId,
    coop: Lanes,
    main: Lanes,
    cu2: PartyId,
    first: &'a Contract,
    second: &'a Contract,
}

impl Moves<'_> {
    fn unassign(
        &self,
        env: &mut dyn NetEnv,
        contract: &Contract,
        lane: DelegationId,
        t: &mut Transcript,
        what: &str,
    ) -> Result<Located, String> {
        let main = id_of(env, Domain::Main);
        let command = unassign_command(contract, main);
        on_lane(env, Who::A, Domain::Coop, (self.m, lane), command, t, what)
    }

    fn assign(
        &self,
        env: &mut dyn NetEnv,
        command: &Command,
        lane: DelegationId,
        t: &mut Transcript,
        what: &str,
    ) -> Result<Located, String> {
        let signer = (self.m, lane);
        on_lane(env, Who::A, Domain::Main, signer, command.clone(), t, what)
    }

    /// Reclaim on `coop` with the evidence of a rejected assign.
    fn reclaim(
        &self,
        env: &mut dyn NetEnv,
        refusal: &Located,
        t: &mut Transcript,
        what: &str,
    ) -> Result<Located, String> {
        let bundle = evidence(env, Who::A, Domain::Main, submission_id(refusal)?)?;
        let request = CommandRequest::new(self.m, reclaim_command(bundle));
        submit_and_read(env, Who::A, Domain::Coop, &request, t, what)
    }

    fn run(&self, env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
        let before = digest(env, Who::A, Domain::Coop)?;
        let left = self.unassign(
            env,
            self.first,
            self.coop.chain,
            t,
            "Unassign by M on coop from a Chain lane",
        )?;
        let bundle = evidence(env, Who::A, Domain::Coop, submission_id(&left)?)?;
        let command = assign_command(self.first.clone(), bundle);
        let refusal = self.assign(
            env,
            &command,
            self.main.pq,
            t,
            "Assign by M on main from a Static lane",
        )?;
        let recorded = refused_on(env, Domain::Coop, Domain::Main, self.first, &left)?;
        t.assert_that(
            "S19-E1",
            left.outcome() == ACCEPTED && refusal.outcome() == quantum_day() && recorded,
            "a classical unassign cannot arrive after main's day, and main records the refusal",
        );

        let again = self.assign(env, &command, self.main.pq, t, "the same Assign again")?;
        t.assert_outcome(
            "S19-E2",
            &again.outcome(),
            &Outcome::Rejected(Reject::Replay),
            "main has decided that reassignment",
        );

        let back = self.reclaim(env, &refusal, t, "Reclaim by M on coop with the refusal")?;
        let after = digest(env, Who::A, Domain::Coop)?;
        t.assert_that(
            "S19-E3",
            back.outcome() == ACCEPTED && after == before,
            "the contract is back and coop's state digest is what it was",
        );

        let twice = self.reclaim(env, &refusal, t, "the same reclaim again")?;
        // An assign refused for another reason proves nothing to the source.
        let theirs = issue(
            env,
            Who::A,
            Domain::Coop,
            (self.cu2, self.m, AMOUNT),
            t,
            "Iou.Create by CU2, unknown to main, for M on coop",
        )?;
        let gone = self.unassign(env, &theirs, self.coop.chain, t, "Unassign of it by M")?;
        let bundle = evidence(env, Who::A, Domain::Coop, submission_id(&gone)?)?;
        let command = assign_command(theirs, bundle);
        let unknown = self.assign(env, &command, self.main.pq, t, "Assign of it on main")?;
        t.expect_outcome(
            &unknown.outcome(),
            &Outcome::Rejected(Reject::UnknownParty),
            "main does not know the issuer",
        );
        let bogus = self.reclaim(env, &unknown, t, "Reclaim with that rejection")?;
        t.assert_that(
            "S19-E4",
            twice.outcome() == Outcome::Rejected(Reject::ContractNotActive)
                && bogus.outcome() == Outcome::Rejected(Reject::BadEvidence),
            "nothing to take back twice, and only a refusal takes back",
        );

        let left = self.unassign(
            env,
            self.first,
            self.coop.pq,
            t,
            "Unassign by M on coop from a Static lane",
        )?;
        let bundle = evidence(env, Who::A, Domain::Coop, submission_id(&left)?)?;
        let command = assign_command(self.first.clone(), bundle);
        let arrived = self.assign(env, &command, self.main.pq, t, "Assign from a Static lane")?;
        t.assert_that(
            "S19-E5",
            left.outcome() == ACCEPTED && arrived.outcome() == ACCEPTED,
            "post-quantum at both ends, the move goes through",
        );

        let left = self.unassign(
            env,
            self.second,
            self.coop.pq,
            t,
            "Unassign of the second Iou from a Static lane",
        )?;
        let bundle = evidence(env, Who::A, Domain::Coop, submission_id(&left)?)?;
        let command = assign_command(self.second.clone(), bundle);
        let refusal = self.assign(
            env,
            &command,
            self.main.chain,
            t,
            "Assign from a Chain lane",
        )?;
        let recorded = refused_on(env, Domain::Coop, Domain::Main, self.second, &left)?;
        let back = self.reclaim(env, &refusal, t, "Reclaim by M on coop with that refusal")?;
        let holds = |env: &mut dyn NetEnv, who, domain| -> Result<bool, String> {
            Ok(active(env, who, domain)?
                .iter()
                .any(|c| c.id == self.second.id))
        };
        let only_coop = holds(env, Who::A, Domain::Coop)? && !holds(env, Who::C, Domain::Main)?;
        t.assert_that(
            "S19-E6",
            left.outcome() == ACCEPTED
                && refusal.outcome() == quantum_day()
                && recorded
                && back.outcome() == ACCEPTED
                && only_coop,
            "a classical assign is refused too, and the contract returns to coop only",
        );
        Ok(())
    }
}

/// The accepted quantum days `domain` has ordered.
fn days(env: &mut dyn NetEnv, domain: Domain) -> Vec<QuantumDay> {
    entries(env, domain)
        .into_iter()
        .filter(|l| l.outcome() == ACCEPTED)
        .filter_map(|l| match l.entry.envelope {
            Envelope::QuantumDay(day) => Some(day),
            _ => None,
        })
        .collect()
}

fn try_run(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
    establish_links(env)?;
    let cu = register(env, Who::A, "CU", Domain::Coop, &[Domain::Main])?;
    let m = register(env, Who::A, "M", Domain::Coop, &[Domain::Main])?;
    let cu2 = register(env, Who::A, "CU2", Domain::Coop, &[])?;
    let bk = register(env, Who::B, "BK", Domain::Bank, &[])?;
    lanes(env, cu, Domain::Coop)?;
    lanes(env, cu, Domain::Main)?;
    lane(env, Who::A, cu2, Domain::Coop, LaneKind::Chain)?;
    let coop = lanes(env, m, Domain::Coop)?;
    let main = lanes(env, m, Domain::Main)?;
    let bank_chain = lane(env, Who::B, bk, Domain::Bank, LaneKind::Chain)?;
    let first = issue(
        env,
        Who::A,
        Domain::Coop,
        (cu, m, AMOUNT),
        t,
        "Iou.Create by CU for M on coop",
    )?;
    let second = issue(
        env,
        Who::A,
        Domain::Coop,
        (cu, m, AMOUNT),
        t,
        "a second Iou.Create by CU for M on coop",
    )?;

    let signers: Vec<u32> = (0..env.config().governance.threshold).collect();
    let effective = effective_on(env, &[Domain::Main]);
    let scheduled = env.schedule_quantum_day(Domain::Main, effective, &signers);
    t.expect_outcome(&scheduled, &ACCEPTED, "main's governance sets its day");
    let main_before = digest(env, Who::C, Domain::Main)?;
    pass(env, Who::C, Domain::Main, effective)?;
    let main_after = digest(env, Who::C, Domain::Main)?;

    Moves {
        m,
        coop,
        main,
        cu2,
        first: &first,
        second: &second,
    }
    .run(env, t)?;

    // One time proposed to the two remaining domains, each approved by its own members.
    let others = [Domain::Coop, Domain::Bank];
    let effective = effective_on(env, &others);
    let on_coop = env.schedule_quantum_day(Domain::Coop, effective, &signers);
    let on_bank = env.schedule_quantum_day(Domain::Bank, effective, &signers);
    let coop_before = digest(env, Who::A, Domain::Coop)?;
    let bank_before = digest(env, Who::B, Domain::Bank)?;
    pass(env, Who::A, Domain::Coop, effective)?;
    pass(env, Who::B, Domain::Bank, effective)?;
    let coop_after = digest(env, Who::A, Domain::Coop)?;
    let bank_after = digest(env, Who::B, Domain::Bank)?;
    let mut one_each = true;
    let mut approvals = Vec::new();
    for domain in others {
        let id = id_of(env, domain);
        let recorded = days(env, domain);
        one_each &= recorded.len() == 1
            && recorded[0].domain == id
            && recorded[0].effective_record_time == effective;
        approvals.extend(recorded.into_iter().flat_map(|d| d.approvals));
    }
    // The ledger checked each approval against its own domain's members.
    let own_members = approvals.len() == 2 * signers.len()
        && approvals
            .iter()
            .enumerate()
            .all(|(i, a)| approvals.iter().skip(i + 1).all(|b| a.sig != b.sig));
    let mut classical = Vec::new();
    for (who, domain, signer) in [
        (Who::A, Domain::Coop, (m, coop.chain)),
        (Who::B, Domain::Bank, (bk, bank_chain)),
        (Who::A, Domain::Main, (m, main.chain)),
    ] {
        let command = iou_create(signer.0, signer.0, SMALL_AMOUNT);
        let what = format!("a classical Iou.Create on {}", domain.label());
        classical.push(on_lane(env, who, domain, signer, command, t, &what)?.outcome());
    }
    t.assert_that(
        "S19-E7",
        on_coop == ACCEPTED
            && on_bank == ACCEPTED
            && one_each
            && own_members
            && classical.iter().all(|o| *o == quantum_day()),
        "one record per domain, each by its own members, and no domain takes a classical key",
    );

    t.assert_that(
        "S19-E8",
        main_before == main_after && coop_before == coop_after && bank_before == bank_after,
        "on each domain the state digest is the same just before and just after its day",
    );
    Ok(())
}

pub fn run(env: &mut dyn NetEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.expect(false, &e);
    }
}
