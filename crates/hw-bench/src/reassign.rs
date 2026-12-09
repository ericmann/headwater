// SPDX-License-Identifier: Apache-2.0

//! Reassignment round trips from `coop` to `main` (SPEC 6.7): contracts are issued on
//! `coop`, the participant is asked to move each of them, and each move is timed from the
//! request that submits the unassign until the assign is seen accepted. Both ends of a
//! latency are read from this process's wall clock; record times of two domains are never
//! compared (SPEC 3.21).

use crate::model::ReassignRow;
use crate::sweeps::{
    BUSY_PAUSE_MS, LOAD_AMOUNT, READY_TIMEOUT_SECS, REASSIGN_IN_FLIGHT, REASSIGN_POLL_MS,
};
use hw_cli::client::{ApiError, CommandRequest, HttpParticipant, ParticipantApi};
use hw_cli::commands::Waiting;
use hw_cli::network::{LinkRequest, Network, link};
use hw_contracts::iou::IouArgs;
use hw_crypto::random::os_random;
use hw_participant::LaneRequest;
use hw_types::config::Config;
use hw_types::ids::{ContractId, PartyId};
use hw_types::records::{Command, Inbound};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The source and target of the measured moves.
pub const SOURCE: &str = "coop";
pub const TARGET: &str = "main";
/// The row's name in the results.
pub const ROUTE: &str = "coop-main";

/// What the measurement drives: one participant following both domains.
pub trait ReassignRig {
    fn participant(&mut self) -> &mut dyn ParticipantApi;
    /// Make the two domains record each other.
    fn link(&mut self) -> Result<(), String>;
    /// Let the network make progress between two looks.
    fn pause(&mut self);
}

/// The compose topology: the participant over HTTP, and the sequencers and governance
/// keys the links are recorded with.
pub struct HttpRig {
    participant: HttpParticipant,
    network: Network,
    threshold: u32,
}

impl HttpRig {
    pub fn new(
        participant_url: &str,
        network: &str,
        governance: PathBuf,
        config: &Config,
    ) -> Result<HttpRig, String> {
        let timeout = hw_cli::commands::http_timeout(config);
        Ok(HttpRig {
            participant: HttpParticipant::new(participant_url, timeout),
            network: Network::new(network, governance, timeout).map_err(|e| e.to_string())?,
            threshold: config.governance.threshold,
        })
    }
}

impl ReassignRig for HttpRig {
    fn participant(&mut self) -> &mut dyn ParticipantApi {
        &mut self.participant
    }

    fn link(&mut self) -> Result<(), String> {
        let signers: Vec<u32> = (0..self.threshold).collect();
        for (domain, peer) in [(SOURCE, TARGET), (TARGET, SOURCE)] {
            let mut nonce = [0u8; 16];
            os_random(&mut nonce);
            let mut sleep = || std::thread::sleep(Duration::from_millis(REASSIGN_POLL_MS));
            let mut waiting = Waiting {
                pause: &mut sleep,
                polls: READY_TIMEOUT_SECS.saturating_mul(1000) / REASSIGN_POLL_MS.max(1),
            };
            let request = LinkRequest {
                domain,
                peer,
                inbound: Inbound::Any,
                active: true,
                signers: &signers,
                nonce,
            };
            link(&self.network, &request, &mut waiting, &mut Vec::new())
                .map_err(|e| format!("link {domain} to {peer}: {e}"))?;
        }
        Ok(())
    }

    fn pause(&mut self) {
        std::thread::sleep(Duration::from_millis(REASSIGN_POLL_MS));
    }
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn on<'a>(
    rig: &'a mut dyn ReassignRig,
    domain: &str,
) -> Result<&'a mut dyn ParticipantApi, String> {
    let api = rig.participant();
    api.select_domain(Some(domain)).map_err(text)?;
    Ok(api)
}

/// A deadline that moves on whenever something happens.
struct Patience(Instant);

impl Patience {
    fn new() -> Patience {
        Patience(Instant::now() + Duration::from_secs(READY_TIMEOUT_SECS))
    }

    fn check(&self, what: &str) -> Result<(), String> {
        if Instant::now() > self.0 {
            return Err(format!("{what} did not happen in time"));
        }
        Ok(())
    }
}

/// One party known on both domains, with open lanes on each.
fn prepare(rig: &mut dyn ReassignRig, config: &Config) -> Result<PartyId, String> {
    let api = on(rig, SOURCE)?;
    let party = api.create_party("bench").map_err(text)?;
    let registration = api.registration(party).map_err(text)?;
    on(rig, TARGET)?
        .relay_registration(&registration)
        .map_err(text)?;
    let lanes = config.lane.lanes_per_party;
    for domain in [SOURCE, TARGET] {
        let request = LaneRequest {
            count: lanes,
            ..LaneRequest::default()
        };
        on(rig, domain)?
            .create_lanes(party, &request)
            .map_err(text)?;
    }
    let patience = Patience::new();
    for domain in [SOURCE, TARGET] {
        loop {
            let listing = on(rig, domain)?.lanes(party).map_err(text)?;
            let open = listing.lanes.iter().filter(|l| l.status == "open").count();
            if open >= lanes as usize {
                break;
            }
            patience.check("the lanes opening")?;
            rig.pause();
        }
    }
    Ok(party)
}

/// `count` `Iou`s on the source, issued by and to `party`, once all of them are active.
fn issue(rig: &mut dyn ReassignRig, party: PartyId, count: u64) -> Result<Vec<ContractId>, String> {
    let command = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: party,
            owner: party,
            amount: LOAD_AMOUNT,
        }
        .to_bytes(),
    };
    let mut patience = Patience::new();
    let mut sent = 0;
    while sent < count {
        match on(rig, SOURCE)?.submit_command(&CommandRequest::new(party, command.clone())) {
            Ok(_) => {
                sent += 1;
                patience = Patience::new();
            }
            Err(ApiError::Busy) => {
                patience.check("a lane becoming free")?;
                std::thread::sleep(Duration::from_millis(BUSY_PAUSE_MS));
                rig.pause();
            }
            Err(e) => return Err(text(e)),
        }
    }
    let patience = Patience::new();
    loop {
        let held = on(rig, SOURCE)?
            .contracts(Some("Iou"), Some(party))
            .map_err(text)?;
        if held.len() as u64 >= count {
            return Ok(held.into_iter().map(|c| c.id).collect());
        }
        patience.check("the contracts becoming active")?;
        rig.pause();
    }
}

fn percentile(sorted: &[Duration], percent: usize) -> f64 {
    let rank = (sorted.len() * percent).div_ceil(100);
    sorted
        .get(rank.clamp(1, sorted.len().max(1)) - 1)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Move `count` contracts, at most `sweeps::REASSIGN_IN_FLIGHT` at once.
pub fn measure(
    rig: &mut dyn ReassignRig,
    config: &Config,
    count: u64,
) -> Result<ReassignRow, String> {
    if count == 0 {
        return Err("no reassignment to measure".to_string());
    }
    rig.link()?;
    let party = prepare(rig, config)?;
    let mut waiting: VecDeque<ContractId> = issue(rig, party, count)?.into();
    let mut moving: BTreeMap<u64, Instant> = BTreeMap::new();
    let mut latencies = Vec::new();
    let started = Instant::now();
    let mut finished = started;
    let mut patience = Patience::new();
    while !waiting.is_empty() || !moving.is_empty() {
        while moving.len() < REASSIGN_IN_FLIGHT {
            let Some(contract) = waiting.pop_front() else {
                break;
            };
            let at = Instant::now();
            let entry = rig
                .participant()
                .reassign(contract, SOURCE, TARGET, party)
                .map_err(text)?;
            moving.insert(entry.local_id, at);
        }
        rig.pause();
        let journal = on(rig, SOURCE)?.reassignments().map_err(text)?.journal;
        let seen = Instant::now();
        for entry in journal {
            if !moving.contains_key(&entry.local_id) {
                continue;
            }
            match (entry.state.as_str(), entry.code) {
                ("Assigned", _) => {
                    if let Some(at) = moving.remove(&entry.local_id) {
                        latencies.push(seen - at);
                        finished = seen;
                        patience = Patience::new();
                    }
                }
                ("Started", _) | ("Unassigned", None) => {}
                (state, code) => {
                    return Err(format!(
                        "a reassignment stopped in {state} {}",
                        code.map_or("", |c| c.as_str())
                    ));
                }
            }
        }
        patience.check("a reassignment finishing")?;
    }
    latencies.sort();
    let elapsed = (finished - started).as_secs_f64();
    Ok(ReassignRow {
        route: ROUTE.to_string(),
        count: latencies.len() as u64,
        in_flight: REASSIGN_IN_FLIGHT as u64,
        batch_interval_ms: config.batch.interval_ms,
        round_trips_per_second: if elapsed > 0.0 {
            latencies.len() as f64 / elapsed
        } else {
            0.0
        },
        p50_ms: percentile(&latencies, 50),
        p99_ms: percentile(&latencies, 99),
    })
}
