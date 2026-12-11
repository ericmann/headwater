// SPDX-License-Identifier: Apache-2.0

//! Governance keys and quantum-day scheduling (SPEC 6.6, PROTO 9).
//!
//! `hw governance init` writes `member-<i>.key` (the 32-byte governance seed, mode
//! 0600) and `member-<i>.pub` (the raw public key) for each member, and the
//! threshold as text. `hw quantum-day schedule` signs a `QuantumDay` record with
//! chosen members and waits for its outcome in the batch feed.

use crate::commands::CliError;
use crate::demo::env::{DemoEnv, find_last_entry};
use hw_crypto::registry::governance_scheme;
use hw_crypto::traits::KeyPair;
use hw_ledger::build::{
    approve_domain_link, approve_domain_link2, approve_quantum_day, new_domain_link,
    new_domain_link2, new_quantum_day,
};
use hw_types::alg::{self, AlgId, Role};
use hw_types::config::Config;
use hw_types::genesis::{DomainGenesis, Genesis};
use hw_types::ids::DomainId;
use hw_types::records::{Envelope, Inbound};
use hw_types::reject::{Outcome, Reject};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// Microseconds per millisecond: `+ms` times are relative and recorded in microseconds.
const MICROS_PER_MS: u64 = 1_000;

/// The file holding the threshold as text.
pub const THRESHOLD_FILE: &str = "threshold";

fn io_err(what: &str, path: &Path, e: impl std::fmt::Display) -> CliError {
    CliError::Io(format!("{what} {}: {e}", path.display()))
}

fn key_file(i: u32) -> String {
    format!("member-{i}.key")
}

fn pub_file(i: u32) -> String {
    format!("member-{i}.pub")
}

/// The governance key pair for a member seed, under the version-1 governance row.
pub fn member_keypair(seed: &[u8]) -> Result<KeyPair, CliError> {
    member_keypair_for(alg::V1_GOVERNANCE, seed)
}

/// The governance key pair for a member seed under governance row `row`.
pub fn member_keypair_for(row: AlgId, seed: &[u8]) -> Result<KeyPair, CliError> {
    governance_scheme(row)
        .and_then(|s| s.keygen(seed))
        .ok_or_else(|| CliError::Usage("governance seed is not a valid governance seed".into()))
}

/// Generate `members` fresh key pairs from `entropy` under the version-1 governance row.
pub fn generate_members(
    members: u32,
    entropy: &mut dyn FnMut(&mut [u8]),
) -> Result<Vec<(Vec<u8>, KeyPair)>, CliError> {
    generate_members_for(alg::V1_GOVERNANCE, members, entropy)
}

/// Generate `members` fresh key pairs under governance row `row`: `(seed, key pair)` each.
pub fn generate_members_for(
    row: AlgId,
    members: u32,
    entropy: &mut dyn FnMut(&mut [u8]),
) -> Result<Vec<(Vec<u8>, KeyPair)>, CliError> {
    let scheme = governance_scheme(row)
        .ok_or_else(|| CliError::Usage("no governance scheme for algs.governance".into()))?;
    (0..members)
        .map(|_| {
            let mut seed = vec![0u8; scheme.seed_len()];
            entropy(&mut seed);
            let keys = member_keypair_for(row, &seed)?;
            Ok((seed, keys))
        })
        .collect()
}

fn write_new(path: &Path, bytes: &[u8], mode: u32) -> Result<(), CliError> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .map_err(|e| io_err("create", path, e))?;
    f.write_all(bytes)
        .and_then(|()| f.sync_all())
        .map_err(|e| io_err("write", path, e))
}

/// `hw governance init`. `members` and `threshold` default to the configuration.
/// With `if_missing`, existing key files mean there is nothing to do.
pub fn init(
    config: &Config,
    members: Option<u32>,
    threshold: Option<u32>,
    out: &Path,
    if_missing: bool,
    entropy: &mut dyn FnMut(&mut [u8]),
    w: &mut dyn Write,
) -> Result<(), CliError> {
    let members = members.unwrap_or(config.governance.members);
    let threshold = threshold.unwrap_or(config.governance.threshold);
    if threshold < 1 || threshold > members {
        return Err(CliError::Usage(format!(
            "threshold {threshold} must be between 1 and the member count {members}"
        )));
    }
    let complete = (0..members)
        .all(|i| out.join(key_file(i)).exists() && out.join(pub_file(i)).exists())
        && out.join(THRESHOLD_FILE).exists();
    if if_missing && complete {
        return Ok(());
    }
    std::fs::create_dir_all(out).map_err(|e| io_err("create", out, e))?;
    let row = AlgId::by_role(Role::Governance, &config.algs.governance).ok_or_else(|| {
        CliError::Usage(format!(
            "algs.governance: {:?} is not a governance algorithm",
            config.algs.governance
        ))
    })?;
    for (i, (seed, keys)) in (0u32..).zip(generate_members_for(row, members, entropy)?) {
        write_new(&out.join(key_file(i)), &seed, 0o600)?;
        write_new(&out.join(pub_file(i)), &keys.pk, 0o644)?;
    }
    write_new(
        &out.join(THRESHOLD_FILE),
        format!("{threshold}\n").as_bytes(),
        0o644,
    )?;
    writeln!(
        w,
        "governance members={members} threshold={threshold} dir={}",
        out.display()
    )
    .map_err(|e| CliError::Io(e.to_string()))
}

/// The member key pairs in `dir`, in index order, from `member-<i>.key`.
pub fn load_members(dir: &Path) -> Result<Vec<KeyPair>, CliError> {
    let mut keys = Vec::new();
    for i in 0u32.. {
        let path = dir.join(key_file(i));
        if !path.exists() {
            break;
        }
        let seed = std::fs::read(&path).map_err(|e| io_err("read", &path, e))?;
        // The member's public key file says which governance algorithm the seed is for.
        let row = std::fs::read(dir.join(pub_file(i)))
            .ok()
            .and_then(|pk| {
                AlgId::ALL
                    .iter()
                    .copied()
                    .find(|a| a.role() == Role::Governance && a.pk_len() == Some(pk.len()))
            })
            .unwrap_or(alg::V1_GOVERNANCE);
        keys.push(member_keypair_for(row, &seed)?);
    }
    if keys.is_empty() {
        return Err(CliError::Usage(format!(
            "no governance keys in {}",
            dir.display()
        )));
    }
    Ok(keys)
}

/// `--at`: an absolute record time in microseconds, or `+ms` from `now_micros`.
pub fn parse_at(at: &str, now_micros: u64) -> Result<u64, CliError> {
    let bad = || CliError::Usage(format!("--at {at:?} is not a record time or +<ms>"));
    match at.strip_prefix('+') {
        Some(ms) => {
            let ms: u64 = ms.parse().map_err(|_| bad())?;
            Ok(now_micros.saturating_add(ms.saturating_mul(MICROS_PER_MS)))
        }
        None => at.parse().map_err(|_| bad()),
    }
}

/// Member `m`'s key pair.
fn member(keys: &[KeyPair], m: u32) -> Result<&KeyPair, CliError> {
    usize::try_from(m)
        .ok()
        .and_then(|i| keys.get(i))
        .ok_or_else(|| CliError::Usage(format!("no governance member {m}")))
}

/// A `QuantumDay` for `domain`, approved by `signers` (member indexes into `keys`,
/// which are that domain's members').
pub fn quantum_day_record(
    domain: DomainId,
    keys: &[KeyPair],
    effective: u64,
    signers: &[u32],
    nonce: [u8; 16],
) -> Result<Envelope, CliError> {
    let affected = alg::V1_CHAIN_ALGS.map(AlgId::to_u8).to_vec();
    quantum_day_record_for(domain, keys, effective, signers, nonce, affected)
}

/// `--algs`: comma-separated names resolved in the `Chain` lane role, or decimal
/// identifiers, as the identifiers a `QuantumDay` names (PROTO 9).
pub fn parse_algs(list: &str) -> Result<Vec<u8>, CliError> {
    let mut out = Vec::new();
    for part in list.split(',').map(str::trim) {
        let id = match part.parse::<u8>() {
            Ok(n) => n,
            Err(_) => AlgId::by_role(Role::ChainLane, part)
                .map(AlgId::to_u8)
                .ok_or_else(|| {
                    CliError::Usage(format!("--algs: {part:?} is not a chain lane algorithm"))
                })?,
        };
        out.push(id);
    }
    if out.is_empty() {
        return Err(CliError::Usage("--algs names no algorithm".into()));
    }
    Ok(out)
}

/// The identifiers a quantum day names when `--algs` is not given: every classical
/// algorithm the domain's genesis accepts (on a version-1 genesis, its two
/// classical lane algorithms).
pub fn default_affected(genesis: &DomainGenesis) -> Result<Vec<u8>, CliError> {
    let params = genesis
        .params()
        .map_err(|e| CliError::Usage(format!("the domain's genesis is not usable: {e}")))?;
    Ok(params.classical_algs().iter().map(|a| a.to_u8()).collect())
}

/// A `QuantumDay` naming `affected`, approved by `signers` with each member's own
/// governance algorithm.
pub fn quantum_day_record_for(
    domain: DomainId,
    keys: &[KeyPair],
    effective: u64,
    signers: &[u32],
    nonce: [u8; 16],
    affected: Vec<u8>,
) -> Result<Envelope, CliError> {
    let mut approvals = Vec::new();
    for m in signers {
        approvals.push(approve_quantum_day(
            *m,
            member(keys, *m)?,
            domain,
            effective,
            affected.clone(),
            nonce,
        ));
    }
    Ok(Envelope::QuantumDay(new_quantum_day(
        domain, effective, affected, nonce, approvals,
    )))
}

/// A `DomainLink` by which `domain` records `peer`, approved by `signers` of `domain`'s
/// members.
pub fn domain_link_record(
    domain: DomainId,
    peer: Genesis,
    inbound: Inbound,
    active: bool,
    nonce: [u8; 16],
    keys: &[KeyPair],
    signers: &[u32],
) -> Result<Envelope, CliError> {
    let mut link = new_domain_link(domain, peer, inbound, active, nonce);
    for m in signers {
        approve_domain_link(&mut link, *m, member(keys, *m)?);
    }
    Ok(Envelope::DomainLink(link))
}

/// The link record for a peer of either genesis version: a `DomainLink` for a version-1
/// genesis, a `DomainLink2` for a version-2 one, approved with `domain`'s governance
/// algorithm.
pub fn domain_link_record_any(
    domain: DomainId,
    peer: DomainGenesis,
    inbound: Inbound,
    active: bool,
    nonce: [u8; 16],
    keys: &[KeyPair],
    signers: &[u32],
) -> Result<Envelope, CliError> {
    match peer {
        DomainGenesis::V1(g) => {
            domain_link_record(domain, g, inbound, active, nonce, keys, signers)
        }
        DomainGenesis::V2(g) => {
            let mut link = new_domain_link2(domain, g, inbound, active, nonce);
            for m in signers {
                approve_domain_link2(&mut link, *m, member(keys, *m)?);
            }
            Ok(Envelope::DomainLink2(link))
        }
    }
}

/// The envelope for a quantum day of the demo environment's domain.
pub fn quantum_day_envelope(
    env: &mut dyn DemoEnv,
    keys: &[KeyPair],
    effective: u64,
    signers: &[u32],
    nonce: [u8; 16],
) -> Result<Envelope, CliError> {
    quantum_day_envelope_for(env, keys, effective, signers, nonce, None)
}

/// `quantum_day_envelope` naming `affected`; `None` names every classical algorithm the
/// environment's domain accepts (on a version-1 genesis, its two classical lane algorithms).
pub fn quantum_day_envelope_for(
    env: &mut dyn DemoEnv,
    keys: &[KeyPair],
    effective: u64,
    signers: &[u32],
    nonce: [u8; 16],
    affected: Option<Vec<u8>>,
) -> Result<Envelope, CliError> {
    let genesis = env.domain_genesis();
    let affected = match affected {
        Some(a) => a,
        None => default_affected(&genesis)?,
    };
    quantum_day_record_for(
        hw_ledger::hashes::genesis_id(&genesis),
        keys,
        effective,
        signers,
        nonce,
        affected,
    )
}

/// The sequenced outcome of the quantum day with this nonce, with its height and
/// record time, once it is in the batch feed.
pub fn quantum_day_outcome(env: &mut dyn DemoEnv, nonce: [u8; 16]) -> Option<(Outcome, u64, u64)> {
    find_last_entry(
        env,
        |e| matches!(e, Envelope::QuantumDay(q) if q.nonce == nonce),
    )
    .map(|l| (l.outcome(), l.height, l.entry.record_time))
}

/// Submit a signed quantum day and return the outcome once it is sequenced.
/// `wait` is called between polls of the batch feed (in process it ticks the
/// sequencer). A record the sequencer cannot take, or one that is never
/// sequenced, reads as `E_MALFORMED`.
pub fn schedule(
    env: &mut dyn DemoEnv,
    keys: &[KeyPair],
    effective: u64,
    signers: &[u32],
    nonce: [u8; 16],
    wait: &mut dyn FnMut(&mut dyn DemoEnv),
) -> Outcome {
    schedule_for(env, keys, effective, signers, nonce, None, wait)
}

/// `schedule` naming `affected`; `None` names every classical algorithm the domain accepts.
pub fn schedule_for(
    env: &mut dyn DemoEnv,
    keys: &[KeyPair],
    effective: u64,
    signers: &[u32],
    nonce: [u8; 16],
    affected: Option<Vec<u8>>,
    wait: &mut dyn FnMut(&mut dyn DemoEnv),
) -> Outcome {
    let unsequenced = Outcome::Rejected(Reject::Malformed);
    let Ok(envelope) = quantum_day_envelope_for(env, keys, effective, signers, nonce, affected)
    else {
        return unsequenced;
    };
    if env
        .submit_raw(&hw_types::canon::to_bytes(&envelope))
        .is_err()
    {
        return unsequenced;
    }
    let polls = env.config().demo.max_scenario_secs.saturating_mul(1000);
    for _ in 0..polls {
        wait(env);
        if let Some((outcome, _, _)) = quantum_day_outcome(env, nonce) {
            return outcome;
        }
    }
    unsequenced
}
