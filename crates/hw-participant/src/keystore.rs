// SPDX-License-Identifier: Apache-2.0

//! Root and lane seeds. One file per key, mode 0600; `None` keeps them in memory.

use hw_types::ids::{DelegationId, PartyId};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

/// A stored seed with the algorithm id it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredKey {
    pub alg: u8,
    pub seed: Vec<u8>,
}

pub struct Keystore {
    dir: Option<PathBuf>,
    roots: BTreeMap<PartyId, StoredKey>,
    lanes: BTreeMap<DelegationId, StoredKey>,
}

fn parse_file(bytes: &[u8]) -> Option<StoredKey> {
    let (alg, seed) = bytes.split_first()?;
    Some(StoredKey {
        alg: *alg,
        seed: seed.to_vec(),
    })
}

impl Keystore {
    /// Open the keystore directory (created if absent) and load every key in it.
    pub fn open(dir: Option<PathBuf>) -> Result<Keystore, String> {
        let mut store = Keystore {
            dir: dir.clone(),
            roots: BTreeMap::new(),
            lanes: BTreeMap::new(),
        };
        let Some(dir) = dir else {
            return Ok(store);
        };
        std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
        let entries =
            std::fs::read_dir(&dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".key") else {
                continue;
            };
            let bytes = std::fs::read(entry.path())
                .map_err(|e| format!("read {}: {e}", entry.path().display()))?;
            let Some(key) = parse_file(&bytes) else {
                return Err(format!("{} is empty", entry.path().display()));
            };
            if let Some(hex) = stem.strip_prefix("root-") {
                let id = PartyId::from_hex(hex).ok_or_else(|| format!("bad file name {name}"))?;
                store.roots.insert(id, key);
            } else if let Some(hex) = stem.strip_prefix("lane-") {
                let id =
                    DelegationId::from_hex(hex).ok_or_else(|| format!("bad file name {name}"))?;
                store.lanes.insert(id, key);
            }
        }
        Ok(store)
    }

    fn write(&self, file: &str, key: &StoredKey) -> Result<(), String> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        let path = dir.join(file);
        let mut f = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&path)
            .map_err(|e| format!("create {}: {e}", path.display()))?;
        let mut bytes = vec![key.alg];
        bytes.extend_from_slice(&key.seed);
        f.write_all(&bytes)
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("write {}: {e}", path.display()))
    }

    pub fn put_root(&mut self, party: PartyId, alg: u8, seed: Vec<u8>) -> Result<(), String> {
        let key = StoredKey { alg, seed };
        self.write(&format!("root-{}.key", party.to_hex()), &key)?;
        self.roots.insert(party, key);
        Ok(())
    }

    pub fn root(&self, party: &PartyId) -> Option<&StoredKey> {
        self.roots.get(party)
    }

    pub fn parties(&self) -> Vec<PartyId> {
        self.roots.keys().copied().collect()
    }

    pub fn put_lane(&mut self, id: DelegationId, alg: u8, seed: Vec<u8>) -> Result<(), String> {
        let key = StoredKey { alg, seed };
        self.write(&format!("lane-{}.key", id.to_hex()), &key)?;
        self.lanes.insert(id, key);
        Ok(())
    }

    pub fn lane(&self, id: &DelegationId) -> Option<&StoredKey> {
        self.lanes.get(id)
    }

    /// The ids of every stored lane seed.
    pub fn lanes(&self) -> Vec<DelegationId> {
        self.lanes.keys().copied().collect()
    }
}
