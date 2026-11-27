// SPDX-License-Identifier: Apache-2.0

//! One submission carrying authorizations from several participants, and the
//! `hw treasury` commands built on it. A k-of-n control is a contract (`Treasury`
//! and `Proposal`), not a threshold signature: each party signs with its own
//! single-use link, once, in the submission that needs it.

use crate::client::{ApiError, CommandRequest, ParticipantApi};
use crate::commands::{CliError, Waiting, submit_and_wait};
use crate::governance::parse_at;
use hw_contracts::proposal::{Action, MemberArg};
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_types::config::Config;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::Command;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

/// Microseconds per millisecond: `submit.max_sequencing_ms` is in milliseconds.
const MICROS_PER_MS: u64 = 1_000;

/// This process's wall clock in microseconds.
pub fn wall_clock_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_micros()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Collect an authorization from each co-party's participant for the same
/// submission id, `max_sequencing_time` and command, then submit the command from
/// the lead with them attached. Every party's link is consumed by this one
/// submission.
pub fn submit_multi_party(
    lead: (&mut dyn ParticipantApi, PartyId),
    co: &mut [(&mut dyn ParticipantApi, PartyId)],
    command: &Command,
    config: &Config,
    now_micros: u64,
    submission_id: SubmissionId,
) -> Result<SubmissionId, ApiError> {
    let max_sequencing_time = now_micros.saturating_add(
        config
            .submit
            .max_sequencing_ms
            .saturating_mul(MICROS_PER_MS),
    );
    let mut authorizations = Vec::new();
    for (api, party) in co.iter_mut() {
        authorizations.push(api.authorize(*party, submission_id, max_sequencing_time, command)?);
    }
    let (api, party) = lead;
    api.submit_command(&CommandRequest {
        party,
        command: command.clone(),
        co: authorizations,
        fixed: Some((submission_id, max_sequencing_time)),
        lane: None,
    })
}

fn new_submission_id() -> SubmissionId {
    let mut b = [0u8; 16];
    hw_crypto::random::os_random(&mut b);
    SubmissionId(b)
}

/// What a treasury is made of besides its parties.
pub struct TreasuryTerms<'a> {
    pub threshold: u32,
    pub label: &'a str,
}

/// `hw treasury create`: the treasury party leads and every member co-authorizes.
pub fn treasury_create(
    lead: (&mut dyn ParticipantApi, PartyId),
    members: &mut [(&mut dyn ParticipantApi, PartyId)],
    terms: &TreasuryTerms<'_>,
    config: &Config,
    now_micros: u64,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    let command = Command::Create {
        template: "Treasury".into(),
        args: TreasuryArgs {
            treasury_party: lead.1,
            members: members.iter().map(|(_, p)| *p).collect(),
            threshold: terms.threshold,
            label: terms.label.to_string(),
        }
        .to_bytes(),
    };
    let (api, party) = lead;
    let sid = submit_multi_party(
        (&mut *api, party),
        members,
        &command,
        config,
        now_micros,
        new_submission_id(),
    )?;
    crate::commands::wait_outcome(api, sid, waiting, out)?;
    Ok(sid)
}

/// `hw treasury propose`.
pub fn treasury_propose(
    api: &mut dyn ParticipantApi,
    member: PartyId,
    treasury: ContractId,
    action: Action,
    expires_at: u64,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    let command = Command::Exercise {
        contract_id: treasury,
        choice: "Propose".into(),
        args: ProposeArgs {
            member,
            action,
            expires_at,
        }
        .to_bytes(),
    };
    submit_and_wait(api, &CommandRequest::new(member, command), waiting, out)
}

/// `hw treasury approve|execute|expire`: `choice` is `Approve`, `Execute` or `Expire`.
pub fn proposal_choice(
    api: &mut dyn ParticipantApi,
    member: PartyId,
    proposal: ContractId,
    choice: &str,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    let command = Command::Exercise {
        contract_id: proposal,
        choice: choice.into(),
        args: MemberArg { member }.to_bytes(),
    };
    submit_and_wait(api, &CommandRequest::new(member, command), waiting, out)
}

/// `--issue-iou <owner>:<amount>`.
pub fn parse_issue_iou(s: &str) -> Result<Action, CliError> {
    let bad = || CliError::Usage(format!("--issue-iou {s:?} must be <owner>:<amount>"));
    let (owner, amount) = s.split_once(':').ok_or_else(bad)?;
    let owner = hw_types::hexfmt::decode(owner)
        .and_then(|v| <[u8; 32]>::try_from(v).ok())
        .ok_or_else(bad)?;
    let amount: u64 = amount.parse().map_err(|_| bad())?;
    Ok(Action::IssueIou {
        owner: PartyId(owner),
        amount,
    })
}

/// `--member <id>@<url>`.
pub fn parse_member(s: &str) -> Result<(PartyId, String), CliError> {
    let bad = || CliError::Usage(format!("--member {s:?} must be <id>@<url>"));
    let (id, url) = s.split_once('@').ok_or_else(bad)?;
    let id = hw_types::hexfmt::decode(id)
        .and_then(|v| <[u8; 32]>::try_from(v).ok())
        .ok_or_else(bad)?;
    Ok((PartyId(id), url.to_string()))
}

/// `--expires-at`: a record time in microseconds, or `+ms` from this process's clock.
pub fn parse_expires_at(s: &str) -> Result<u64, CliError> {
    parse_at(s, wall_clock_micros())
}
