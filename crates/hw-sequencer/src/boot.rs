// SPDX-License-Identifier: Apache-2.0

//! Shared start-up code: the configuration loader every binary uses, and the
//! sequencer's first-start and restart logic.

use crate::clock::Clock;
use crate::core::{Sequencer, make_genesis};
use crate::log::read_batches;
use hw_crypto::registry::{attestor as make_attestor, seal};
use hw_types::alg::V1_ORDERING;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::genesis::Genesis;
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

/// The configuration from `Config::default()`, then the TOML file named by
/// `HW_CONFIG`, then every `HW_` environment variable.
pub fn load_config() -> Result<Config, String> {
    let vars: Vec<(String, String)> = std::env::vars().collect();
    load_config_from(&vars)
}

/// `load_config` over an explicit set of variables.
pub fn load_config_from(vars: &[(String, String)]) -> Result<Config, String> {
    let mut config = Config::default();
    let (path, explicit) = match lookup(vars, "HW_CONFIG") {
        Some(p) => (PathBuf::from(p), true),
        None => (PathBuf::from(DEFAULT_CONFIG_PATH), false),
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => config = Config::from_toml_str(&text).map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !explicit => {}
        Err(e) => return Err(format!("read {}: {e}", path.display())),
    }
    config
        .apply_overrides(vars.iter().cloned())
        .map_err(|e| e.to_string())?;
    Ok(config)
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
    let genesis_path = dir.join("genesis.bin");
    let log_path = dir.join("batches.log");

    let first_start = !genesis_path.exists();
    if first_start {
        let mut ordering_seed = [0u8; 32];
        let mut seal_seed = [0u8; 96];
        entropy(&mut ordering_seed);
        entropy(&mut seal_seed);
        let attestor =
            make_attestor(V1_ORDERING, &ordering_seed).ok_or("no scheme for the ordering row")?;
        let seal_keys = seal().keygen(&seal_seed);
        let genesis = make_genesis(
            config,
            &attestor.public_key(),
            &seal_keys,
            governance,
            clock.now_micros(),
        );
        write_secret(&ordering_path, &ordering_seed)?;
        write_secret(&seal_path, &seal_seed)?;
        std::fs::write(&genesis_path, to_bytes(&genesis))
            .map_err(|e| format!("write {}: {e}", genesis_path.display()))?;
    }

    let ordering_seed: [u8; 32] = read_seed(&ordering_path)?;
    let seal_seed: [u8; 96] = read_seed(&seal_path)?;
    let genesis_bytes = std::fs::read(&genesis_path)
        .map_err(|e| format!("read {}: {e}", genesis_path.display()))?;
    let genesis: Genesis = from_bytes(&genesis_bytes, config.limits.max_record_bytes)
        .map_err(|e| format!("bad genesis.bin: {e:?}"))?;
    let attestor =
        make_attestor(V1_ORDERING, &ordering_seed).ok_or("no scheme for the ordering row")?;
    if attestor.public_key() != genesis.ordering_pk {
        return Err("ordering.key does not match genesis.bin".into());
    }
    let seal_keys = seal().keygen(&seal_seed);
    if *seal_keys.classical_pk() != genesis.seal_classical_pk
        || seal_keys.kem_pk() != genesis.seal_kem_pk.as_slice()
    {
        return Err("seal.key does not match genesis.bin".into());
    }
    let batches = if log_path.exists() {
        read_batches(&log_path)?
    } else {
        Vec::new()
    };
    Sequencer::restore(genesis, config.clone(), attestor, seal_keys, clock, batches)
}
