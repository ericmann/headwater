// SPDX-License-Identifier: Apache-2.0

//! `Config`: every tunable of SPEC section 5, with its compiled default. This file is
//! the only place those numbers may appear as literals. The crate is pure: callers read
//! files and the environment and hand strings in.

use crate::alg::{AlgId, Profile, Role};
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
    /// `default` or `cnsa`: which profile the other `algs.*` and `genesis.*` defaults
    /// come from. Applied by `Config::with_profile`, never on its own.
    pub profile: String,
    pub ordering: String,
    pub governance: String,
    pub seal: String,
}

impl Default for Algs {
    fn default() -> Self {
        Self {
            root: "slh-dsa-sha2-128s".into(),
            lane: "p256".into(),
            static_lane: "ml-dsa-44".into(),
            profile: "default".into(),
            ordering: "ml-dsa-65".into(),
            governance: "ml-dsa-65".into(),
            seal: "x25519+ml-kem-768".into(),
        }
    }
}

/// What a sequencer writes into its genesis (PROTO 12): the version and, for version 2,
/// the accepted algorithms as comma-separated names.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GenesisCfg {
    pub version: u8,
    pub root_algs: String,
    pub chain_algs: String,
    pub static_algs: String,
}

impl Default for GenesisCfg {
    fn default() -> Self {
        Self {
            version: 1,
            root_algs: "slh-dsa-sha2-128s,ml-dsa-65".into(),
            chain_algs: "p256,ed25519".into(),
            static_algs: "ml-dsa-44".into(),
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
    pub genesis: GenesisCfg,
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

/// Every comma-separated name of `value` is a row of `role`; an empty value is an empty list.
fn check_names(key: &str, value: &str, role: Role) -> Result<(), ConfigError> {
    if value.trim().is_empty() {
        return Ok(());
    }
    for name in value.split(',') {
        if AlgId::by_role(role, name.trim()).is_none() {
            return Err(ConfigError::BadValue {
                key: key.to_string(),
                value: value.to_string(),
            });
        }
    }
    Ok(())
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
        "algs.profile",
        "algs.ordering",
        "algs.governance",
        "algs.seal",
        "genesis.version",
        "genesis.root_algs",
        "genesis.chain_algs",
        "genesis.static_algs",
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
            "algs.profile" => self.algs.profile.clone(),
            "algs.ordering" => self.algs.ordering.clone(),
            "algs.governance" => self.algs.governance.clone(),
            "algs.seal" => self.algs.seal.clone(),
            "genesis.version" => self.genesis.version.to_string(),
            "genesis.root_algs" => self.genesis.root_algs.clone(),
            "genesis.chain_algs" => self.genesis.chain_algs.clone(),
            "genesis.static_algs" => self.genesis.static_algs.clone(),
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
        self.set_value(key, value)
    }

    /// `set` for a value that may be empty: a list key then names no algorithm at all.
    fn set_value(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        let bad = || ConfigError::BadValue {
            key: key.to_string(),
            value: value.to_string(),
        };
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
            "algs.profile" => {
                Profile::from_name(value).ok_or_else(bad)?;
                self.algs.profile = value.to_string();
            }
            "algs.ordering" => {
                AlgId::by_role(Role::Ordering, value).ok_or_else(bad)?;
                self.algs.ordering = value.to_string();
            }
            "algs.governance" => {
                AlgId::by_role(Role::Governance, value).ok_or_else(bad)?;
                self.algs.governance = value.to_string();
            }
            "algs.seal" => {
                AlgId::by_role(Role::Seal, value).ok_or_else(bad)?;
                self.algs.seal = value.to_string();
            }
            "genesis.version" => {
                let v: u8 = parse(key, value)?;
                if v != 1 && v != 2 {
                    return Err(bad());
                }
                self.genesis.version = v;
            }
            "genesis.root_algs" => {
                check_names(key, value, Role::Root)?;
                self.genesis.root_algs = value.to_string();
            }
            "genesis.chain_algs" => {
                check_names(key, value, Role::ChainLane)?;
                self.genesis.chain_algs = value.to_string();
            }
            "genesis.static_algs" => {
                check_names(key, value, Role::StaticLane)?;
                self.genesis.static_algs = value.to_string();
            }
            _ => return Err(ConfigError::UnknownKey(key.to_string())),
        }
        Ok(())
    }

    /// The defaults of `profile`: every algorithm key and the genesis version and lists
    /// take the profile's PROTO 3 row (`cnsa`: version 2 and the `ml-dsa-87`, `p384` and
    /// `ml-dsa-87` lists; `default`: version 1 and the PROTO 12 version-1 lists).
    pub fn with_profile(profile: Profile) -> Config {
        let name = |role: Role| profile.row(role).bare_name().to_string();
        let mut c = Config::default();
        c.algs.profile = profile.name().to_string();
        c.algs.root = name(Role::Root);
        c.algs.lane = name(Role::ChainLane);
        c.algs.static_lane = name(Role::StaticLane);
        c.algs.ordering = name(Role::Ordering);
        c.algs.governance = name(Role::Governance);
        c.algs.seal = name(Role::Seal);
        match profile {
            Profile::Default => {}
            Profile::Cnsa => {
                c.genesis.version = 2;
                c.genesis.root_algs = name(Role::Root);
                c.genesis.chain_algs = name(Role::ChainLane);
                c.genesis.static_algs = name(Role::StaticLane);
            }
        }
        c
    }

    /// The one layering every binary and the in-process environments use: the profile
    /// (`HW_ALGS_PROFILE`, else the file's `algs.profile`, else `default`) applied to the
    /// defaults, then the keys the file sets explicitly, then the `HW_*` variables. A key
    /// set explicitly always wins over the profile.
    pub fn layered(
        file: Option<&str>,
        vars: impl Iterator<Item = (String, String)>,
    ) -> Result<Config, ConfigError> {
        let vars: Vec<(String, String)> = vars.collect();
        let mut explicit: Vec<(String, String)> = Vec::new();
        if let Some(text) = file {
            // A document that does not parse, or has an unknown or mistyped key, is an error.
            Config::from_toml_str(text)?;
            let table: toml::Table =
                toml::from_str(text).map_err(|e| ConfigError::Toml(e.to_string()))?;
            for (section, body) in &table {
                if let toml::Value::Table(keys) = body {
                    for (name, value) in keys {
                        let rendered = match value {
                            toml::Value::String(v) => v.clone(),
                            toml::Value::Array(items) => items
                                .iter()
                                .map(|i| match i {
                                    toml::Value::String(v) => v.clone(),
                                    other => other.to_string(),
                                })
                                .collect::<Vec<_>>()
                                .join(","),
                            other => other.to_string(),
                        };
                        explicit.push((format!("{section}.{name}"), rendered));
                    }
                }
            }
        }
        let env_profile = vars
            .iter()
            .find(|(k, v)| k == &Self::env_name("algs.profile") && !v.is_empty())
            .map(|(_, v)| v.clone());
        let file_profile = explicit
            .iter()
            .find(|(k, _)| k == "algs.profile")
            .map(|(_, v)| v.clone());
        let name = env_profile
            .or(file_profile)
            .unwrap_or_else(|| "default".to_string());
        let profile = Profile::from_name(&name).ok_or(ConfigError::BadValue {
            key: "algs.profile".to_string(),
            value: name.clone(),
        })?;
        let mut config = Config::with_profile(profile);
        for (key, value) in &explicit {
            config.set_value(key, value)?;
        }
        config.apply_overrides(vars.into_iter())?;
        Ok(config)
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
