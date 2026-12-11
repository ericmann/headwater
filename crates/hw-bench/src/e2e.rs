// SPDX-License-Identifier: Apache-2.0

//! Measurements 4 and 5, and the observed re-anchor count of 7: a closed-loop load
//! generator over the participant API and a follower of the batch feed. Written
//! against traits so a test can run it over in-process participants.
//!
//! Every mode goes through `drive`. A mode supplies how an authorization is built and
//! checked (`LaneChoice`) and nothing about concurrency (`Driver`). The rows compare only
//! when each mode starts from the same ledger, so `scripts/bench.sh` gives each one a
//! fresh topology (`docs/bench/e2e-parity.md`).

use crate::model::{
    Driver, E2eRow, LaneSweepRow, MODE_CNSA_P384, MODE_CNSA_STATIC_MLDSA87, MODE_DIRECT_ECDSA,
    MODE_DIRECT_MLDSA44, MODE_HEADWATER_ED25519, MODE_HEADWATER_P256, PROFILE_CNSA,
};
use crate::sweeps::{
    BUSY_PAUSE_MS, FEED_WAIT_MS, FOLLOW_PAUSE_MS, LOAD_AMOUNT, READY_POLL_MS, READY_TIMEOUT_SECS,
    SCHEDULE,
};
use hw_cli::client::{ApiError, CommandRequest, ParticipantApi};
use hw_contracts::iou::IouArgs;
use hw_participant::{LaneKind, LaneRequest};
use hw_types::alg::AlgId;
use hw_types::batch::{Batch, decode_batches};
use hw_types::config::Config;
use hw_types::ids::{PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use std::collections::BTreeMap;
use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The four modes that run end to end, with their lane algorithm and kind.
pub const E2E_MODES: [&str; 4] = [
    MODE_HEADWATER_P256,
    MODE_HEADWATER_ED25519,
    MODE_DIRECT_ECDSA,
    MODE_DIRECT_MLDSA44,
];

/// The two modes of a `cnsa` domain: `p384` `Chain` lanes and `ml-dsa-87` `Static` lanes.
pub const CNSA_E2E_MODES: [&str; 2] = [MODE_CNSA_P384, MODE_CNSA_STATIC_MLDSA87];

/// Whether `mode` runs against a `cnsa` domain.
pub fn is_cnsa_mode(mode: &str) -> bool {
    CNSA_E2E_MODES.contains(&mode)
}

/// A participant the generator can drive from its own thread.
pub type Participant = Box<dyn ParticipantApi + Send>;

/// The ordering service's batch feed, as the follower reads it.
pub trait BatchFeed: Send {
    /// The height of the last published batch.
    fn height(&mut self) -> Result<u64, String>;
    /// Batches with height at or above `from`; may wait briefly for new ones.
    fn batches(&mut self, from: u64) -> Result<Vec<Batch>, String>;
}

/// The feed over HTTP.
pub struct HttpFeed {
    base: String,
    agent: ureq::Agent,
}

impl HttpFeed {
    pub fn new(base: &str) -> HttpFeed {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        HttpFeed {
            base: base.trim_end_matches('/').to_string(),
            agent,
        }
    }

    fn get(&self, path: &str) -> Result<Vec<u8>, String> {
        let mut resp = self
            .agent
            .get(format!("{}{}", self.base, path))
            .call()
            .map_err(|e| e.to_string())?;
        if resp.status().as_u16() != 200 {
            return Err(format!("{path}: status {}", resp.status().as_u16()));
        }
        resp.body_mut()
            .with_config()
            .limit(u64::MAX)
            .read_to_vec()
            .map_err(|e| e.to_string())
    }
}

impl BatchFeed for HttpFeed {
    fn height(&mut self) -> Result<u64, String> {
        let body = self.get("/v1/health")?;
        let text = String::from_utf8_lossy(&body);
        // The body is `{"height":N}`.
        text.split(|c: char| !c.is_ascii_digit())
            .find_map(|t| t.parse::<u64>().ok())
            .ok_or_else(|| format!("no height in {text}"))
    }

    fn batches(&mut self, from: u64) -> Result<Vec<Batch>, String> {
        let body = self.get(&format!("/v1/batches?from={from}&wait_ms={FEED_WAIT_MS}"))?;
        decode_batches(&body, u32::MAX).map_err(|e| format!("{e:?}"))
    }
}

/// What the generator runs against.
pub struct Rig {
    pub participants: Vec<Participant>,
    pub feed: Box<dyn BatchFeed>,
}

/// How long to warm up and how long to measure.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub warmup: Duration,
    pub measure: Duration,
}

impl Timing {
    pub fn from_config(config: &Config) -> Timing {
        Timing {
            warmup: Duration::from_secs(config.bench.warmup_secs),
            measure: Duration::from_secs(config.bench.duration_secs),
        }
    }
}

/// All that distinguishes one mode from another: the lane that builds an authorization,
/// which fixes how the ledger checks it.
#[derive(Clone, Copy, Debug)]
pub struct LaneChoice {
    pub alg: AlgId,
    pub kind: LaneKind,
}

/// The lane of a mode.
pub fn mode_lane(mode: &str) -> Result<LaneChoice, String> {
    let (alg, kind) = match mode {
        MODE_HEADWATER_P256 => (AlgId::P256, LaneKind::Chain),
        MODE_HEADWATER_ED25519 => (AlgId::Ed25519, LaneKind::Chain),
        MODE_DIRECT_ECDSA => (AlgId::P256, LaneKind::Static),
        MODE_DIRECT_MLDSA44 => (AlgId::MlDsa44, LaneKind::Static),
        MODE_CNSA_P384 => (AlgId::P384, LaneKind::Chain),
        MODE_CNSA_STATIC_MLDSA87 => (AlgId::StaticMlDsa87, LaneKind::Static),
        other => return Err(format!("{other} does not run end to end")),
    };
    Ok(LaneChoice { alg, kind })
}

/// The driver's parameters for `lanes` lanes per party over `participants` participants.
/// Nothing here depends on the mode.
pub fn driver(config: &Config, participants: usize, lanes: u32) -> Driver {
    let parties = u64::from(config.bench.parties.max(1));
    Driver {
        client_tasks: parties.min(participants as u64),
        in_flight_per_party: u64::from(lanes) * u64::from(config.lane.pipeline_depth),
        lanes_per_party: u64::from(lanes),
        parties,
        schedule: SCHEDULE.to_string(),
    }
}

fn kind_name(kind: LaneKind) -> &'static str {
    match kind {
        LaneKind::Chain => "chain",
        LaneKind::Static => "static",
    }
}

fn iou_create(party: PartyId) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: party,
            owner: party,
            amount: LOAD_AMOUNT,
        }
        .to_bytes(),
    }
}

/// One published submission: when the follower saw its batch, and whether it was accepted.
struct Published {
    at: Instant,
    accepted: bool,
}

/// The outcome of one closed-loop run.
struct Load {
    driver: Driver,
    parties: u64,
    accepted_in_window: u64,
    latencies_micros: Vec<u128>,
    reanchors: u64,
}

fn percentile(sorted: &[u128], p: f64) -> u128 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (p * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

fn millis(micros: u128) -> f64 {
    micros as f64 / 1000.0
}

/// Create `parties` parties across the participants, each with `lanes` lanes as `lane`
/// says, and wait until every lane is open.
fn prepare(
    rig: &mut Rig,
    parties: u32,
    lanes: u32,
    lane: LaneChoice,
) -> Result<Vec<(usize, PartyId)>, String> {
    let n = rig.participants.len();
    if n == 0 {
        return Err("no participants".to_string());
    }
    let mut out = Vec::new();
    for i in 0..parties as usize {
        let host = i % n;
        let api = &mut rig.participants[host];
        let party = api.create_party("bench").map_err(|e| e.to_string())?;
        api.create_lanes(
            party,
            &LaneRequest {
                count: lanes,
                alg: Some(lane.alg),
                kind: Some(lane.kind),
                ..LaneRequest::default()
            },
        )
        .map_err(|e| e.to_string())?;
        out.push((host, party));
    }
    let deadline = Instant::now() + Duration::from_secs(READY_TIMEOUT_SECS);
    for (host, party) in &out {
        loop {
            let listing = rig.participants[*host]
                .lanes(*party)
                .map_err(|e| e.to_string())?;
            let open = listing
                .lanes
                .iter()
                .filter(|l| l.kind == kind_name(lane.kind) && l.status == "open")
                .count();
            if open >= lanes as usize {
                break;
            }
            if Instant::now() > deadline {
                return Err("the lanes did not open in time".to_string());
            }
            std::thread::sleep(Duration::from_millis(READY_POLL_MS));
        }
    }
    Ok(out)
}

/// The one load generator: closed-loop `Iou` creates for the warm-up and the measured
/// window, following the batch feed to learn when each submission was published.
fn drive(
    rig: &mut Rig,
    config: &Config,
    lane: LaneChoice,
    lanes: u32,
    timing: Timing,
    start: Option<&Barrier>,
) -> Result<Load, String> {
    let driver = driver(config, rig.participants.len(), lanes);
    let prepared = prepare(rig, config.bench.parties.max(1), lanes, lane);
    // Others wait here too, so a failed preparation still has to arrive.
    if let Some(start) = start {
        start.wait();
    }
    let parties = prepared?;
    let start_height = rig.feed.height()?;
    let stop_following = AtomicBool::new(false);
    let started = Instant::now();
    let window = (
        started + timing.warmup,
        started + timing.warmup + timing.measure,
    );
    let drain = Duration::from_millis(
        config
            .submit
            .max_sequencing_ms
            .saturating_add(config.batch.interval_ms)
            .saturating_mul(2),
    );

    let Rig { participants, feed } = rig;
    // Each worker owns one participant and the parties hosted on it.
    let mut by_host: BTreeMap<usize, Vec<PartyId>> = BTreeMap::new();
    for (host, party) in &parties {
        by_host.entry(*host).or_default().push(*party);
    }
    let sent: Vec<Vec<(SubmissionId, Instant)>>;
    let published: BTreeMap<SubmissionId, Published>;
    {
        let stop = &stop_following;
        let end = window.1;
        let (sent_all, published_all) = std::thread::scope(|scope| -> Result<_, String> {
            let follower = scope.spawn(
                move || -> Result<BTreeMap<SubmissionId, Published>, String> {
                    let mut seen = BTreeMap::new();
                    let mut next = start_height + 1;
                    while !stop.load(Ordering::SeqCst) {
                        let batches = feed.batches(next)?;
                        let at = Instant::now();
                        if batches.is_empty() {
                            std::thread::sleep(Duration::from_millis(FOLLOW_PAUSE_MS));
                        }
                        for b in &batches {
                            for e in &b.entries {
                                if let Envelope::Submission(s) = &e.envelope {
                                    seen.insert(
                                        s.submission_id,
                                        Published {
                                            at,
                                            accepted: e.outcome == 0,
                                        },
                                    );
                                }
                            }
                            next = next.max(b.header.height + 1);
                        }
                    }
                    Ok(seen)
                },
            );
            let mut workers = Vec::new();
            for (host, api) in participants.iter_mut().enumerate() {
                let Some(mine) = by_host.get(&host).cloned() else {
                    continue;
                };
                workers.push(scope.spawn(
                    move || -> Result<Vec<(SubmissionId, Instant)>, String> {
                        let mut sent = Vec::new();
                        while Instant::now() < end {
                            for party in &mine {
                                let at = Instant::now();
                                match api.submit_command(&CommandRequest::new(
                                    *party,
                                    iou_create(*party),
                                )) {
                                    Ok(sid) => sent.push((sid, at)),
                                    Err(ApiError::Busy) => {
                                        std::thread::sleep(Duration::from_millis(BUSY_PAUSE_MS));
                                    }
                                    Err(e) => return Err(e.to_string()),
                                }
                            }
                        }
                        Ok(sent)
                    },
                ));
            }
            let mut sent_all = Vec::new();
            let mut failure = None;
            for w in workers {
                match w.join().map_err(|_| "a worker panicked".to_string())? {
                    Ok(s) => sent_all.push(s),
                    Err(e) => failure = Some(e),
                }
            }
            // Let what is still in flight be published before the follower stops.
            std::thread::sleep(drain);
            stop.store(true, Ordering::SeqCst);
            let seen = follower
                .join()
                .map_err(|_| "the follower panicked".to_string())??;
            match failure {
                Some(e) => Err(e),
                None => Ok((sent_all, seen)),
            }
        })?;
        sent = sent_all;
        published = published_all;
    }

    let mut accepted_in_window = 0u64;
    let mut latencies = Vec::new();
    for (sid, sent_at) in sent.iter().flatten() {
        let Some(p) = published.get(sid) else {
            continue;
        };
        if p.at >= window.0 && p.at <= window.1 {
            if p.accepted {
                accepted_in_window += 1;
            }
            latencies.push(p.at.saturating_duration_since(*sent_at).as_micros());
        }
    }
    latencies.sort_unstable();
    let mut reanchors = 0;
    for (host, party) in &parties {
        reanchors += rig.participants[*host]
            .lanes(*party)
            .map_err(|e| e.to_string())?
            .reanchors;
    }
    Ok(Load {
        driver,
        parties: parties.len() as u64,
        accepted_in_window,
        latencies_micros: latencies,
        reanchors,
    })
}

/// Measurement 4 for one mode.
pub fn run_mode(
    rig: &mut Rig,
    config: &Config,
    mode: &str,
    timing: Timing,
) -> Result<E2eRow, String> {
    measure_mode(rig, config, mode, timing, None)
}

/// `run_mode` that begins its load only when every holder of `start` is ready, for
/// domains driven at the same time. The driver and its parameters are the same.
pub fn run_mode_together(
    rig: &mut Rig,
    config: &Config,
    mode: &str,
    timing: Timing,
    start: &Barrier,
) -> Result<E2eRow, String> {
    measure_mode(rig, config, mode, timing, Some(start))
}

fn measure_mode(
    rig: &mut Rig,
    config: &Config,
    mode: &str,
    timing: Timing,
    start: Option<&Barrier>,
) -> Result<E2eRow, String> {
    let lane = mode_lane(mode)?;
    let load = drive(
        rig,
        config,
        lane,
        config.lane.lanes_per_party,
        timing,
        start,
    )?;
    let secs = timing.measure.as_secs_f64().max(f64::MIN_POSITIVE);
    Ok(E2eRow {
        profile: is_cnsa_mode(mode).then(|| PROFILE_CNSA.to_string()),
        driver: Some(load.driver),
        mode: mode.to_string(),
        parties: load.parties,
        duration_secs: timing.measure.as_secs(),
        accepted: load.accepted_in_window,
        tps: load.accepted_in_window as f64 / secs,
        p50_ms: millis(percentile(&load.latencies_micros, 0.5)),
        p99_ms: millis(percentile(&load.latencies_micros, 0.99)),
    })
}

/// Measurement 4 for the four modes, on the one topology the rig points at.
pub fn run_e2e(rig: &mut Rig, config: &Config, timing: Timing) -> Result<Vec<E2eRow>, String> {
    E2E_MODES
        .iter()
        .map(|m| run_mode(rig, config, m, timing))
        .collect()
}

/// Measurement 4 for the two lanes of a `cnsa` domain, on the one topology the rig points at.
pub fn run_e2e_cnsa(rig: &mut Rig, config: &Config, timing: Timing) -> Result<Vec<E2eRow>, String> {
    CNSA_E2E_MODES
        .iter()
        .map(|m| run_mode(rig, config, m, timing))
        .collect()
}

/// Measurement 5 (and the re-anchor count of 7): `headwater-p256` throughput per party
/// for each lane count in `bench.lane_sweep`.
pub fn run_lane_sweep(
    rig: &mut Rig,
    config: &Config,
    timing: Timing,
) -> Result<Vec<LaneSweepRow>, String> {
    let lane = mode_lane(MODE_HEADWATER_P256)?;
    let secs = timing.measure.as_secs_f64().max(f64::MIN_POSITIVE);
    let mut rows = Vec::new();
    for lanes in &config.bench.lane_sweep {
        let load = drive(rig, config, lane, *lanes, timing, None)?;
        rows.push(LaneSweepRow {
            mode: MODE_HEADWATER_P256.to_string(),
            lanes: u64::from(*lanes),
            tps_per_party: load.accepted_in_window as f64 / secs / load.parties.max(1) as f64,
            reanchors: load.reanchors,
        });
    }
    Ok(rows)
}
