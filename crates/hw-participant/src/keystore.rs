// SPDX-License-Identifier: Apache-2.0

//! Root and lane seeds, and the registration envelopes the roots signed. One file each,
//! mode 0600; `None` keeps them in memory. A `Keystore` is a handle: its clones share
//! the contents, so the nodes of one process (one per domain) hold one set of roots.

use hw_types::ids::{DelegationId, PartyId};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A stored seed with the algorithm id it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredKey {
    pub alg: u8,
    pub seed: Vec<u8>,
}

#[derive(Default)]
struct Inner {
    dir: Option<PathBuf>,
    roots: BTreeMap<PartyId, StoredKey>,
    lanes: BTreeMap<DelegationId, StoredKey>,
    /// The canonical registration envelope of each party, as it was submitted.
    registrations: BTreeMap<PartyId, Vec<u8>>,
    /// Signatures made with each root since this process started.
    root_signatures: BTreeMap<PartyId, u64>,
}

#[derive(Clone)]
pub struct Keystore {
    inner: Arc<Mutex<Inner>>,
}

fn parse_file(bytes: &[u8]) -> Option<StoredKey> {
    let (alg, seed) = bytes.split_first()?;
    Some(StoredKey {
        alg: *alg,
        seed: seed.to_vec(),
    })
}

impl Inner {
    fn write(&self, file: &str, bytes: &[u8]) -> Result<(), String> {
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
        f.write_all(bytes)
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("write {}: {e}", path.display()))
    }

    fn write_key(&self, file: &str, key: &StoredKey) -> Result<(), String> {
        let mut bytes = vec![key.alg];
        bytes.extend_from_slice(&key.seed);
        self.write(file, &bytes)
    }
}

impl Keystore {
    /// Open the keystore directory (created if absent) and load everything in it.
    pub fn open(dir: Option<PathBuf>) -> Result<Keystore, String> {
        let mut store = Inner {
            dir: dir.clone(),
            ..Inner::default()
        };
        if let Some(dir) = dir {
            std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
            let entries =
                std::fs::read_dir(&dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let read = || {
                    std::fs::read(entry.path())
                        .map_err(|e| format!("read {}: {e}", entry.path().display()))
                };
                let bad_name = || format!("bad file name {name}");
                if let Some(stem) = name.strip_suffix(".key") {
                    let Some(key) = parse_file(&read()?) else {
                        return Err(format!("{} is empty", entry.path().display()));
                    };
                    if let Some(hex) = stem.strip_prefix("root-") {
                        let id = PartyId::from_hex(hex).ok_or_else(bad_name)?;
                        store.roots.insert(id, key);
                    } else if let Some(hex) = stem.strip_prefix("lane-") {
                        let id = DelegationId::from_hex(hex).ok_or_else(bad_name)?;
                        store.lanes.insert(id, key);
                    }
                } else if let Some(hex) = name
                    .strip_prefix("registration-")
                    .and_then(|n| n.strip_suffix(".bin"))
                {
                    let id = PartyId::from_hex(hex).ok_or_else(bad_name)?;
                    store.registrations.insert(id, read()?);
                }
            }
        }
        Ok(Keystore {
            inner: Arc::new(Mutex::new(store)),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Nothing is left half-written by a panic: each method makes one insert.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put_root(&self, party: PartyId, alg: u8, seed: Vec<u8>) -> Result<(), String> {
        let key = StoredKey { alg, seed };
        let mut inner = self.lock();
        inner.write_key(&format!("root-{}.key", party.to_hex()), &key)?;
        inner.roots.insert(party, key);
        Ok(())
    }

    pub fn root(&self, party: &PartyId) -> Option<StoredKey> {
        self.lock().roots.get(party).cloned()
    }

    pub fn parties(&self) -> Vec<PartyId> {
        self.lock().roots.keys().copied().collect()
    }

    pub fn put_lane(&self, id: DelegationId, alg: u8, seed: Vec<u8>) -> Result<(), String> {
        let key = StoredKey { alg, seed };
        let mut inner = self.lock();
        inner.write_key(&format!("lane-{}.key", id.to_hex()), &key)?;
        inner.lanes.insert(id, key);
        Ok(())
    }

    pub fn lane(&self, id: &DelegationId) -> Option<StoredKey> {
        self.lock().lanes.get(id).cloned()
    }

    /// The ids of every stored lane seed.
    pub fn lanes(&self) -> Vec<DelegationId> {
        self.lock().lanes.keys().copied().collect()
    }

    /// Keep the registration envelope a root signed, so that it can be relayed to
    /// another domain without signing again.
    pub fn put_registration(&self, party: PartyId, envelope: Vec<u8>) -> Result<(), String> {
        let mut inner = self.lock();
        inner.write(&format!("registration-{}.bin", party.to_hex()), &envelope)?;
        inner.registrations.insert(party, envelope);
        Ok(())
    }

    pub fn registration(&self, party: &PartyId) -> Option<Vec<u8>> {
        self.lock().registrations.get(party).cloned()
    }

    pub fn count_root_signature(&self, party: &PartyId) {
        *self.lock().root_signatures.entry(*party).or_insert(0) += 1;
    }

    pub fn root_signature_count(&self, party: &PartyId) -> u64 {
        self.lock().root_signatures.get(party).copied().unwrap_or(0)
    }
}
