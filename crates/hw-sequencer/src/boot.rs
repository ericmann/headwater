// SPDX-License-Identifier: Apache-2.0

//! Shared start-up code: the configuration loader every binary uses, and the
//! sequencer's first-start and restart logic.

use crate::clock::Clock;
use crate::core::{SealKeys, Sequencer, genesis_version, key_rows, make_domain_genesis};
use crate::log::read_batches;
use hw_crypto::registry::{attestor as make_attestor, seal, seal2};
use hw_ledger::Canonical;
use hw_types::alg::AlgId;
use hw_types::canon::from_bytes;
use hw_types::config::Config;
use hw_types::genesis::{DomainGenesis, Genesis, Genesis2};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const DEFAULT_CONFIG_PATH: &str = "/etc/headwater/config.toml";
const DEFAULT_DATA_DIR: &str = "/data";
const DEFAULT_GOVERNANCE_DIR: &str = "/governance";
/// Where the sequencer listens unless `HW_LISTEN` says otherwise.
pub const DEFAULT_LISTEN: &str = "0.0.0.0:7000";

fn lookup<'a>(vars: &'a [(String, String)], name: &str) -> Option<&'a str> {
    vars.iter()
        .find(|(k, v)| k == name && !v.is_empty())
        .map(|(_, v)| v.as_str())
}

/// How long one HTTP call may take: the scenario budget, at least one second.
pub fn http_timeout(config: &Config) -> Duration {
    Duration::from_secs(config.demo.max_scenario_secs.max(1))
}

/// The configuration: the profile applied to the defaults, then the TOML file named by
/// `HW_CONFIG`, then every `HW_` environment variable (`Config::layered`).
pub fn load_config() -> Result<Config, String> {
    let vars: Vec<(String, String)> = std::env::vars().collect();
    load_config_from(&vars)
}

/// `load_config` over an explicit set of variables.
pub fn load_config_from(vars: &[(String, String)]) -> Result<Config, String> {
    let (path, explicit) = match lookup(vars, "HW_CONFIG") {
        Some(p) => (PathBuf::from(p), true),
        None => (PathBuf::from(DEFAULT_CONFIG_PATH), false),
    };
    let file = match std::fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !explicit => None,
        Err(e) => return Err(format!("read {}: {e}", path.display())),
    };
    Config::layered(file.as_deref(), vars.iter().cloned()).map_err(|e| e.to_string())
}

/// The service data directory: `HW_DATA_DIR`, default `/data`.
pub fn data_dir() -> PathBuf {
    let vars: Vec<(String, String)> = std::env::vars().collect();
    PathBuf::from(lookup(&vars, "HW_DATA_DIR").unwrap_or(DEFAULT_DATA_DIR))
}

/// The listen address: `HW_LISTEN`, default [`DEFAULT_LISTEN`].
pub fn listen_addr() -> String {
    let vars: Vec<(String, String)> = std::env::vars().collect();
    lookup(&vars, "HW_LISTEN")
        .unwrap_or(DEFAULT_LISTEN)
        .to_string()
}

/// The governance key directory: `HW_GOVERNANCE_DIR`, default `/governance`.
pub fn governance_dir() -> PathBuf {
    let vars: Vec<(String, String)> = std::env::vars().collect();
    PathBuf::from(lookup(&vars, "HW_GOVERNANCE_DIR").unwrap_or(DEFAULT_GOVERNANCE_DIR))
}

/// Raw public keys from `member-<i>.pub`, in index order. An absent directory
/// gives an empty list.
pub fn read_governance_dir(dir: &Path) -> Vec<Vec<u8>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<(u64, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let index = name
                .strip_prefix("member-")?
                .strip_suffix(".pub")?
                .parse::<u64>()
                .ok()?;
            Some((index, e.path()))
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .filter_map(|(_, p)| std::fs::read(p).ok())
        .collect()
}

fn write_secret(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("create {}: {e}", path.display()))?;
    f.write_all(bytes)
        .and_then(|()| f.sync_all())
        .map_err(|e| format!("write {}: {e}", path.display()))
}

fn read_seed<const N: usize>(path: &Path) -> Result<[u8; N], String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    <[u8; N]>::try_from(bytes.as_slice())
        .map_err(|_| format!("{} must hold exactly {N} bytes", path.display()))
}

/// The sealing keys of `row` from `seed`: the version-1 pair for a version-1 genesis, the
/// pair of the row's version-2 seal otherwise. `None` when the seed does not make keys.
fn seal_keys_from(row: AlgId, version: u8, seed: &[u8]) -> Option<SealKeys> {
    if version == 1 {
        let seed: &[u8; 96] = seed.try_into().ok()?;
        return Some(SealKeys::V1(seal().keygen(seed)));
    }
    seal2(row)?.keygen(seed).map(SealKeys::V2)
}

/// How many seed bytes the sealing keys of `row` take at `version`.
fn seal_seed_len(row: AlgId, version: u8) -> Option<usize> {
    if version == 1 {
        Some(96)
    } else {
        seal2(row).map(|s| s.seed_len())
    }
}

/// Start the sequencer from `dir`. The first start creates `ordering.key`,
/// `seal.key` (mode 0600) and `genesis.bin`; a restart loads them and replays
/// `batches.log` to rebuild state. `entropy` fills the seeds on first start only.
pub fn open_or_init(
    dir: &Path,
    config: &Config,
    clock: Arc<dyn Clock>,
    entropy: &mut dyn FnMut(&mut [u8]),
    governance: Vec<Vec<u8>>,
) -> Result<Sequencer, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let ordering_path = dir.join("ordering.key");
    let seal_path = dir.join("seal.key");
    let v1_path = dir.join("genesis.bin");
    let v2_path = dir.join("genesis2.bin");
    let log_path = dir.join("batches.log");

    // A genesis is stored under the name of its version (D11); a directory holds one.
    if v1_path.exists() && v2_path.exists() {
        return Err(format!(
            "{} holds both genesis.bin and genesis2.bin; a domain has one genesis",
            dir.display()
        ));
    }
    if !v1_path.exists() && !v2_path.exists() {
        let version = genesis_version(config)?;
        let (ordering_row, seal_row) = key_rows(config)?;
        let mut ordering_seed = [0u8; 32];
        entropy(&mut ordering_seed);
        let attestor = make_attestor(ordering_row, &ordering_seed)
            .ok_or("algs.ordering names no ordering scheme")?;
        let seal_len =
            seal_seed_len(seal_row, version).ok_or("algs.seal names no sealing scheme")?;
        let mut seal_seed = vec![0u8; seal_len];
        entropy(&mut seal_seed);
        let seal_keys = seal_keys_from(seal_row, version, &seal_seed)
            .ok_or("algs.seal: the sealing keys cannot be made from the seed")?;
        let genesis = make_domain_genesis(
            config,
            &attestor.public_key(),
            &seal_keys,
            governance,
            clock.now_micros(),
        )?;
        write_secret(&ordering_path, &ordering_seed)?;
        write_secret(&seal_path, &seal_seed)?;
        let path = if version == 1 { &v1_path } else { &v2_path };
        std::fs::write(path, genesis.canonical_bytes())
            .map_err(|e| format!("write {}: {e}", path.display()))?;
    }

    let (path, version) = if v2_path.exists() {
        (v2_path, 2u8)
    } else {
        (v1_path, 1u8)
    };
    let genesis_bytes =
        std::fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let genesis: DomainGenesis = if version == 1 {
        DomainGenesis::V1(
            from_bytes::<Genesis>(&genesis_bytes, config.limits.max_record_bytes)
                .map_err(|e| format!("bad {}: {e:?}", path.display()))?,
        )
    } else {
        DomainGenesis::V2(
            from_bytes::<Genesis2>(&genesis_bytes, config.limits.max_record_bytes)
                .map_err(|e| format!("bad {}: {e:?}", path.display()))?,
        )
    };
    let params = genesis
        .params()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let ordering_seed: [u8; 32] = read_seed(&ordering_path)?;
    let seal_seed =
        std::fs::read(&seal_path).map_err(|e| format!("read {}: {e}", seal_path.display()))?;
    let attestor = make_attestor(params.ordering_alg, &ordering_seed)
        .ok_or("the genesis names no ordering scheme")?;
    if attestor.public_key() != params.ordering_pk {
        return Err(format!("ordering.key does not match {}", path.display()));
    }
    let seal_keys = seal_keys_from(params.seal_alg, version, &seal_seed)
        .ok_or_else(|| format!("seal.key does not make the keys of {}", path.display()))?;
    let (classical, kem) = match &seal_keys {
        SealKeys::V1(k) => (k.classical_pk().to_vec(), k.kem_pk().to_vec()),
        SealKeys::V2(k) => (k.classical_pk.clone(), k.kem_pk.clone()),
    };
    if classical != params.seal_classical_pk || kem != params.seal_kem_pk {
        return Err(format!("seal.key does not match {}", path.display()));
    }
    let batches = if log_path.exists() {
        read_batches(&log_path)?
    } else {
        Vec::new()
    };
    Sequencer::restore_domain(
        genesis,
        config.clone(),
        attestor,
        seal_keys,
        clock,
        batches,
        Arc::new(Canonical),
    )
}
