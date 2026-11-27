// SPDX-License-Identifier: Apache-2.0

//! Subcommands of `hw` (SPEC 6.6) that need no demo machinery. Each command
//! function takes a [`ParticipantApi`], so the same code runs over HTTP and in
//! process. Outcome text is `Outcome`'s `Display`, never a literal here.

use crate::client::{ApiError, CommandRequest, HttpParticipant, ParticipantApi, SubmissionView};
use crate::demo::env::DemoEnv;
use crate::demo::http_env::HttpEnv;
use crate::{envnames, governance, multiparty};
use clap::{Args, Parser, Subcommand, ValueEnum};
use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_ledger::evidence::{EvidenceError, verify_evidence};
use hw_participant::{LaneKind, LaneRequest};
use hw_sequencer::boot::load_config;
use hw_types::batch::Evidence;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::hexfmt;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::Command;
use hw_types::reject::Outcome;
use std::fmt;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(name = "hw", about = "Headwater command line")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Cmd,
}

#[derive(Subcommand, Debug)]
pub enum Cmd {
    /// Parties
    Party {
        #[command(subcommand)]
        cmd: PartyCmd,
    },
    /// Lanes
    Lane {
        #[command(subcommand)]
        cmd: LaneCmd,
    },
    /// Iou contracts
    Iou {
        #[command(subcommand)]
        cmd: IouCmd,
    },
    /// Evidence bundles
    Evidence {
        #[command(subcommand)]
        cmd: EvidenceCmd,
    },
    /// Run demo scenarios
    Demo {
        /// Scenario ids, or `all`.
        ids: Vec<String>,
        #[arg(long, default_value = "out/transcripts")]
        transcripts: PathBuf,
        #[arg(long)]
        in_process: bool,
        /// Print the registered scenario ids and exit.
        #[arg(long)]
        list: bool,
    },
    /// Multi-party treasuries
    Treasury {
        #[command(subcommand)]
        cmd: TreasuryCmd,
    },
    /// Governance keys
    Governance {
        #[command(subcommand)]
        cmd: GovernanceCmd,
    },
    /// Quantum day records
    QuantumDay {
        #[command(subcommand)]
        cmd: QuantumDayCmd,
    },
    /// Height and state digest of a participant
    Status {
        #[arg(
            long,
            conflicts_with = "sequencer",
            required_unless_present = "sequencer"
        )]
        participant: Option<String>,
        /// Print the sequencer's height instead.
        #[arg(long)]
        sequencer: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum TreasuryCmd {
    /// One submission authorized by the treasury party and every member.
    Create {
        /// The treasury party's participant.
        #[arg(long)]
        participant: String,
        #[arg(long)]
        treasury_party: String,
        /// `<id>@<participant url>`, one per member.
        #[arg(long, required = true, num_args = 1..)]
        member: Vec<String>,
        #[arg(long)]
        threshold: u32,
        #[arg(long)]
        label: String,
    },
    Propose {
        /// The member's participant.
        #[arg(long)]
        participant: String,
        #[arg(long)]
        treasury: String,
        #[arg(long)]
        member: String,
        /// `<owner>:<amount>`.
        #[arg(long)]
        issue_iou: String,
        /// A record time in microseconds, or `+<ms>` from now.
        #[arg(long)]
        expires_at: String,
    },
    Approve(ProposalTarget),
    Execute(ProposalTarget),
    Expire(ProposalTarget),
}

#[derive(Args, Debug)]
pub struct ProposalTarget {
    #[arg(long)]
    pub participant: String,
    #[arg(long)]
    pub proposal: String,
    #[arg(long)]
    pub member: String,
}

#[derive(Subcommand, Debug)]
pub enum GovernanceCmd {
    /// Write member key pairs and the threshold.
    Init {
        /// Defaults to `governance.members`.
        #[arg(long)]
        members: Option<u32>,
        /// Defaults to `governance.threshold`.
        #[arg(long)]
        threshold: Option<u32>,
        /// Defaults to `HW_GOVERNANCE_DIR`.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Do nothing when the key files already exist.
        #[arg(long)]
        if_missing: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum QuantumDayCmd {
    /// Sign and submit a `QuantumDay` record and print its outcome.
    Schedule {
        /// A record time in microseconds, or `+<ms>` from now.
        #[arg(long)]
        at: String,
        /// Member indexes whose approvals to attach.
        #[arg(long, num_args = 1.., required = true)]
        sign: Vec<u32>,
        /// Defaults to `HW_SEQUENCER_URL`.
        #[arg(long)]
        sequencer: Option<String>,
        /// Defaults to `HW_GOVERNANCE_DIR`.
        #[arg(long)]
        governance: Option<PathBuf>,
    },
}

#[derive(Subcommand, Debug)]
pub enum PartyCmd {
    Create {
        #[arg(long)]
        participant: String,
        #[arg(long)]
        label: String,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum KindArg {
    Chain,
    Static,
}

#[derive(Subcommand, Debug)]
pub enum LaneCmd {
    Create {
        #[arg(long)]
        participant: String,
        #[arg(long)]
        party: String,
        #[arg(long, value_enum, default_value = "chain")]
        kind: KindArg,
        /// Defaults to `lane.lanes_per_party`.
        #[arg(long)]
        count: Option<u32>,
    },
}

#[derive(Args, Debug)]
pub struct Target {
    #[arg(long)]
    pub participant: String,
}

#[derive(Subcommand, Debug)]
pub enum IouCmd {
    Issue {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        issuer: String,
        #[arg(long)]
        owner: String,
        #[arg(long)]
        amount: u64,
    },
    Transfer {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        owner: String,
        #[arg(long)]
        contract: String,
        #[arg(long)]
        to: String,
    },
    Redeem {
        #[command(flatten)]
        target: Target,
        #[arg(long)]
        owner: String,
        #[arg(long)]
        contract: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum EvidenceCmd {
    Fetch {
        submission_id: String,
        #[arg(long)]
        participant: String,
        #[arg(short = 'o', long)]
        output: PathBuf,
    },
    Verify {
        file: PathBuf,
        #[arg(long)]
        ordering_pk: PathBuf,
    },
}

#[derive(Debug)]
pub enum CliError {
    Api(ApiError),
    Usage(String),
    Io(String),
    /// The ledger rejected the command; the outcome was already printed.
    Rejected(Outcome),
    TimedOut,
    Evidence(EvidenceError),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::Api(e) => write!(f, "{e}"),
            CliError::Usage(m) | CliError::Io(m) => f.write_str(m),
            CliError::Rejected(o) => write!(f, "the ledger rejected the command: {o}"),
            CliError::TimedOut => f.write_str("timed out waiting for the outcome"),
            CliError::Evidence(e) => write!(f, "evidence does not verify: {e}"),
        }
    }
}

impl std::error::Error for CliError {}

impl From<ApiError> for CliError {
    fn from(e: ApiError) -> Self {
        CliError::Api(e)
    }
}

/// How a command waits for the ledger: a pause between polls and a poll budget.
pub struct Waiting<'a> {
    pub pause: &'a mut dyn FnMut(),
    pub polls: u64,
}

fn io_err(what: &str, path: &std::path::Path, e: impl fmt::Display) -> CliError {
    CliError::Io(format!("{what} {}: {e}", path.display()))
}

fn hex_id<const N: usize>(s: &str, what: &str) -> Result<[u8; N], CliError> {
    hexfmt::decode(s)
        .and_then(|v| <[u8; N]>::try_from(v).ok())
        .ok_or_else(|| CliError::Usage(format!("{what} must be {} hex characters", N * 2)))
}

fn party(s: &str, what: &str) -> Result<PartyId, CliError> {
    hex_id::<32>(s, what).map(PartyId)
}

fn write_line(out: &mut dyn Write, line: String) -> Result<(), CliError> {
    writeln!(out, "{line}").map_err(|e| CliError::Io(e.to_string()))
}

pub fn party_create(
    api: &mut dyn ParticipantApi,
    label: &str,
    out: &mut dyn Write,
) -> Result<PartyId, CliError> {
    let id = api.create_party(label)?;
    write_line(out, format!("party_id={}", id.to_hex()))?;
    Ok(id)
}

pub fn lane_create(
    api: &mut dyn ParticipantApi,
    party: PartyId,
    kind: LaneKind,
    count: u32,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let ids = api.create_lanes(
        party,
        &LaneRequest {
            count,
            kind: Some(kind),
            ..LaneRequest::default()
        },
    )?;
    for id in ids {
        write_line(out, format!("lane={}", id.to_hex()))?;
    }
    Ok(())
}

/// Poll until the ledger has sequenced `sid`, print and return the result. A
/// rejected outcome is an error after printing.
pub fn wait_outcome(
    api: &mut dyn ParticipantApi,
    sid: SubmissionId,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    for _ in 0..waiting.polls {
        if let SubmissionView::Done {
            record_time,
            outcome,
            height,
            ..
        } = api.submission(sid)?
        {
            write_line(
                out,
                format!(
                    "{outcome} record_time={record_time} height={height} submission={}",
                    sid.to_hex()
                ),
            )?;
            return if outcome.is_accepted() {
                Ok(())
            } else {
                Err(CliError::Rejected(outcome))
            };
        }
        (waiting.pause)();
    }
    Err(CliError::TimedOut)
}

/// Submit, retrying while every lane is busy, then wait for the outcome.
pub fn submit_and_wait(
    api: &mut dyn ParticipantApi,
    req: &CommandRequest,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    let mut attempts = 0;
    let sid = loop {
        match api.submit_command(req) {
            Ok(sid) => break sid,
            Err(ApiError::Busy) if attempts < waiting.polls => {
                attempts += 1;
                (waiting.pause)();
            }
            Err(e) => return Err(e.into()),
        }
    };
    wait_outcome(api, sid, waiting, out)?;
    Ok(sid)
}

pub fn iou_issue(
    api: &mut dyn ParticipantApi,
    issuer: PartyId,
    owner: PartyId,
    amount: u64,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    let command = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer,
            owner,
            amount,
        }
        .to_bytes(),
    };
    submit_and_wait(api, &CommandRequest::new(issuer, command), waiting, out)
}

pub fn iou_transfer(
    api: &mut dyn ParticipantApi,
    owner: PartyId,
    contract: ContractId,
    to: PartyId,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    let command = Command::Exercise {
        contract_id: contract,
        choice: "Transfer".into(),
        args: TransferArgs { new_owner: to }.to_bytes(),
    };
    submit_and_wait(api, &CommandRequest::new(owner, command), waiting, out)
}

pub fn iou_redeem(
    api: &mut dyn ParticipantApi,
    owner: PartyId,
    contract: ContractId,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    let command = Command::Exercise {
        contract_id: contract,
        choice: "Redeem".into(),
        args: Vec::new(),
    };
    submit_and_wait(api, &CommandRequest::new(owner, command), waiting, out)
}

pub fn status(api: &mut dyn ParticipantApi, out: &mut dyn Write) -> Result<(), CliError> {
    let h = api.health()?;
    write_line(
        out,
        format!(
            "height={} state_digest={}",
            h.height,
            hexfmt::encode(&h.state_digest)
        ),
    )
}

/// The sequencer's height, from its health endpoint.
pub fn sequencer_status(url: &str, out: &mut dyn Write) -> Result<(), CliError> {
    let config = load_config().map_err(CliError::Usage)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(http_timeout(&config)))
        .build()
        .into();
    let mut resp = agent
        .get(format!("{}/v1/health", url.trim_end_matches('/')))
        .call()
        .map_err(|e| CliError::Api(ApiError::Transport(e.to_string())))?;
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .read_to_vec()
        .map_err(|e| CliError::Api(ApiError::Transport(e.to_string())))?;
    let height = serde_json::from_slice::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.get("height").and_then(serde_json::Value::as_u64));
    match (status, height) {
        (200, Some(h)) => write_line(out, format!("height={h}")),
        _ => Err(CliError::Api(ApiError::Server(format!(
            "health: status {status}"
        )))),
    }
}

/// Write the canonical evidence bundle of a sequenced submission to `path`.
pub fn evidence_fetch(
    api: &mut dyn ParticipantApi,
    sid: SubmissionId,
    path: &std::path::Path,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let ev = api.evidence(sid)?.ok_or_else(|| {
        CliError::Api(ApiError::NotFound(format!(
            "no evidence for {}",
            sid.to_hex()
        )))
    })?;
    let bytes = to_bytes(&ev);
    std::fs::write(path, &bytes).map_err(|e| io_err("write", path, e))?;
    write_line(
        out,
        format!("wrote {} bytes to {}", bytes.len(), path.display()),
    )
}

/// Verify a bundle offline: only the ordering public key is needed.
pub fn evidence_verify(
    file: &std::path::Path,
    ordering_pk: &std::path::Path,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let bytes = std::fs::read(file).map_err(|e| io_err("read", file, e))?;
    let pk = std::fs::read(ordering_pk).map_err(|e| io_err("read", ordering_pk, e))?;
    let ev: Evidence = from_bytes(&bytes, u32::MAX).map_err(|e| {
        CliError::Usage(format!(
            "{} is not an evidence bundle: {e:?}",
            file.display()
        ))
    })?;
    verify_evidence(&ev, &pk).map_err(CliError::Evidence)?;
    let outcome = ev
        .entry
        .outcome()
        .ok_or_else(|| CliError::Usage("the entry carries an unknown outcome code".into()))?;
    write_line(
        out,
        format!(
            "verified record_time={} outcome={outcome} height={} index={}",
            ev.entry.record_time, ev.header.height, ev.index
        ),
    )
}

/// How long one HTTP call may take: the scenario budget.
pub fn http_timeout(config: &Config) -> Duration {
    Duration::from_secs(config.demo.max_scenario_secs.max(1))
}

/// A participant client whose timeout comes from configuration.
fn http_participant(url: &str) -> Result<HttpParticipant, CliError> {
    let config = load_config().map_err(CliError::Usage)?;
    Ok(HttpParticipant::new(url, http_timeout(&config)))
}

/// Poll budget and pause for the HTTP commands, from configuration.
fn http_waiting() -> Result<(u64, Duration), CliError> {
    let config = load_config().map_err(CliError::Usage)?;
    let pause = Duration::from_millis(config.batch.interval_ms.max(1));
    let polls = config
        .demo
        .max_scenario_secs
        .saturating_mul(1000)
        .checked_div(config.batch.interval_ms.max(1))
        .unwrap_or(0);
    Ok((polls, pause))
}

fn governance_dir(given: &Option<PathBuf>) -> PathBuf {
    match given {
        Some(d) => d.clone(),
        None => PathBuf::from(envnames::var_or(
            envnames::GOVERNANCE_DIR,
            envnames::DEFAULT_GOVERNANCE_DIR,
        )),
    }
}

/// `hw quantum-day schedule`: sign, submit, wait in the batch feed, print the outcome.
pub fn quantum_day_schedule(
    env: &mut dyn DemoEnv,
    keys: &[hw_crypto::traits::KeyPair],
    at: &str,
    signers: &[u32],
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let effective = governance::parse_at(at, env.now_micros())?;
    let mut nonce = [0u8; 16];
    hw_crypto::random::os_random(&mut nonce);
    let envelope = governance::quantum_day_envelope(env, keys, effective, signers, nonce)?;
    env.submit_raw(&to_bytes(&envelope)).map_err(CliError::Io)?;
    let pause = Duration::from_millis(env.config().batch.interval_ms.max(1));
    let polls = env
        .config()
        .demo
        .max_scenario_secs
        .saturating_mul(1000)
        .checked_div(env.config().batch.interval_ms.max(1))
        .unwrap_or(0);
    for _ in 0..polls {
        if let Some((outcome, height, record_time)) = governance::quantum_day_outcome(env, nonce) {
            write_line(
                out,
                format!(
                    "{outcome} record_time={record_time} height={height} effective={effective}"
                ),
            )?;
            return if outcome.is_accepted() {
                Ok(())
            } else {
                Err(CliError::Rejected(outcome))
            };
        }
        std::thread::sleep(pause);
    }
    Err(CliError::TimedOut)
}

fn run_treasury(cmd: &TreasuryCmd, out: &mut dyn Write) -> Result<(), CliError> {
    let config = load_config().map_err(CliError::Usage)?;
    let (polls, pause) = http_waiting()?;
    let mut sleep = || std::thread::sleep(pause);
    let mut waiting = Waiting {
        pause: &mut sleep,
        polls,
    };
    match cmd {
        TreasuryCmd::Create {
            participant,
            treasury_party,
            member,
            threshold,
            label,
        } => {
            let treasury_party = party(treasury_party, "treasury party")?;
            let parsed = member
                .iter()
                .map(|m| multiparty::parse_member(m))
                .collect::<Result<Vec<_>, _>>()?;
            let wait = http_timeout(&config);
            let mut lead = HttpParticipant::new(participant, wait);
            let mut nodes: Vec<HttpParticipant> = parsed
                .iter()
                .map(|(_, url)| HttpParticipant::new(url, wait))
                .collect();
            let mut co: Vec<(&mut dyn ParticipantApi, PartyId)> = nodes
                .iter_mut()
                .zip(&parsed)
                .map(|(n, (id, _))| (n as &mut dyn ParticipantApi, *id))
                .collect();
            multiparty::treasury_create(
                (&mut lead, treasury_party),
                &mut co,
                &multiparty::TreasuryTerms {
                    threshold: *threshold,
                    label,
                },
                &config,
                multiparty::wall_clock_micros(),
                &mut waiting,
                out,
            )
            .map(|_| ())
        }
        TreasuryCmd::Propose {
            participant,
            treasury,
            member,
            issue_iou,
            expires_at,
        } => multiparty::treasury_propose(
            &mut http_participant(participant)?,
            party(member, "member")?,
            ContractId(hex_id::<32>(treasury, "treasury")?),
            multiparty::parse_issue_iou(issue_iou)?,
            multiparty::parse_expires_at(expires_at)?,
            &mut waiting,
            out,
        )
        .map(|_| ()),
        TreasuryCmd::Approve(t) => proposal_cmd(t, "Approve", &mut waiting, out),
        TreasuryCmd::Execute(t) => proposal_cmd(t, "Execute", &mut waiting, out),
        TreasuryCmd::Expire(t) => proposal_cmd(t, "Expire", &mut waiting, out),
    }
}

fn proposal_cmd(
    t: &ProposalTarget,
    choice: &str,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    multiparty::proposal_choice(
        &mut http_participant(&t.participant)?,
        party(&t.member, "member")?,
        ContractId(hex_id::<32>(&t.proposal, "proposal")?),
        choice,
        waiting,
        out,
    )
    .map(|_| ())
}

/// Run a parsed command line against real participants.
pub fn run(cli: &Cli, out: &mut dyn Write) -> Result<(), CliError> {
    match &cli.command {
        Cmd::Party {
            cmd: PartyCmd::Create { participant, label },
        } => party_create(&mut http_participant(participant)?, label, out).map(|_| ()),
        Cmd::Lane {
            cmd:
                LaneCmd::Create {
                    participant,
                    party: p,
                    kind,
                    count,
                },
        } => {
            let count = match count {
                Some(c) => *c,
                None => load_config().map_err(CliError::Usage)?.lane.lanes_per_party,
            };
            let kind = match kind {
                KindArg::Chain => LaneKind::Chain,
                KindArg::Static => LaneKind::Static,
            };
            lane_create(
                &mut http_participant(participant)?,
                party(p, "party")?,
                kind,
                count,
                out,
            )
        }
        Cmd::Iou { cmd } => {
            let (polls, pause) = http_waiting()?;
            let mut sleep = || std::thread::sleep(pause);
            let mut waiting = Waiting {
                pause: &mut sleep,
                polls,
            };
            match cmd {
                IouCmd::Issue {
                    target,
                    issuer,
                    owner,
                    amount,
                } => iou_issue(
                    &mut http_participant(&target.participant)?,
                    party(issuer, "issuer")?,
                    party(owner, "owner")?,
                    *amount,
                    &mut waiting,
                    out,
                )
                .map(|_| ()),
                IouCmd::Transfer {
                    target,
                    owner,
                    contract,
                    to,
                } => iou_transfer(
                    &mut http_participant(&target.participant)?,
                    party(owner, "owner")?,
                    ContractId(hex_id::<32>(contract, "contract")?),
                    party(to, "to")?,
                    &mut waiting,
                    out,
                )
                .map(|_| ()),
                IouCmd::Redeem {
                    target,
                    owner,
                    contract,
                } => iou_redeem(
                    &mut http_participant(&target.participant)?,
                    party(owner, "owner")?,
                    ContractId(hex_id::<32>(contract, "contract")?),
                    &mut waiting,
                    out,
                )
                .map(|_| ()),
            }
        }
        Cmd::Evidence { cmd } => match cmd {
            EvidenceCmd::Fetch {
                submission_id,
                participant,
                output,
            } => evidence_fetch(
                &mut http_participant(participant)?,
                SubmissionId(hex_id::<16>(submission_id, "submission id")?),
                output,
                out,
            ),
            EvidenceCmd::Verify { file, ordering_pk } => evidence_verify(file, ordering_pk, out),
        },
        Cmd::Treasury { cmd } => run_treasury(cmd, out),
        Cmd::Governance {
            cmd:
                GovernanceCmd::Init {
                    members,
                    threshold,
                    out: dir,
                    if_missing,
                },
        } => {
            let config = load_config().map_err(CliError::Usage)?;
            governance::init(
                &config,
                *members,
                *threshold,
                &governance_dir(dir),
                *if_missing,
                &mut |b: &mut [u8]| hw_crypto::random::os_random(b),
                out,
            )
        }
        Cmd::QuantumDay {
            cmd:
                QuantumDayCmd::Schedule {
                    at,
                    sign,
                    sequencer,
                    governance: gov_dir,
                },
        } => {
            let config = load_config().map_err(CliError::Usage)?;
            let keys = governance::load_members(&governance_dir(gov_dir))?;
            let url = match sequencer {
                Some(u) => u.clone(),
                None => envnames::var_or(envnames::SEQUENCER_URL, envnames::DEFAULT_SEQUENCER_URL),
            };
            let mut env = HttpEnv::new(config, [url.clone(), url.clone(), url.clone()], url, None);
            quantum_day_schedule(&mut env, &keys, at, sign, out)
        }
        Cmd::Demo {
            ids,
            transcripts,
            in_process,
            list,
        } => crate::demo::cli(ids, transcripts, *in_process, *list, out),
        Cmd::Status {
            participant,
            sequencer,
        } => match (participant, sequencer) {
            (Some(p), _) => status(&mut http_participant(p)?, out),
            (None, Some(s)) => sequencer_status(s, out),
            (None, None) => Err(CliError::Usage("name --participant or --sequencer".into())),
        },
    }
}
