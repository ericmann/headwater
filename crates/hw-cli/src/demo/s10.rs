// SPDX-License-Identifier: Apache-2.0

//! S10: two-of-three without threshold signatures (`docs/scenarios.md`). A treasury
//! is a contract: members approve one by one, each with its own single-use key.

use super::env::{DemoEnv, Who, submission_entry};
use super::s08::{NOTICE_MARGIN_MS, effective_after_notice, submit_when_ready, wait_until};
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology, new_party};
use crate::client::{
    ApiError, CommandRequest, ContractView, Health, LaneListing, ParticipantApi, SubmissionView,
};
use crate::multiparty::submit_multi_party;
use hw_contracts::iou::IouArgs;
use hw_contracts::proposal::{Action, MemberArg};
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_participant::LaneRequest;
use hw_types::batch::Evidence;
use hw_types::ids::{ContractId, DelegationId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command};
use hw_types::reject::{Outcome, Reject};
use std::cell::RefCell;

pub const ID: &str = "S10";
pub const TITLE: &str = "two-of-three without threshold signatures";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S10, in order.
pub const ASSERTIONS: &[&str] = &[
    "S10-E1", "S10-E2", "S10-E3", "S10-E4", "S10-E5", "S10-E6", "S10-E7",
];

/// scenarios.md S10: the treasury needs two approvals out of three members.
const THRESHOLD: u32 = 2;
/// scenarios.md S10: `IssueIou { owner: C, amount: 50 }`.
const ISSUE_AMOUNT: u64 = 50;
/// A proposal that must still be open when the scenario executes it.
const LONG_EXPIRY_MS: u64 = 3_600_000;
/// The second proposal's `expires_at`, short enough to wait past.
const SHORT_EXPIRY_MS: u64 = 3_000;
/// How far past the short expiry the scenario waits.
const PAST_EXPIRY_MS: u64 = 500;
/// How far past the quantum day the scenario waits before the Static-lane run.
const PAST_EFFECTIVE_MS: u64 = 500;
const MICROS_PER_MS: u64 = 1_000;
const LABEL: &str = "ops";
/// The outcome the ledger gives an accepted record.
const ACCEPTED: Outcome = Outcome::Accepted;

/// SPEC 3.7 and scenarios.md S10: crates that would signal a threshold, MPC or
/// aggregate signature primitive.
const BANNED_PACKAGES: [&str; 16] = [
    "frost-core",
    "frost-ed25519",
    "frost-p256",
    "frost-secp256k1",
    "threshold_crypto",
    "blsttc",
    "bls12_381",
    "blst",
    "bls-signatures",
    "musig2",
    "schnorrkel",
    "multi-party-ecdsa",
    "cggmp21",
    "curv-kzen",
    "vsss-rs",
    "givre",
];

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

/// One participant of the environment, borrowed for a call at a time, so that two
/// parties hosted on the same participant can both take part in one assembly.
struct Via<'a, 'e> {
    cell: &'a RefCell<&'e mut dyn DemoEnv>,
    who: Who,
}

impl ParticipantApi for Via<'_, '_> {
    fn create_party(&mut self, label: &str) -> Result<PartyId, ApiError> {
        self.cell
            .borrow_mut()
            .participant(self.who)
            .create_party(label)
    }

    fn create_lanes(
        &mut self,
        party: PartyId,
        req: &LaneRequest,
    ) -> Result<Vec<DelegationId>, ApiError> {
        self.cell
            .borrow_mut()
            .participant(self.who)
            .create_lanes(party, req)
    }

    fn lanes(&mut self, party: PartyId) -> Result<LaneListing, ApiError> {
        self.cell.borrow_mut().participant(self.who).lanes(party)
    }

    fn submit_command(&mut self, req: &CommandRequest) -> Result<SubmissionId, ApiError> {
        self.cell
            .borrow_mut()
            .participant(self.who)
            .submit_command(req)
    }

    fn authorize(
        &mut self,
        party: PartyId,
        submission_id: SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Result<Authorization, ApiError> {
        self.cell.borrow_mut().participant(self.who).authorize(
            party,
            submission_id,
            max_sequencing_time,
            command,
        )
    }

    fn submission(&mut self, id: SubmissionId) -> Result<SubmissionView, ApiError> {
        self.cell.borrow_mut().participant(self.who).submission(id)
    }

    fn contracts(
        &mut self,
        template: Option<&str>,
        party: Option<PartyId>,
    ) -> Result<Vec<ContractView>, ApiError> {
        self.cell
            .borrow_mut()
            .participant(self.who)
            .contracts(template, party)
    }

    fn evidence(&mut self, id: SubmissionId) -> Result<Option<Evidence>, ApiError> {
        self.cell.borrow_mut().participant(self.who).evidence(id)
    }

    fn revoke(&mut self, party: PartyId, delegation: DelegationId) -> Result<(), ApiError> {
        self.cell
            .borrow_mut()
            .participant(self.who)
            .revoke(party, delegation)
    }

    fn health(&mut self) -> Result<Health, ApiError> {
        self.cell.borrow_mut().participant(self.who).health()
    }

    fn held(&mut self) -> Result<Vec<Vec<u8>>, ApiError> {
        self.cell.borrow_mut().participant(self.who).held()
    }
}

/// The one active contract of a template.
pub(super) fn only(env: &mut dyn DemoEnv, template: &str) -> Result<ContractId, String> {
    env.participant(Who::A)
        .contracts(Some(template), None)
        .map_err(|e| e.to_string())?
        .first()
        .map(|c| c.id)
        .ok_or_else(|| format!("no active {template} in the store"))
}

pub(super) fn exercise(contract: ContractId, choice: &str, args: Vec<u8>) -> Command {
    Command::Exercise {
        contract_id: contract,
        choice: choice.into(),
        args,
    }
}

pub(super) fn lane_uses(env: &mut dyn DemoEnv, who: Who, party: PartyId) -> Result<u64, String> {
    Ok(env
        .participant(who)
        .lanes(party)
        .map_err(|e| e.to_string())?
        .lanes
        .iter()
        .map(|l| l.uses)
        .sum())
}

pub(super) struct Members {
    pub(super) t: PartyId,
    pub(super) a: PartyId,
    pub(super) b: PartyId,
    pub(super) c: PartyId,
}

impl Members {
    pub(super) fn host(&self, party: PartyId) -> Who {
        if party == self.b {
            Who::B
        } else if party == self.c {
            Who::C
        } else {
            Who::A
        }
    }
}

/// One exercise by `party`, on its own participant; returns the ledger's outcome.
pub(super) fn act(
    env: &mut dyn DemoEnv,
    t: &mut Transcript,
    m: &Members,
    party: PartyId,
    command: Command,
    what: &str,
) -> Result<Outcome, String> {
    let req = CommandRequest::new(party, command);
    let (_, loc) = submit_when_ready(env, m.host(party), &req, t, what)?;
    Ok(loc.outcome())
}

/// A proposal that issues an Iou to C, executed on the lane each member has.
fn propose_approve_approve_execute(
    env: &mut dyn DemoEnv,
    t: &mut Transcript,
    m: &Members,
    treasury: ContractId,
    suffix: &str,
) -> Result<(), String> {
    let expires = env.now_micros() + LONG_EXPIRY_MS * MICROS_PER_MS;
    let propose = ProposeArgs {
        member: m.a,
        action: Action::IssueIou {
            owner: m.c,
            amount: ISSUE_AMOUNT,
        },
        expires_at: expires,
    };
    let o = act(
        env,
        t,
        m,
        m.a,
        exercise(treasury, "Propose", propose.to_bytes()),
        &format!("Treasury.Propose by A {suffix}"),
    )?;
    t.assert_outcome(
        "S10-E6",
        &o,
        &Outcome::Accepted,
        &format!("A proposes {suffix}"),
    );
    for (name, member) in [("A", m.a), ("B", m.b)] {
        let p = only(env, "Proposal")?;
        let o = act(
            env,
            t,
            m,
            member,
            exercise(p, "Approve", MemberArg { member }.to_bytes()),
            &format!("Proposal.Approve by {name} {suffix}"),
        )?;
        t.assert_outcome(
            "S10-E6",
            &o,
            &Outcome::Accepted,
            &format!("{name} approves {suffix}"),
        );
    }
    let p = only(env, "Proposal")?;
    let o = act(
        env,
        t,
        m,
        m.b,
        exercise(p, "Execute", MemberArg { member: m.b }.to_bytes()),
        &format!("Proposal.Execute by B {suffix}"),
    )?;
    t.assert_outcome(
        "S10-E6",
        &o,
        &Outcome::Accepted,
        &format!("B executes {suffix}"),
    );
    Ok(())
}

/// Collect T's, A's, B's and C's authorizations for `command` and submit it once.
pub(super) fn assemble(
    env: &mut dyn DemoEnv,
    m: &Members,
    command: &Command,
) -> Result<SubmissionId, String> {
    let config = env.config().clone();
    let now = env.now_micros();
    let cell = RefCell::new(env);
    let mut lead = Via {
        cell: &cell,
        who: Who::A,
    };
    let mut va = Via {
        cell: &cell,
        who: Who::A,
    };
    let mut vb = Via {
        cell: &cell,
        who: Who::B,
    };
    let mut vc = Via {
        cell: &cell,
        who: Who::C,
    };
    let mut co: [(&mut dyn ParticipantApi, PartyId); 3] =
        [(&mut va, m.a), (&mut vb, m.b), (&mut vc, m.c)];
    let mut id = [0u8; 16];
    hw_crypto::random::os_random(&mut id);
    submit_multi_party(
        (&mut lead, m.t),
        &mut co,
        command,
        &config,
        now,
        SubmissionId(id),
    )
    .map_err(|e| e.to_string())
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    // Setup: a treasury party T and members A, B, C with threshold 2. T and A live
    // on participant a.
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

    // One submission with authorizations from T, A, B and C creates the Treasury.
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
    let sid = assemble(env, &m, &command)?;
    env.settle();
    let loc = submission_entry(env, &sid).ok_or("the create is not in the batch feed")?;
    t.event(loc.entry.record_time, "Treasury.Create authorizing=T,A,B,C");
    t.outcome(loc.entry.record_time, &loc.outcome(), loc.height);
    t.assert_outcome(
        "S10-E1",
        &loc.outcome(),
        &Outcome::Accepted,
        "one submission creates the Treasury",
    );
    for (name, who, p) in [
        ("T", Who::A, tp),
        ("A", Who::A, a),
        ("B", Who::B, b),
        ("C", Who::C, c),
    ] {
        let uses = lane_uses(env, who, p)?;
        t.measured_count(&format!("lane_uses_{name}"), uses);
        t.assert_that(
            "S10-E1",
            uses == 1,
            &format!("one link consumed for {name}"),
        );
    }
    let treasury = only(env, "Treasury")?;
    t.measured_id("treasury", IdKind::Contract, &treasury.0);

    // The first proposal: A proposes, approves, tries to execute alone.
    let expires = env.now_micros() + LONG_EXPIRY_MS * MICROS_PER_MS;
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
    t.expect_outcome(&o, &Outcome::Accepted, "A proposes");
    let p = only(env, "Proposal")?;
    let o = act(
        env,
        t,
        &m,
        a,
        exercise(p, "Approve", MemberArg { member: a }.to_bytes()),
        "Proposal.Approve by A",
    )?;
    t.expect_outcome(&o, &Outcome::Accepted, "A approves");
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
        "S10-E2",
        &o,
        &Outcome::Rejected(Reject::ChoiceFailed),
        "Execute with one approval",
    );
    let o = act(
        env,
        t,
        &m,
        a,
        exercise(p, "Approve", MemberArg { member: a }.to_bytes()),
        "Proposal.Approve by A again",
    )?;
    t.assert_outcome(
        "S10-E3",
        &o,
        &Outcome::Rejected(Reject::ChoiceFailed),
        "a second approval by the same member",
    );
    let o = act(
        env,
        t,
        &m,
        b,
        exercise(p, "Approve", MemberArg { member: b }.to_bytes()),
        "Proposal.Approve by B",
    )?;
    t.assert_outcome("S10-E3", &o, &ACCEPTED, "B approves");
    let p = only(env, "Proposal")?;
    let o = act(
        env,
        t,
        &m,
        b,
        exercise(p, "Execute", MemberArg { member: b }.to_bytes()),
        "Proposal.Execute by B",
    )?;
    t.assert_outcome(
        "S10-E3",
        &o,
        &Outcome::Accepted,
        "B executes with two approvals",
    );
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
    t.assert_that("S10-E3", issued, "an Iou issued by T to C for 50 exists");
    let t_uses = lane_uses(env, Who::A, tp)?;
    t.measured_count("lane_uses_T_after", t_uses);
    t.assert_that(
        "S10-E4",
        t_uses == 1,
        "T's keys signed nothing after the treasury was created",
    );

    // A second proposal passes its expiry with one approval.
    let expires = env.now_micros() + SHORT_EXPIRY_MS * MICROS_PER_MS;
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
        "Treasury.Propose by A with a short expiry",
    )?;
    t.expect_outcome(&o, &Outcome::Accepted, "A proposes again");
    let p = only(env, "Proposal")?;
    let o = act(
        env,
        t,
        &m,
        a,
        exercise(p, "Approve", MemberArg { member: a }.to_bytes()),
        "Proposal.Approve by A (second proposal)",
    )?;
    t.expect_outcome(&o, &Outcome::Accepted, "A approves the second proposal");
    wait_until(env, expires, PAST_EXPIRY_MS);
    let p = only(env, "Proposal")?;
    let o = act(
        env,
        t,
        &m,
        c,
        exercise(p, "Approve", MemberArg { member: c }.to_bytes()),
        "Proposal.Approve by C after expires_at",
    )?;
    t.assert_outcome("S10-E5", &o, &ACCEPTED, "approval has no deadline");
    let p = only(env, "Proposal")?;
    let o = act(
        env,
        t,
        &m,
        c,
        exercise(p, "Execute", MemberArg { member: c }.to_bytes()),
        "Proposal.Execute by C after expires_at",
    )?;
    t.assert_outcome(
        "S10-E5",
        &o,
        &Outcome::Rejected(Reject::ChoiceFailed),
        "Execute after expires_at",
    );
    let o = act(
        env,
        t,
        &m,
        a,
        exercise(p, "Expire", MemberArg { member: a }.to_bytes()),
        "Proposal.Expire by A",
    )?;
    t.assert_outcome("S10-E5", &o, &ACCEPTED, "Expire after expires_at");

    // A quantum day, then the same flow on Static lanes.
    let effective = effective_after_notice(env, NOTICE_MARGIN_MS);
    let scheduled = env.schedule_quantum_day(effective, &[0, 1]);
    t.measured_time("effective_record_time", effective);
    t.expect_outcome(
        &scheduled,
        &Outcome::Accepted,
        "governance schedules the quantum day",
    );
    wait_until(env, effective, PAST_EFFECTIVE_MS);
    // A record after the effective time lets every participant see the cutover and
    // move to a Static lane.
    new_party(env, Who::C, "D")?;
    env.settle();
    propose_approve_approve_execute(env, t, &m, treasury, "on Static lanes")?;
    let after = only(env, "Treasury")?;
    t.assert_that(
        "S10-E6",
        after == treasury,
        "the Treasury keeps its contract id across the quantum day",
    );

    // No threshold, MPC or aggregate signature primitive is linked.
    let names = env.dependency_names();
    let found: Vec<&&str> = BANNED_PACKAGES
        .iter()
        .filter(|b| names.iter().any(|n| n == **b))
        .collect();
    // The size of the dependency list changes with every dependency, so it is not
    // printed (the golden transcript would change with it); the number of names looked
    // for is fixed.
    t.measured_count("banned_packages_listed", BANNED_PACKAGES.len() as u64);
    t.measured_count("banned_packages_found", found.len() as u64);
    t.assert_that(
        "S10-E7",
        found.is_empty() && !names.is_empty(),
        "the workspace links no threshold, MPC or aggregate signature crate",
    );
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
