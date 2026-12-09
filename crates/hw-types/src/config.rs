// SPDX-License-Identifier: Apache-2.0

//! `Config`: every tunable of SPEC section 5, with its compiled default. This file is
//! the only place those numbers may appear as literals. The crate is pure: callers read
//! files and the environment and hand strings in.

use serde::Deserialize;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// A TOML document that does not parse, or has an unknown key or a wrongly typed value.
    Toml(String),
    UnknownKey(String),
    BadValue {
        key: String,
        value: String,
    },
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Toml(e) => write!(f, "config: {e}"),
            ConfigError::UnknownKey(k) => write!(f, "config: unknown key {k}"),
            ConfigError::BadValue { key, value } => {
                write!(f, "config: bad value {value:?} for {key}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Algs {
    pub root: String,
    pub lane: String,
    pub static_lane: String,
}

impl Default for Algs {
    fn default() -> Self {
        Self {
            root: "slh-dsa-sha2-128s".into(),
            lane: "p256".into(),
            static_lane: "ml-dsa-44".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Batch {
    pub interval_ms: u64,
    pub max_entries: u32,
}

impl Default for Batch {
    fn default() -> Self {
        Self {
            interval_ms: 50,
            max_entries: 2000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lane {
    pub pipeline_depth: u32,
    pub max_uses: u64,
    pub ttl_secs: u64,
    pub lanes_per_party: u32,
}

impl Default for Lane {
    fn default() -> Self {
        Self {
            pipeline_depth: 8,
            max_uses: 10000,
            ttl_secs: 3600,
            lanes_per_party: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Submit {
    pub max_sequencing_ms: u64,
    pub sealed: bool,
}

impl Default for Submit {
    fn default() -> Self {
        Self {
            max_sequencing_ms: 2000,
            sealed: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Governance {
    pub members: u32,
    pub threshold: u32,
}

impl Default for Governance {
    fn default() -> Self {
        Self {
            members: 3,
            threshold: 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuantumDayCfg {
    pub min_notice_ms: u64,
}

impl Default for QuantumDayCfg {
    fn default() -> Self {
        Self {
            min_notice_ms: 1000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub max_record_bytes: u32,
    pub max_authorizations: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_record_bytes: 65536,
            max_authorizations: 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Demo {
    pub max_scenario_secs: u64,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            max_scenario_secs: 60,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Adversary {
    pub tau_ms: u64,
    pub escrow: bool,
}

impl Default for Adversary {
    fn default() -> Self {
        Self {
            tau_ms: 200,
            escrow: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bench {
    pub duration_secs: u64,
    pub warmup_secs: u64,
    pub parties: u32,
    pub lane_sweep: Vec<u32>,
    pub target_tps: u64,
    pub allow_classical_static: bool,
    /// A throughput measurement passes at this fraction of its committed baseline, in
    /// parts per million. ASSUMPTION: tuned in P3-08.
    pub floor_ratio_ppm: u32,
    /// Domain counts for the scaling measurement.
    pub domain_sweep: Vec<u32>,
    /// Round trips per reassignment measurement. Tuned: docs/tuning/reassign-count.md.
    pub reassign_count: u64,
}

impl Default for Bench {
    fn default() -> Self {
        Self {
            duration_secs: 30,
            warmup_secs: 5,
            parties: 3,
            lane_sweep: vec![1, 2, 4, 8, 16],
            target_tps: 10000,
            allow_classical_static: false,
            floor_ratio_ppm: 250000,
            domain_sweep: vec![1, 2, 3],
            reassign_count: 400,
        }
    }
}

/// The deterministic simulation (`hw-sim`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sim {
    /// Workload steps per seed.
    pub steps: u64,
    pub parties: u32,
    /// Chance per step of an injected fault, in parts per million. ASSUMPTION: tuned
    /// in P2-14.
    pub fault_rate_ppm: u32,
    /// Seeds `soak.sh` runs by default. ASSUMPTION: tuned in P2-14.
    pub soak_seeds: u64,
    /// Domains in a simulated network.
    pub domains: u32,
}

impl Default for Sim {
    fn default() -> Self {
        Self {
            steps: 2000,
            parties: 4,
            fault_rate_ppm: 20000,
            soak_seeds: 10,
            domains: 3,
        }
    }
}

/// The domain a sequencer is.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Domain {
    /// The `domain_label` written into genesis.
    pub label: String,
}

impl Default for Domain {
    fn default() -> Self {
        Self {
            label: "headwater".into(),
        }
    }
}

/// What a participant follows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Participant {
    /// Comma-separated `label=url` pairs. Empty means the one domain at the
    /// sequencer URL.
    pub domains: String,
}

/// Domain links.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Link {
    /// The inbound policy a link is written with when none is given: `any` or
    /// `pq-only`.
    #[serde(deserialize_with = "inbound_value")]
    pub inbound: String,
}

/// The values `link.inbound` takes.
const INBOUND_VALUES: [&str; 2] = ["any", "pq-only"];

fn inbound_value<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = String::deserialize(d)?;
    if INBOUND_VALUES.contains(&v.as_str()) {
        Ok(v)
    } else {
        Err(serde::de::Error::custom("link.inbound is any or pq-only"))
    }
}

impl Default for Link {
    fn default() -> Self {
        Self {
            inbound: INBOUND_VALUES[0].into(),
        }
    }
}

/// The reassignment orchestrator.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reassign {
    /// How long to wait for an unassign to appear in a batch before the reassignment
    /// is reported as pending, in milliseconds. ASSUMPTION: tuned in P3-06.
    pub wait_ms: u64,
}

impl Default for Reassign {
    fn default() -> Self {
        Self { wait_ms: 5000 }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub algs: Algs,
    pub batch: Batch,
    pub lane: Lane,
    pub submit: Submit,
    pub governance: Governance,
    pub quantum_day: QuantumDayCfg,
    pub limits: Limits,
    pub demo: Demo,
    pub adversary: Adversary,
    pub bench: Bench,
    pub sim: Sim,
    pub domain: Domain,
    pub participant: Participant,
    pub link: Link,
    pub reassign: Reassign,
}

fn parse<T: FromStr>(key: &str, value: &str) -> Result<T, ConfigError> {
    value.trim().parse().map_err(|_| ConfigError::BadValue {
        key: key.to_string(),
        value: value.to_string(),
    })
}

fn parse_list(key: &str, value: &str) -> Result<Vec<u32>, ConfigError> {
    value.split(',').map(|part| parse(key, part)).collect()
}

fn join(list: &[u32]) -> String {
    list.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_bool(key: &str, value: &str) -> Result<bool, ConfigError> {
    match value.trim() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(ConfigError::BadValue {
            key: key.to_string(),
            value: value.to_string(),
        }),
    }
}

impl Config {
    /// Every dotted key.
    pub const KEYS: &'static [&'static str] = &[
        "algs.root",
        "algs.lane",
        "algs.static_lane",
        "batch.interval_ms",
        "batch.max_entries",
        "lane.pipeline_depth",
        "lane.max_uses",
        "lane.ttl_secs",
        "lane.lanes_per_party",
        "submit.max_sequencing_ms",
        "submit.sealed",
        "governance.members",
        "governance.threshold",
        "quantum_day.min_notice_ms",
        "limits.max_record_bytes",
        "limits.max_authorizations",
        "demo.max_scenario_secs",
        "adversary.tau_ms",
        "adversary.escrow",
        "bench.duration_secs",
        "bench.warmup_secs",
        "bench.parties",
        "bench.lane_sweep",
        "bench.target_tps",
        "bench.allow_classical_static",
        "bench.floor_ratio_ppm",
        "sim.steps",
        "sim.parties",
        "sim.fault_rate_ppm",
        "sim.soak_seeds",
        "domain.label",
        "participant.domains",
        "link.inbound",
        "reassign.wait_ms",
        "bench.domain_sweep",
        "bench.reassign_count",
        "sim.domains",
    ];

    /// Parse a TOML document. Missing keys keep their defaults; unknown keys are an error.
    pub fn from_toml_str(s: &str) -> Result<Config, ConfigError> {
        toml::from_str(s).map_err(|e| ConfigError::Toml(e.to_string()))
    }

    /// The value of a dotted key as a string (`lane_sweep` as comma-separated integers).
    pub fn get(&self, key: &str) -> Option<String> {
        let v = match key {
            "algs.root" => self.algs.root.clone(),
            "algs.lane" => self.algs.lane.clone(),
            "algs.static_lane" => self.algs.static_lane.clone(),
            "batch.interval_ms" => self.batch.interval_ms.to_string(),
            "batch.max_entries" => self.batch.max_entries.to_string(),
            "lane.pipeline_depth" => self.lane.pipeline_depth.to_string(),
            "lane.max_uses" => self.lane.max_uses.to_string(),
            "lane.ttl_secs" => self.lane.ttl_secs.to_string(),
            "lane.lanes_per_party" => self.lane.lanes_per_party.to_string(),
            "submit.max_sequencing_ms" => self.submit.max_sequencing_ms.to_string(),
            "submit.sealed" => self.submit.sealed.to_string(),
            "governance.members" => self.governance.members.to_string(),
            "governance.threshold" => self.governance.threshold.to_string(),
            "quantum_day.min_notice_ms" => self.quantum_day.min_notice_ms.to_string(),
            "limits.max_record_bytes" => self.limits.max_record_bytes.to_string(),
            "limits.max_authorizations" => self.limits.max_authorizations.to_string(),
            "demo.max_scenario_secs" => self.demo.max_scenario_secs.to_string(),
            "adversary.tau_ms" => self.adversary.tau_ms.to_string(),
            "adversary.escrow" => self.adversary.escrow.to_string(),
            "bench.duration_secs" => self.bench.duration_secs.to_string(),
            "bench.warmup_secs" => self.bench.warmup_secs.to_string(),
            "bench.parties" => self.bench.parties.to_string(),
            "bench.lane_sweep" => join(&self.bench.lane_sweep),
            "bench.target_tps" => self.bench.target_tps.to_string(),
            "bench.allow_classical_static" => self.bench.allow_classical_static.to_string(),
            "bench.floor_ratio_ppm" => self.bench.floor_ratio_ppm.to_string(),
            "sim.steps" => self.sim.steps.to_string(),
            "sim.parties" => self.sim.parties.to_string(),
            "sim.fault_rate_ppm" => self.sim.fault_rate_ppm.to_string(),
            "sim.soak_seeds" => self.sim.soak_seeds.to_string(),
            "domain.label" => self.domain.label.clone(),
            "participant.domains" => self.participant.domains.clone(),
            "link.inbound" => self.link.inbound.clone(),
            "reassign.wait_ms" => self.reassign.wait_ms.to_string(),
            "bench.domain_sweep" => join(&self.bench.domain_sweep),
            "bench.reassign_count" => self.bench.reassign_count.to_string(),
            "sim.domains" => self.sim.domains.to_string(),
            _ => return None,
        };
        Some(v)
    }

    /// Set a dotted key from a string. An empty value is ignored and returns `Ok`.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        if !Self::KEYS.contains(&key) {
            return Err(ConfigError::UnknownKey(key.to_string()));
        }
        if value.is_empty() {
            return Ok(());
        }
        match key {
            "algs.root" => self.algs.root = value.to_string(),
            "algs.lane" => self.algs.lane = value.to_string(),
            "algs.static_lane" => self.algs.static_lane = value.to_string(),
            "batch.interval_ms" => self.batch.interval_ms = parse(key, value)?,
            "batch.max_entries" => self.batch.max_entries = parse(key, value)?,
            "lane.pipeline_depth" => self.lane.pipeline_depth = parse(key, value)?,
            "lane.max_uses" => self.lane.max_uses = parse(key, value)?,
            "lane.ttl_secs" => self.lane.ttl_secs = parse(key, value)?,
            "lane.lanes_per_party" => self.lane.lanes_per_party = parse(key, value)?,
            "submit.max_sequencing_ms" => self.submit.max_sequencing_ms = parse(key, value)?,
            "submit.sealed" => self.submit.sealed = parse_bool(key, value)?,
            "governance.members" => self.governance.members = parse(key, value)?,
            "governance.threshold" => self.governance.threshold = parse(key, value)?,
            "quantum_day.min_notice_ms" => self.quantum_day.min_notice_ms = parse(key, value)?,
            "limits.max_record_bytes" => self.limits.max_record_bytes = parse(key, value)?,
            "limits.max_authorizations" => self.limits.max_authorizations = parse(key, value)?,
            "demo.max_scenario_secs" => self.demo.max_scenario_secs = parse(key, value)?,
            "adversary.tau_ms" => self.adversary.tau_ms = parse(key, value)?,
            "adversary.escrow" => self.adversary.escrow = parse_bool(key, value)?,
            "bench.duration_secs" => self.bench.duration_secs = parse(key, value)?,
            "bench.warmup_secs" => self.bench.warmup_secs = parse(key, value)?,
            "bench.parties" => self.bench.parties = parse(key, value)?,
            "bench.lane_sweep" => self.bench.lane_sweep = parse_list(key, value)?,
            "bench.target_tps" => self.bench.target_tps = parse(key, value)?,
            "bench.allow_classical_static" => {
                self.bench.allow_classical_static = parse_bool(key, value)?
            }
            "bench.floor_ratio_ppm" => self.bench.floor_ratio_ppm = parse(key, value)?,
            "sim.steps" => self.sim.steps = parse(key, value)?,
            "sim.parties" => self.sim.parties = parse(key, value)?,
            "sim.fault_rate_ppm" => self.sim.fault_rate_ppm = parse(key, value)?,
            "sim.soak_seeds" => self.sim.soak_seeds = parse(key, value)?,
            "domain.label" => self.domain.label = value.to_string(),
            "participant.domains" => self.participant.domains = value.to_string(),
            "link.inbound" => {
                if !INBOUND_VALUES.contains(&value) {
                    return Err(ConfigError::BadValue {
                        key: key.to_string(),
                        value: value.to_string(),
                    });
                }
                self.link.inbound = value.to_string();
            }
            "reassign.wait_ms" => self.reassign.wait_ms = parse(key, value)?,
            "bench.domain_sweep" => self.bench.domain_sweep = parse_list(key, value)?,
            "bench.reassign_count" => self.bench.reassign_count = parse(key, value)?,
            "sim.domains" => self.sim.domains = parse(key, value)?,
            _ => return Err(ConfigError::UnknownKey(key.to_string())),
        }
        Ok(())
    }

    /// `HW_` plus the upper-case key with `.` as `_`.
    pub fn env_name(key: &str) -> String {
        format!("HW_{}", key.to_uppercase().replace('.', "_"))
    }

    /// The key for an `HW_*` name, if it names one.
    pub fn key_for_env(name: &str) -> Option<&'static str> {
        Self::KEYS
            .iter()
            .copied()
            .find(|k| Self::env_name(k) == name)
    }

    /// Apply `HW_*` name/value pairs. Names that map to no key are ignored (`HW_CONFIG`,
    /// `HW_DEBUG_QUEUE` and service variables share the prefix); empty values are ignored.
    pub fn apply_overrides(
        &mut self,
        pairs: impl Iterator<Item = (String, String)>,
    ) -> Result<(), ConfigError> {
        for (name, value) in pairs {
            if let Some(key) = Self::key_for_env(&name) {
                self.set(key, &value)?;
            }
        }
        Ok(())
    }
}
