// SPDX-License-Identifier: Apache-2.0

//! The escrow: the one way the adversary comes by a private key (SPEC 6.5). The
//! file holds one JSON object per line, `{pk_hex, sk_hex, lane, index}`, appended by
//! a participant when it derives each single-use key.

use crate::observe::Observed;
use hw_types::config::Config;
use hw_types::hexfmt;
use hw_types::ids::DelegationId;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// A private key handed over by the escrow, with the lane and index it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recovered {
    pub pk: Vec<u8>,
    pub sk: Vec<u8>,
    pub lane: DelegationId,
    pub index: u64,
}

#[derive(Clone, Debug)]
pub enum EscrowReader {
    /// The JSON-lines file in the shared volume, read afresh on every lookup.
    File(PathBuf),
    /// Lines held in memory, for tests.
    Memory(Arc<Mutex<Vec<String>>>),
}

fn parse_line(line: &str) -> Option<Recovered> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    Some(Recovered {
        pk: hexfmt::decode(v.get("pk_hex")?.as_str()?)?,
        sk: hexfmt::decode(v.get("sk_hex")?.as_str()?)?,
        lane: DelegationId::from_hex(v.get("lane")?.as_str()?)?,
        index: v.get("index")?.as_u64()?,
    })
}

/// `adversary.tau_ms` from the configuration unless the request overrides it.
pub fn resolve_tau(config: &Config, request: Option<u64>) -> u64 {
    request.unwrap_or(config.adversary.tau_ms)
}

impl EscrowReader {
    pub fn from_file(path: impl Into<PathBuf>) -> EscrowReader {
        EscrowReader::File(path.into())
    }

    pub fn in_memory(lines: Arc<Mutex<Vec<String>>>) -> EscrowReader {
        EscrowReader::Memory(lines)
    }

    fn lines(&self) -> Vec<String> {
        match self {
            EscrowReader::File(path) => std::fs::read_to_string(path)
                .map(|t| t.lines().map(str::to_string).collect())
                .unwrap_or_default(),
            EscrowReader::Memory(lines) => lines.lock().map(|l| l.clone()).unwrap_or_default(),
        }
    }

    /// The escrowed key for `pk`, if the escrow holds it. Callers go through
    /// [`EscrowReader::recover`], which enforces the observe-then-wait rule.
    fn lookup(&self, pk: &[u8]) -> Option<Recovered> {
        self.lines()
            .iter()
            .filter_map(|l| parse_line(l))
            .find(|r| r.pk == pk)
    }

    /// Hand over the private key for `pk`: nothing unless the key has been observed;
    /// otherwise wait `tau_ms` through `sleep` (milliseconds) and then read the escrow.
    pub fn recover(
        &self,
        pk: &[u8],
        observed: &Observed,
        tau_ms: u64,
        sleep: &mut dyn FnMut(u64),
    ) -> Option<Recovered> {
        if !observed.contains(pk) {
            return None;
        }
        sleep(tau_ms);
        self.lookup(pk)
    }
}
