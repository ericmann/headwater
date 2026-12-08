// SPDX-License-Identifier: Apache-2.0

//! The `hw` commands of a participant that follows several domains: what it follows,
//! what each domain records, and how a registration travels from one to another.

use crate::client::{ApiError, ParticipantApi};
use crate::commands::CliError;
use hw_types::hexfmt;
use hw_types::ids::PartyId;
use std::io::Write;
use std::path::Path;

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
                "peer={name} peer_id={} inbound={} active={} ordering_pk={}",
                l.peer_id.to_hex(),
                l.inbound,
                l.active,
                hexfmt::encode(&l.ordering_pk)
            ),
        )?;
    }
    Ok(())
}

/// One journal entry on one line.
pub fn entry_line(e: &crate::client::ReassignmentEntry) -> String {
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
