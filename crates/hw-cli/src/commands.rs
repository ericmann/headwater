// SPDX-License-Identifier: Apache-2.0

//! Subcommands of `hw` (SPEC 6.6) that need no demo machinery. Each command
//! function takes a [`ParticipantApi`], so the same code runs over HTTP and in
//! process. Outcome text is `Outcome`'s `Display`, never a literal here.

use crate::client::{ApiError, CommandRequest, HttpParticipant, ParticipantApi, SubmissionView};
use crate::demo::env::DemoEnv;
use crate::demo::http_env::HttpEnv;
use crate::{envnames, governance, multiparty, network};
use clap::{Args, Parser, Subcommand, ValueEnum};
use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_ledger::evidence::{EvidenceError, verify_evidence};
use hw_participant::{LaneKind, LaneRequest};
use hw_sequencer::boot::load_config;
use hw_types::batch::{Batch, Evidence, decode_batches};
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::hexfmt;
use hw_types::ids::{ContractId, PartyId, ReassignmentId, SubmissionId};
use hw_types::records::{Command, Inbound};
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
    /// The tour storyboard
    Tour {
        #[command(subcommand)]
        cmd: TourCmd,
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
    /// Active contracts of a participant, one line each
    Contracts {
        #[arg(long)]
        participant: String,
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
        /// Only this template.
        #[arg(long)]
        template: Option<String>,
        /// Only contracts this party is a signatory or observer of.
        #[arg(long)]
        party: Option<String>,
    },
    /// The sequencer's batches, one line each
    Batches {
        #[arg(long)]
        sequencer: String,
        /// First height to list; default 1.
        #[arg(long)]
        from: Option<u64>,
    },
    /// What a participant knows about a submission
    Submission {
        #[arg(long)]
        participant: String,
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
        /// The 16-byte submission id, as 32 hex characters.
        id: String,
    },
    /// The domains a participant follows, one line each
    Domains {
        #[arg(long)]
        participant: String,
    },
    /// The links a domain records, one line each
    Links {
        #[arg(long)]
        participant: String,
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
    },
    /// What has left a domain, what it decided about what arrived, and the journal
    Reassignments {
        #[arg(long)]
        participant: String,
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
    },
    /// Record a peer domain on a domain, as its governance
    Link {
        /// The label of the domain that records the link.
        #[arg(long)]
        domain: String,
        /// The peer: a genesis file, a sequencer URL or a label of the network map.
        #[arg(long)]
        peer: String,
        /// What the domain accepts from the peer; default `link.inbound`.
        #[arg(long, value_enum)]
        inbound: Option<InboundArg>,
        /// Record the link as not active.
        #[arg(long)]
        unlink: bool,
        /// Member indexes whose approvals to attach; default the first
        /// `governance.threshold`.
        #[arg(long, num_args = 1..)]
        sign: Vec<u32>,
        /// The record's 16-byte nonce as hex; random unless given.
        #[arg(long)]
        nonce: Option<String>,
        #[command(flatten)]
        network: NetworkArgs,
    },
    /// Move a contract to another domain. Exit 0 when it has arrived, 3 when it has
    /// left and not arrived, 1 otherwise
    Reassign {
        #[arg(long)]
        participant: String,
        #[arg(long)]
        contract: String,
        /// The source domain, by label or hex id.
        #[arg(long)]
        from: String,
        /// The target domain.
        #[arg(long)]
        to: String,
        #[arg(long)]
        party: String,
    },
    /// Bring back a contract its target refused
    Reclaim {
        #[arg(long)]
        participant: String,
        #[arg(long)]
        reassignment: String,
        #[arg(long)]
        party: String,
    },
    /// Relay a party's registration to a domain
    Register {
        #[arg(long)]
        participant: String,
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
        /// A file written by `hw party registration`.
        #[arg(long)]
        relay: PathBuf,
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
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum TourCmd {
    /// Resolve the storyboard against one run into `tour.json`.
    Build {
        #[arg(long, default_value = "docs/video/storyboard.toml")]
        storyboard: PathBuf,
        /// The directory of structured transcripts (`<id>.json`).
        #[arg(long, default_value = "out/transcripts")]
        transcripts: PathBuf,
        /// A benchmark `results.json`.
        #[arg(long, default_value = "out/bench/results.json")]
        bench: PathBuf,
        #[arg(long, default_value = "docs/CLAIMS.md")]
        claims: PathBuf,
        /// The repository root, where `docs/protocol.md` is.
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(short = 'o', long, default_value = "out/tour/tour.json")]
        output: PathBuf,
    },
    /// Check a storyboard against the claims ledger and the protocol, without a run.
    Check {
        #[arg(long, default_value = "docs/video/storyboard.toml")]
        storyboard: PathBuf,
        #[arg(long, default_value = "docs/CLAIMS.md")]
        claims: PathBuf,
        /// The repository root, where `docs/protocol.md` is.
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
}

#[derive(Subcommand, Debug)]
pub enum TreasuryCmd {
    /// One submission authorized by the treasury party and every member.
    Create {
        /// The treasury party's participant.
        #[arg(long)]
        participant: String,
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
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
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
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
    /// The domain, by label or hex id, when the participant follows several.
    #[arg(long)]
    pub domain: Option<String>,
    #[arg(long)]
    pub proposal: String,
    #[arg(long)]
    pub member: String,
}

/// Where a network's sequencers and governance keys are.
#[derive(Args, Debug)]
pub struct NetworkArgs {
    /// `label=url` pairs separated by commas; default `HW_NETWORK`.
    #[arg(long)]
    pub network: Option<String>,
    /// The directory holding one governance directory per domain label; default
    /// `HW_GOVERNANCE_DIR`.
    #[arg(long)]
    pub governance: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum InboundArg {
    Any,
    PqOnly,
}

#[derive(Subcommand, Debug)]
pub enum GovernanceCmd {
    /// One `QuantumDay` per domain, each approved by that domain's members.
    QuantumDay {
        /// Domain labels, separated by commas.
        #[arg(long)]
        domains: String,
        /// A record time in microseconds, or `+<ms>` from now; the same for every domain.
        #[arg(long)]
        effective: String,
        /// Member indexes whose approvals to attach; default the first
        /// `governance.threshold`.
        #[arg(long, num_args = 1..)]
        sign: Vec<u32>,
        /// The classical algorithms to retire, as names or identifiers separated by
        /// commas; default every classical algorithm each domain accepts.
        #[arg(long)]
        algs: Option<String>,
        #[command(flatten)]
        network: NetworkArgs,
    },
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
        /// The classical algorithms to retire, as names or identifiers separated by
        /// commas; default every classical algorithm the domain accepts.
        #[arg(long)]
        algs: Option<String>,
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
    /// Write a party's registration envelope, to relay to another domain.
    Registration {
        #[arg(long)]
        participant: String,
        #[arg(long)]
        party: String,
        #[arg(long)]
        out: PathBuf,
    },
    Create {
        /// The root algorithm of the party, by name; the default is `algs.root`.
        #[arg(long)]
        root_alg: Option<String>,
        #[arg(long)]
        participant: String,
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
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
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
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
    /// The domain, by label or hex id, when the participant follows several.
    #[arg(long)]
    pub domain: Option<String>,
    /// Print `submission=<id>` and return without waiting for the outcome.
    #[arg(long)]
    pub no_wait: bool,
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
        /// The domain, by label or hex id, when the participant follows several.
        #[arg(long)]
        domain: Option<String>,
        #[arg(short = 'o', long)]
        output: PathBuf,
    },
    Verify {
        file: PathBuf,
        #[arg(long)]
        ordering_pk: PathBuf,
        /// The ordering attestation algorithm by name; by default the one whose public
        /// key has the length of the key file.
        #[arg(long)]
        ordering_alg: Option<String>,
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
    /// The contract has left its source and has not arrived: SPEC 6.2's exit status 3.
    /// What happened was already printed.
    InTransit(String),
    /// The command line asks for something that cannot be done: exit status 2, as for
    /// a command line that does not parse.
    Misused(String),
}

/// The exit status of a reassignment whose contract is in transit.
const IN_TRANSIT_STATUS: i32 = 3;
const MISUSED_STATUS: i32 = 2;

impl CliError {
    pub fn exit_status(&self) -> i32 {
        match self {
            CliError::InTransit(_) => IN_TRANSIT_STATUS,
            CliError::Misused(_) => MISUSED_STATUS,
            _ => 1,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::Api(e) => write!(f, "{e}"),
            CliError::Usage(m) | CliError::Io(m) => f.write_str(m),
            CliError::Rejected(o) => write!(f, "the ledger rejected the command: {o}"),
            CliError::TimedOut => f.write_str("timed out waiting for the outcome"),
            CliError::Evidence(e) => write!(f, "evidence does not verify: {e}"),
            CliError::InTransit(m) | CliError::Misused(m) => f.write_str(m),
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
    party_create_with(api, label, None, out)
}

/// `party_create` with the root algorithm chosen by name.
pub fn party_create_with(
    api: &mut dyn ParticipantApi,
    label: &str,
    root_alg: Option<&str>,
    out: &mut dyn Write,
) -> Result<PartyId, CliError> {
    let id = api.create_party_with(label, root_alg)?;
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

/// The request for `Iou.Create`.
pub fn issue_request(issuer: PartyId, owner: PartyId, amount: u64) -> CommandRequest {
    let command = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer,
            owner,
            amount,
        }
        .to_bytes(),
    };
    CommandRequest::new(issuer, command)
}

/// The request for `Iou.Transfer`.
pub fn transfer_request(owner: PartyId, contract: ContractId, to: PartyId) -> CommandRequest {
    let command = Command::Exercise {
        contract_id: contract,
        choice: "Transfer".into(),
        args: TransferArgs { new_owner: to }.to_bytes(),
    };
    CommandRequest::new(owner, command)
}

/// The request for `Iou.Redeem`.
pub fn redeem_request(owner: PartyId, contract: ContractId) -> CommandRequest {
    let command = Command::Exercise {
        contract_id: contract,
        choice: "Redeem".into(),
        args: Vec::new(),
    };
    CommandRequest::new(owner, command)
}

pub fn iou_issue(
    api: &mut dyn ParticipantApi,
    issuer: PartyId,
    owner: PartyId,
    amount: u64,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    submit_and_wait(api, &issue_request(issuer, owner, amount), waiting, out)
}

pub fn iou_transfer(
    api: &mut dyn ParticipantApi,
    owner: PartyId,
    contract: ContractId,
    to: PartyId,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    submit_and_wait(api, &transfer_request(owner, contract, to), waiting, out)
}

pub fn iou_redeem(
    api: &mut dyn ParticipantApi,
    owner: PartyId,
    contract: ContractId,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    submit_and_wait(api, &redeem_request(owner, contract), waiting, out)
}

/// Submit once and print `submission=<id>` without waiting for the outcome. A busy
/// participant is an error: the caller decides whether to try again.
pub fn submit_no_wait(
    api: &mut dyn ParticipantApi,
    req: &CommandRequest,
    out: &mut dyn Write,
) -> Result<SubmissionId, CliError> {
    let sid = api.submit_command(req)?;
    write_line(out, format!("submission={}", sid.to_hex()))?;
    Ok(sid)
}

/// One line per active contract: `id=<hex> template=<name> args=<hex>`. An empty result
/// prints nothing.
pub fn contracts_list(
    api: &mut dyn ParticipantApi,
    template: Option<&str>,
    party: Option<PartyId>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    for c in api.contracts(template, party)? {
        write_line(
            out,
            format!(
                "id={} template={} args={}",
                c.id.to_hex(),
                c.template,
                hexfmt::encode(&c.args)
            ),
        )?;
    }
    Ok(())
}

/// One line per batch: `height=<n> count=<n> first_time=<t> last_time=<t> state_digest=<hex>`.
pub fn batches_print(batches: &[Batch], out: &mut dyn Write) -> Result<(), CliError> {
    for b in batches {
        let h = &b.header;
        write_line(
            out,
            format!(
                "height={} count={} first_time={} last_time={} state_digest={}",
                h.height,
                h.count,
                h.first_time,
                h.last_time,
                hexfmt::encode(&h.state_digest)
            ),
        )?;
    }
    Ok(())
}

/// The batches the sequencer at `url` holds from height `from` (default 1).
pub fn fetch_batches(url: &str, from: Option<u64>) -> Result<Vec<Batch>, CliError> {
    let config = load_config().map_err(CliError::Usage)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(http_timeout(&config)))
        .build()
        .into();
    let transport = |e: String| CliError::Api(ApiError::Transport(e));
    let mut resp = agent
        .get(format!(
            "{}/v1/batches?from={}",
            url.trim_end_matches('/'),
            from.unwrap_or(1)
        ))
        .call()
        .map_err(|e| transport(e.to_string()))?;
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .with_config()
        .limit(u64::MAX)
        .read_to_vec()
        .map_err(|e| transport(e.to_string()))?;
    if status != 200 {
        return Err(CliError::Api(ApiError::Server(format!(
            "batches: status {status}"
        ))));
    }
    decode_batches(&body, u32::MAX)
        .map_err(|e| CliError::Api(ApiError::Server(format!("undecodable batches: {e:?}"))))
}

/// `hw batches`: fetch and print.
pub fn batches_list(url: &str, from: Option<u64>, out: &mut dyn Write) -> Result<(), CliError> {
    batches_print(&fetch_batches(url, from)?, out)
}

/// `pending`, or `<outcome> record_time=<t> height=<n> submission=<id>`, and
/// ` resubmitted_as=<id>` when the participant signed the command again.
pub fn submission_show(
    api: &mut dyn ParticipantApi,
    sid: SubmissionId,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let (mut line, again) = match api.submission(sid)? {
        SubmissionView::Pending { resubmitted_as } => ("pending".to_string(), resubmitted_as),
        SubmissionView::Done {
            record_time,
            outcome,
            height,
            resubmitted_as,
        } => (
            format!(
                "{outcome} record_time={record_time} height={height} submission={}",
                sid.to_hex()
            ),
            resubmitted_as,
        ),
    };
    if let Some(next) = again {
        line.push_str(&format!(" resubmitted_as={}", next.to_hex()));
    }
    write_line(out, line)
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
    )?;
    // The facts a domain's genesis and its retirements add, one per line, after the lines
    // 0.3 printed. Every name is the table's own.
    if let Some(a) = api.algorithms()? {
        let fact = |out: &mut dyn Write, k: &str, v: String| write_line(out, format!("{k}={v}"));
        fact(out, "genesis_version", a.genesis_version.to_string())?;
        fact(out, "root_algs", a.root.join(","))?;
        fact(out, "chain_algs", a.chain.join(","))?;
        fact(out, "static_algs", a.static_lanes.join(","))?;
        fact(out, "ordering_alg", a.ordering)?;
        fact(out, "governance_alg", a.governance)?;
        fact(out, "seal_alg", a.seal)?;
        for (alg, at, retired) in a.retirements {
            write_line(out, format!("retirement={alg} at={at} retired={retired}"))?;
        }
        fact(
            out,
            "quantum_day_effective",
            a.quantum_day_effective.to_string(),
        )?;
    }
    Ok(())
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
    evidence_verify_with(file, ordering_pk, None, out)
}

/// The ordering row for `--ordering-alg`, or the row whose public key has `pk_len` bytes.
fn ordering_row(name: Option<&str>, pk_len: usize) -> Result<hw_types::alg::AlgId, CliError> {
    use hw_types::alg::{AlgId, Role};
    match name {
        Some(n) => AlgId::by_role(Role::Ordering, n)
            .ok_or_else(|| CliError::Misused(format!("{n:?} is not an ordering algorithm"))),
        None => AlgId::ALL
            .iter()
            .copied()
            .find(|a| a.role() == Role::Ordering && a.pk_len() == Some(pk_len))
            .ok_or_else(|| {
                CliError::Misused(format!(
                    "no ordering algorithm has a public key of {pk_len} bytes; name one with --ordering-alg"
                ))
            }),
    }
}

/// `evidence_verify` with the ordering algorithm named, or inferred from the key length.
pub fn evidence_verify_with(
    file: &std::path::Path,
    ordering_pk: &std::path::Path,
    ordering_alg: Option<&str>,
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
    let row = ordering_row(ordering_alg, pk.len())?;
    verify_evidence(&ev, row, &pk).map_err(CliError::Evidence)?;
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
pub use hw_sequencer::boot::http_timeout;

/// A participant client whose timeout comes from configuration, scoped to `domain`.
fn http_participant(url: &str, domain: &Option<String>) -> Result<HttpParticipant, CliError> {
    let config = load_config().map_err(CliError::Usage)?;
    let mut client = HttpParticipant::new(url, http_timeout(&config));
    client.select_domain(domain.as_deref())?;
    Ok(client)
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

fn network_of(
    args: &NetworkArgs,
    config: &hw_types::config::Config,
) -> Result<network::Network, CliError> {
    let spec = args
        .network
        .clone()
        .or_else(|| envnames::var(envnames::NETWORK))
        .unwrap_or_default();
    network::Network::new(
        &spec,
        governance_dir(&args.governance),
        http_timeout(config),
    )
}

/// The members to approve with: those named, else the first `governance.threshold`.
fn signers_or_default(named: &[u32], config: &hw_types::config::Config) -> Vec<u32> {
    if named.is_empty() {
        (0..config.governance.threshold).collect()
    } else {
        named.to_vec()
    }
}

/// Poll budget and pause for a reassignment: `reassign.wait_ms`, one batch at a time.
fn reassign_waiting() -> Result<(u64, Duration), CliError> {
    let config = load_config().map_err(CliError::Usage)?;
    let interval = config.batch.interval_ms.max(1);
    Ok((
        config.reassign.wait_ms.div_ceil(interval),
        Duration::from_millis(interval),
    ))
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
    quantum_day_schedule_with(env, keys, at, signers, None, out)
}

/// `quantum_day_schedule` naming `algs` (`--algs`); `None` names both classical algorithms
/// of a version-1 domain, which is what this environment's domain has.
pub fn quantum_day_schedule_with(
    env: &mut dyn DemoEnv,
    keys: &[hw_crypto::traits::KeyPair],
    at: &str,
    signers: &[u32],
    algs: Option<&str>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let effective = governance::parse_at(at, env.now_micros())?;
    let mut nonce = [0u8; 16];
    hw_crypto::random::os_random(&mut nonce);
    let envelope = match algs {
        None => governance::quantum_day_envelope(env, keys, effective, signers, nonce)?,
        Some(list) => governance::quantum_day_record_for(
            hw_ledger::hashes::domain_id(&env.genesis()),
            keys,
            effective,
            signers,
            nonce,
            governance::parse_algs(list)?,
        )?,
    };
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
            domain,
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
            let mut lead = http_participant(participant, domain)?;
            let mut nodes = parsed
                .iter()
                .map(|(_, url)| http_participant(url, domain))
                .collect::<Result<Vec<HttpParticipant>, _>>()?;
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
            domain,
            treasury,
            member,
            issue_iou,
            expires_at,
        } => multiparty::treasury_propose(
            &mut http_participant(participant, domain)?,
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
        &mut http_participant(&t.participant, &t.domain)?,
        party(&t.member, "member")?,
        ContractId(hex_id::<32>(&t.proposal, "proposal")?),
        choice,
        waiting,
        out,
    )
    .map(|_| ())
}

fn read_file(what: &str, path: &std::path::Path) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|e| io_err(what, path, e))
}

/// `hw tour check`: print every problem, one per line, and fail if there is one.
pub fn tour_check(
    storyboard: &std::path::Path,
    claims: &std::path::Path,
    root: &std::path::Path,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let text = read_file("reading the storyboard", storyboard)?;
    let claims_md = read_file("reading the claims", claims)?;
    let protocol_md = read_file("reading the protocol", &root.join("docs/protocol.md"))?;
    let registered = crate::demo::registered();
    let scenarios: Vec<&str> = registered.iter().map(|s| s.id).collect();
    let assertions: Vec<&str> = registered
        .iter()
        .flat_map(|s| s.assertions.iter().copied())
        .collect();
    let ctx = crate::tour::check::Context {
        claims_md: &claims_md,
        protocol_md: &protocol_md,
        assertions: &assertions,
        scenarios: &scenarios,
    };
    let problems = crate::tour::check::check(&text, &ctx);
    if problems.is_empty() {
        return write_line(out, "tour check: the storyboard passes".to_string());
    }
    for p in &problems {
        write_line(out, p.to_string())?;
    }
    Err(CliError::Usage(format!(
        "tour check: {} problem(s), the first in scene {}",
        problems.len(),
        problems[0].scene
    )))
}

/// `hw tour build`: write `tour.json` only if every placeholder and reference resolves.
pub fn tour_build(
    storyboard: &std::path::Path,
    transcripts: &std::path::Path,
    bench: &std::path::Path,
    claims: &std::path::Path,
    root: &std::path::Path,
    output: &std::path::Path,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let text = read_file("reading the storyboard", storyboard)?;
    let claims_md = read_file("reading the claims", claims)?;
    let protocol_md = read_file("reading the protocol", &root.join("docs/protocol.md"))?;
    let results: serde_json::Value =
        serde_json::from_str(&read_file("reading the results", bench)?)
            .map_err(|e| io_err("parsing the results", bench, e))?;
    let mut by_scenario = std::collections::BTreeMap::new();
    for sc in crate::demo::registered() {
        let path = transcripts.join(format!("{}.json", sc.id));
        if path.exists() {
            let value = serde_json::from_str(&read_file("reading a transcript", &path)?)
                .map_err(|e| io_err("parsing a transcript", &path, e))?;
            by_scenario.insert(sc.id.to_string(), value);
        }
    }
    let inputs = crate::tour::build::Inputs {
        storyboard: &text,
        claims_md: &claims_md,
        protocol_md: &protocol_md,
        transcripts: &by_scenario,
        results: &results,
    };
    match crate::tour::build::build(&inputs) {
        Ok(tour) => {
            if let Some(dir) = output.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir).map_err(|e| io_err("creating", dir, e))?;
            }
            let body = serde_json::to_string_pretty(&tour)
                .map_err(|e| CliError::Io(format!("serializing the tour: {e}")))?;
            std::fs::write(output, body + "\n").map_err(|e| io_err("writing", output, e))?;
            write_line(out, format!("tour build: wrote {}", output.display()))
        }
        Err(problems) => {
            for p in &problems {
                write_line(out, p.clone())?;
            }
            Err(CliError::Usage(format!(
                "tour build: {} problem(s); nothing was written",
                problems.len()
            )))
        }
    }
}

/// Run a parsed command line against real participants.
pub fn run(cli: &Cli, out: &mut dyn Write) -> Result<(), CliError> {
    match &cli.command {
        Cmd::Party {
            cmd:
                PartyCmd::Create {
                    participant,
                    domain,
                    label,
                    root_alg,
                },
        } => party_create_with(
            &mut http_participant(participant, domain)?,
            label,
            root_alg.as_deref(),
            out,
        )
        .map(|_| ()),
        Cmd::Party {
            cmd:
                PartyCmd::Registration {
                    participant,
                    party: p,
                    out: path,
                },
        } => network::registration_export(
            &mut http_participant(participant, &None)?,
            party(p, "party")?,
            path,
            out,
        ),
        Cmd::Domains { participant } => {
            network::domains(&mut http_participant(participant, &None)?, out)
        }
        Cmd::Links {
            participant,
            domain,
        } => network::links(&mut http_participant(participant, domain)?, out),
        Cmd::Reassignments {
            participant,
            domain,
        } => network::reassignments(&mut http_participant(participant, domain)?, out),
        Cmd::Link {
            domain,
            peer,
            inbound,
            unlink,
            sign,
            nonce,
            network: args,
        } => {
            let config = load_config().map_err(CliError::Usage)?;
            let inbound = match inbound {
                Some(InboundArg::Any) => Inbound::Any,
                Some(InboundArg::PqOnly) => Inbound::PqOnly,
                None if config.link.inbound == "pq-only" => Inbound::PqOnly,
                None => Inbound::Any,
            };
            let nonce = match nonce {
                Some(hex) => hex_id::<16>(hex, "nonce")?,
                None => {
                    let mut fresh = [0u8; 16];
                    hw_crypto::random::os_random(&mut fresh);
                    fresh
                }
            };
            let (polls, pause) = http_waiting()?;
            let mut sleep = || std::thread::sleep(pause);
            network::link(
                &network_of(args, &config)?,
                &network::LinkRequest {
                    domain,
                    peer,
                    inbound,
                    active: !*unlink,
                    signers: &signers_or_default(sign, &config),
                    nonce,
                },
                &mut Waiting {
                    pause: &mut sleep,
                    polls,
                },
                out,
            )
            .map(|_| ())
        }
        Cmd::Governance {
            cmd:
                GovernanceCmd::QuantumDay {
                    domains,
                    effective,
                    sign,
                    algs,
                    network: args,
                },
        } => {
            let config = load_config().map_err(CliError::Usage)?;
            // Read against this host's clock once: every domain gets the same time.
            let effective = governance::parse_at(effective, multiparty::wall_clock_micros())?;
            let labels: Vec<&str> = domains
                .split(',')
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            let (polls, pause) = http_waiting()?;
            let mut sleep = || std::thread::sleep(pause);
            network::quantum_day_with(
                &network_of(args, &config)?,
                &labels,
                effective,
                &signers_or_default(sign, &config),
                algs.as_deref(),
                &mut |b: &mut [u8]| hw_crypto::random::os_random(b),
                &mut Waiting {
                    pause: &mut sleep,
                    polls,
                },
                out,
            )
        }
        Cmd::Reassign {
            participant,
            contract,
            from,
            to,
            party: p,
        } => {
            let (polls, pause) = reassign_waiting()?;
            let mut sleep = || std::thread::sleep(pause);
            network::reassign(
                &mut http_participant(participant, &None)?,
                &network::Move {
                    contract: ContractId(hex_id::<32>(contract, "contract")?),
                    from,
                    to,
                    party: party(p, "party")?,
                },
                &mut Waiting {
                    pause: &mut sleep,
                    polls,
                },
                out,
            )
        }
        Cmd::Reclaim {
            participant,
            reassignment,
            party: p,
        } => network::reclaim(
            &mut http_participant(participant, &None)?,
            ReassignmentId(hex_id::<32>(reassignment, "reassignment")?),
            party(p, "party")?,
            out,
        ),
        Cmd::Register {
            participant,
            domain,
            relay,
        } => network::registration_relay(&mut http_participant(participant, domain)?, relay, out)
            .map(|_| ()),
        Cmd::Lane {
            cmd:
                LaneCmd::Create {
                    participant,
                    domain,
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
                &mut http_participant(participant, domain)?,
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
                } if target.no_wait => submit_no_wait(
                    &mut http_participant(&target.participant, &target.domain)?,
                    &issue_request(party(issuer, "issuer")?, party(owner, "owner")?, *amount),
                    out,
                )
                .map(|_| ()),
                IouCmd::Transfer {
                    target,
                    owner,
                    contract,
                    to,
                } if target.no_wait => submit_no_wait(
                    &mut http_participant(&target.participant, &target.domain)?,
                    &transfer_request(
                        party(owner, "owner")?,
                        ContractId(hex_id::<32>(contract, "contract")?),
                        party(to, "to")?,
                    ),
                    out,
                )
                .map(|_| ()),
                IouCmd::Redeem {
                    target,
                    owner,
                    contract,
                } if target.no_wait => submit_no_wait(
                    &mut http_participant(&target.participant, &target.domain)?,
                    &redeem_request(
                        party(owner, "owner")?,
                        ContractId(hex_id::<32>(contract, "contract")?),
                    ),
                    out,
                )
                .map(|_| ()),
                IouCmd::Issue {
                    target,
                    issuer,
                    owner,
                    amount,
                } => iou_issue(
                    &mut http_participant(&target.participant, &target.domain)?,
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
                    &mut http_participant(&target.participant, &target.domain)?,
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
                    &mut http_participant(&target.participant, &target.domain)?,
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
                domain,
                output,
            } => evidence_fetch(
                &mut http_participant(participant, domain)?,
                SubmissionId(hex_id::<16>(submission_id, "submission id")?),
                output,
                out,
            ),
            EvidenceCmd::Verify {
                file,
                ordering_pk,
                ordering_alg,
            } => evidence_verify_with(file, ordering_pk, ordering_alg.as_deref(), out),
        },
        Cmd::Tour {
            cmd:
                TourCmd::Check {
                    storyboard,
                    claims,
                    root,
                },
        } => tour_check(storyboard, claims, root, out),
        Cmd::Tour {
            cmd:
                TourCmd::Build {
                    storyboard,
                    transcripts,
                    bench,
                    claims,
                    root,
                    output,
                },
        } => tour_build(storyboard, transcripts, bench, claims, root, output, out),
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
                    algs,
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
            quantum_day_schedule_with(&mut env, &keys, at, sign, algs.as_deref(), out)
        }
        Cmd::Demo {
            ids,
            transcripts,
            in_process,
            list,
        } => crate::demo::cli(ids, transcripts, *in_process, *list, out),
        Cmd::Contracts {
            participant,
            domain,
            template,
            party: p,
        } => contracts_list(
            &mut http_participant(participant, domain)?,
            template.as_deref(),
            p.as_deref().map(|p| party(p, "party")).transpose()?,
            out,
        ),
        Cmd::Batches { sequencer, from } => batches_list(sequencer, *from, out),
        Cmd::Submission {
            participant,
            domain,
            id,
        } => submission_show(
            &mut http_participant(participant, domain)?,
            SubmissionId(hex_id::<16>(id, "submission id")?),
            out,
        ),
        Cmd::Status {
            participant,
            sequencer,
            domain,
        } => match (participant, sequencer) {
            (Some(p), _) => status(&mut http_participant(p, domain)?, out),
            (None, Some(s)) => sequencer_status(s, out),
            (None, None) => Err(CliError::Usage("name --participant or --sequencer".into())),
        },
    }
}
