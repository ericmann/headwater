// SPDX-License-Identifier: Apache-2.0

//! The `hw` commands of a network of domains: what a participant follows, what each
//! domain records, how a registration travels, and the governance records that link
//! domains and set their quantum days.

use crate::client::{ApiError, ParticipantApi, ReassignmentEntry};
use crate::commands::{CliError, Waiting};
use crate::governance;
use hw_crypto::traits::KeyPair;
use hw_ledger::hashes::genesis_id;
use hw_participant::{DomainSpec, HttpLink, SequencerLink, parse_domains};
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::genesis::{DomainGenesis, Genesis, Genesis2};
use hw_types::hexfmt;
use hw_types::ids::{ContractId, DomainId, PartyId, ReassignmentId};
use hw_types::records::{Envelope, Inbound};
use hw_types::reject::{Outcome, Reject};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn line(out: &mut dyn Write, text: String) -> Result<(), CliError> {
    writeln!(out, "{text}").map_err(|e| CliError::Io(e.to_string()))
}

/// `hw domains`: one line per followed domain.
pub fn domains(api: &mut dyn ParticipantApi, out: &mut dyn Write) -> Result<(), CliError> {
    for d in api.domains()? {
        line(
            out,
            format!(
                "label={} domain_id={} height={} state_digest={}",
                d.label,
                d.domain_id.to_hex(),
                d.height,
                hexfmt::encode(&d.state_digest)
            ),
        )?;
    }
    Ok(())
}

/// `hw links`: one line per peer the selected domain records. A peer this participant
/// follows is named by its label.
pub fn links(api: &mut dyn ParticipantApi, out: &mut dyn Write) -> Result<(), CliError> {
    let followed = api.domains()?;
    for l in api.links()? {
        let name = followed
            .iter()
            .find(|d| d.domain_id == l.peer_id)
            .map_or("-", |d| d.label.as_str());
        line(
            out,
            format!(
                "peer={name} peer_id={} inbound={} active={} ordering_pk={} ordering_alg={}",
                l.peer_id.to_hex(),
                l.inbound,
                l.active,
                hexfmt::encode(&l.ordering_pk),
                l.ordering_alg
            ),
        )?;
    }
    Ok(())
}

/// One journal entry on one line.
pub fn entry_line(e: &ReassignmentEntry) -> String {
    format!(
        "local_id={} reassignment={} contract={} from={} to={} state={} code={} states={}",
        e.local_id,
        e.reassignment_id.map_or_else(|| "-".into(), |r| r.to_hex()),
        e.contract_id.to_hex(),
        e.from,
        e.to,
        e.state,
        e.code.map_or("-", |c| c.as_str()),
        e.states.join(",")
    )
}

/// `hw reassignments`: what has left the selected domain, what it decided about what
/// arrived, and this participant's own journal.
pub fn reassignments(api: &mut dyn ParticipantApi, out: &mut dyn Write) -> Result<(), CliError> {
    let seen = api.reassignments()?;
    for (id, contract) in &seen.outbound {
        line(
            out,
            format!(
                "outbound reassignment={} contract={}",
                id.to_hex(),
                contract.to_hex()
            ),
        )?;
    }
    for (id, decision) in &seen.inbound {
        line(
            out,
            format!("inbound reassignment={} decision={decision}", id.to_hex()),
        )?;
    }
    for e in &seen.journal {
        line(out, format!("journal {}", entry_line(e)))?;
    }
    Ok(())
}

/// `hw party registration`: write a party's registration envelope, as first submitted.
pub fn registration_export(
    api: &mut dyn ParticipantApi,
    party: PartyId,
    path: &Path,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let bytes = api.registration(party)?;
    std::fs::write(path, &bytes)
        .map_err(|e| CliError::Io(format!("write {}: {e}", path.display())))?;
    line(
        out,
        format!("wrote {} bytes to {}", bytes.len(), path.display()),
    )
}

/// `hw register --relay`: submit an exported registration to the selected domain.
pub fn registration_relay(
    api: &mut dyn ParticipantApi,
    path: &Path,
    out: &mut dyn Write,
) -> Result<PartyId, CliError> {
    let bytes =
        std::fs::read(path).map_err(|e| CliError::Io(format!("read {}: {e}", path.display())))?;
    let (party, receipt) = api.relay_registration(&bytes)?;
    if receipt.is_empty() {
        return Err(CliError::Api(ApiError::Server("no receipt".into())));
    }
    line(
        out,
        format!("party_id={} submission={receipt}", party.to_hex()),
    )?;
    Ok(party)
}

// ---- governance across the network (PROTO 14.2, 16) ------------------------------------

/// The sequencers of a network, by label, and where each domain's governance keys are:
/// `<governance>/<label>/`.
pub struct Network {
    domains: Vec<DomainSpec>,
    governance: PathBuf,
    timeout: Duration,
}

/// What one governance record did on its domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub outcome: Outcome,
    pub height: u64,
}

impl Network {
    /// `spec` is `label=url` pairs separated by commas.
    pub fn new(spec: &str, governance: PathBuf, timeout: Duration) -> Result<Network, CliError> {
        if spec.trim().is_empty() {
            return Err(CliError::Usage("name the sequencers with --network".into()));
        }
        let domains = parse_domains(spec, "").map_err(CliError::Usage)?;
        Ok(Network {
            domains,
            governance,
            timeout,
        })
    }

    fn url(&self, label: &str) -> Option<&str> {
        self.domains
            .iter()
            .find(|d| d.label == label)
            .map(|d| d.url.as_str())
    }

    fn link_to(&self, label: &str) -> Result<HttpLink, CliError> {
        let url = self
            .url(label)
            .ok_or_else(|| CliError::Usage(format!("{label} is not in the network map")))?;
        Ok(HttpLink::new(url, self.timeout))
    }

    /// The member keys of one domain's governance.
    pub fn members(&self, label: &str) -> Result<Vec<KeyPair>, CliError> {
        governance::load_members(&self.governance.join(label))
    }

    /// The genesis of a peer given as a label of the map, a sequencer URL or a file. A file
    /// whose name ends in `genesis2.bin` holds a version-2 genesis (D11); a sequencer says
    /// which version it serves.
    pub fn peer_genesis(&self, peer: &str) -> Result<DomainGenesis, CliError> {
        let (version, bytes) = if let Some(url) = self.url(peer) {
            HttpLink::new(url, self.timeout)
                .genesis_versioned()
                .map_err(transport)?
        } else if peer.starts_with("http://") || peer.starts_with("https://") {
            HttpLink::new(peer, self.timeout)
                .genesis_versioned()
                .map_err(transport)?
        } else {
            let bytes =
                std::fs::read(peer).map_err(|e| CliError::Io(format!("read {peer}: {e}")))?;
            (if peer.ends_with("genesis2.bin") { 2 } else { 1 }, bytes)
        };
        decode_genesis(peer, version, &bytes)
    }

    /// The genesis a domain of the map serves, of either version.
    pub fn domain_genesis(&self, label: &str) -> Result<DomainGenesis, CliError> {
        let (version, bytes) = self
            .link_to(label)?
            .genesis_versioned()
            .map_err(transport)?;
        decode_genesis(label, version, &bytes)
    }

    /// Submit a record to `label`'s sequencer and wait for it in the batch feed. The
    /// same bytes may have been ordered before; only what follows counts.
    fn order(
        &self,
        label: &str,
        envelope: &Envelope,
        waiting: &mut Waiting<'_>,
    ) -> Result<Recorded, CliError> {
        let mut link = self.link_to(label)?;
        let seen = link.batches(1, 0).map_err(transport)?;
        let from = seen.last().map_or(0, |b| b.header.height) + 1;
        let bytes = to_bytes(envelope);
        link.submit(&bytes, false).map_err(transport)?;
        for _ in 0..waiting.polls {
            for batch in link.batches(from, 0).map_err(transport)? {
                let height = batch.header.height;
                if let Some(entry) = batch
                    .entries
                    .iter()
                    .find(|e| to_bytes(&e.envelope) == bytes)
                {
                    let outcome = entry
                        .outcome()
                        .ok_or_else(|| CliError::Usage("unknown outcome code".into()))?;
                    return Ok(Recorded { outcome, height });
                }
            }
            (waiting.pause)();
        }
        Err(CliError::TimedOut)
    }

    fn domain_of(&self, label: &str) -> Result<DomainId, CliError> {
        Ok(genesis_id(&self.domain_genesis(label)?))
    }
}

fn decode_genesis(what: &str, version: u8, bytes: &[u8]) -> Result<DomainGenesis, CliError> {
    let bad = |e| CliError::Usage(format!("{what} is not a genesis record: {e}"));
    match version {
        1 => from_bytes::<Genesis>(bytes, u32::MAX)
            .map(DomainGenesis::V1)
            .map_err(bad),
        _ => from_bytes::<Genesis2>(bytes, u32::MAX)
            .map(DomainGenesis::V2)
            .map_err(bad),
    }
}

fn transport(e: String) -> CliError {
    CliError::Api(ApiError::Transport(e))
}

/// The terms of one `hw link`.
pub struct LinkRequest<'a> {
    /// The domain that records the link.
    pub domain: &'a str,
    pub peer: &'a str,
    pub inbound: Inbound,
    pub active: bool,
    /// Member indexes of `domain`'s governance.
    pub signers: &'a [u32],
    pub nonce: [u8; 16],
}

/// `hw link`: one `DomainLink`, approved by the recording domain's own members.
pub fn link(
    network: &Network,
    request: &LinkRequest<'_>,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<Recorded, CliError> {
    let peer = network.peer_genesis(request.peer)?;
    let name = if network.url(request.peer).is_some() {
        request.peer.to_string()
    } else {
        peer.label().to_string()
    };
    let record = governance::domain_link_record_any(
        network.domain_of(request.domain)?,
        peer,
        request.inbound,
        request.active,
        request.nonce,
        &network.members(request.domain)?,
        request.signers,
    )?;
    let recorded = network.order(request.domain, &record, waiting)?;
    line(
        out,
        format!(
            "link {} -> {name}: {} height={}",
            request.domain, recorded.outcome, recorded.height
        ),
    )?;
    if recorded.outcome.is_accepted() {
        Ok(recorded)
    } else {
        Err(CliError::Rejected(recorded.outcome))
    }
}

/// `hw governance quantum-day`: one `QuantumDay` per domain, all effective at the same
/// time, each approved only by its own domain's members. Every domain is tried; the
/// result is an error if any record was not accepted.
pub fn quantum_day(
    network: &Network,
    domains: &[&str],
    effective: u64,
    signers: &[u32],
    entropy: &mut dyn FnMut(&mut [u8]),
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    quantum_day_with(
        network, domains, effective, signers, None, entropy, waiting, out,
    )
}

/// `quantum_day` naming `algs` (`--algs`); `None` names every classical algorithm the
/// domain accepts, taken from its genesis.
#[allow(clippy::too_many_arguments)]
pub fn quantum_day_with(
    network: &Network,
    domains: &[&str],
    effective: u64,
    signers: &[u32],
    algs: Option<&str>,
    entropy: &mut dyn FnMut(&mut [u8]),
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    if domains.is_empty() {
        return Err(CliError::Usage("name at least one domain".into()));
    }
    let mut refused = None;
    for label in domains {
        let mut nonce = [0u8; 16];
        entropy(&mut nonce);
        let genesis = network.domain_genesis(label)?;
        let affected = match algs {
            Some(list) => governance::parse_algs(list)?,
            None => governance::default_affected(&genesis)?,
        };
        let record = governance::quantum_day_record_for(
            hw_ledger::hashes::genesis_id(&genesis),
            &network.members(label)?,
            effective,
            signers,
            nonce,
            affected,
        )?;
        let recorded = network.order(label, &record, waiting)?;
        line(
            out,
            format!(
                "{label}: {} effective={effective} height={}",
                recorded.outcome, recorded.height
            ),
        )?;
        if !recorded.outcome.is_accepted() {
            refused.get_or_insert(recorded.outcome);
        }
    }
    match refused {
        None => Ok(()),
        Some(outcome) => Err(CliError::Rejected(outcome)),
    }
}

// ---- reassignment (PROTO 15, SPEC 6.2) -------------------------------------------------

/// What `hw reassign` is asked to move.
pub struct Move<'a> {
    pub contract: ContractId,
    pub from: &'a str,
    pub to: &'a str,
    pub party: PartyId,
}

fn id_text(entry: &ReassignmentEntry) -> String {
    entry
        .reassignment_id
        .map_or_else(|| "-".into(), |r| r.to_hex())
}

/// `hw reassign`: ask the participant to move a contract, then watch its journal for at
/// most `waiting`. Succeeds only when the assign is accepted; the contract left behind
/// in transit is `CliError::InTransit`; anything else is an ordinary failure.
pub fn reassign(
    api: &mut dyn ParticipantApi,
    request: &Move<'_>,
    waiting: &mut Waiting<'_>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let mut entry = api.reassign(request.contract, request.from, request.to, request.party)?;
    api.select_domain(Some(request.from))?;
    let settled = |e: &ReassignmentEntry| match e.state.as_str() {
        "Started" => false,
        "Unassigned" => e.code.is_some(),
        _ => true,
    };
    for _ in 0..waiting.polls {
        if settled(&entry) {
            break;
        }
        (waiting.pause)();
        if let Some(seen) = api
            .reassignments()?
            .journal
            .into_iter()
            .find(|e| e.local_id == entry.local_id)
        {
            entry = seen;
        }
    }
    let id = id_text(&entry);
    let code = entry.code.map_or("pending", |c| c.as_str());
    match entry.state.as_str() {
        "Assigned" => line(
            out,
            format!("assigned reassignment={id}: {}", Outcome::Accepted),
        ),
        "Unassigned" | "Refused" => {
            line(out, format!("in transit reassignment={id}: {code}"))?;
            Err(CliError::InTransit(format!(
                "the contract has left {} and has not arrived at {}",
                request.from, request.to
            )))
        }
        state => {
            line(out, format!("not moved: state={state} {code}"))?;
            Err(match entry.code {
                Some(code) => CliError::Rejected(Outcome::Rejected(code)),
                None => CliError::TimedOut,
            })
        }
    }
}

/// `hw reclaim`: bring back a refused contract and print what the source decided.
pub fn reclaim(
    api: &mut dyn ParticipantApi,
    id: ReassignmentId,
    party: PartyId,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let entry = api.reclaim(id, party)?;
    let name = id.to_hex();
    if entry.state == "Reclaimed" {
        return line(
            out,
            format!("reclaim reassignment={name}: {}", Outcome::Accepted),
        );
    }
    // A refused entry carries the refusal's own code until the source answers.
    match entry.code.filter(|c| *c != Reject::QuantumDay) {
        Some(code) => {
            line(out, format!("reclaim reassignment={name}: {code}"))?;
            Err(CliError::Rejected(Outcome::Rejected(code)))
        }
        None => {
            line(out, format!("reclaim reassignment={name}: pending"))?;
            Err(CliError::TimedOut)
        }
    }
}
