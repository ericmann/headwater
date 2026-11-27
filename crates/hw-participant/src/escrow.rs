// SPDX-License-Identifier: Apache-2.0

//! The adversary escrow (SPEC 6.5). Off unless `adversary.escrow` is `true`; when
//! off, nothing is written and no file or directory is created.

use hw_types::hexfmt;
use hw_types::ids::DelegationId;
use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub enum EscrowSink {
    Off,
    /// Lines kept in memory, for tests.
    Memory(Arc<Mutex<Vec<String>>>),
    File(PathBuf),
}

impl EscrowSink {
    /// The sink for a configuration: off, or the file named by `HW_ESCROW_PATH`
    /// (default `<data dir>/escrow/escrow.jsonl`).
    pub fn for_config(enabled: bool, data_dir: Option<&Path>) -> EscrowSink {
        if !enabled {
            return EscrowSink::Off;
        }
        let configured = std::env::var("HW_ESCROW_PATH")
            .ok()
            .filter(|v| !v.is_empty());
        match (configured, data_dir) {
            (Some(p), _) => EscrowSink::File(PathBuf::from(p)),
            (None, Some(d)) => EscrowSink::File(d.join("escrow").join("escrow.jsonl")),
            (None, None) => EscrowSink::Memory(Arc::new(Mutex::new(Vec::new()))),
        }
    }
}

/// One escrowed key per `(lane, index)`.
pub struct Escrow {
    sink: EscrowSink,
    written: BTreeSet<(DelegationId, u64)>,
}

impl Escrow {
    pub fn new(sink: EscrowSink) -> Escrow {
        Escrow {
            sink,
            written: BTreeSet::new(),
        }
    }

    pub fn set_sink(&mut self, sink: EscrowSink) {
        self.sink = sink;
    }

    /// Record a derived single-use key, once per `(lane, index)`.
    pub fn record(
        &mut self,
        lane: &DelegationId,
        index: u64,
        pk: &[u8],
        sk: &[u8],
    ) -> Result<(), String> {
        if matches!(self.sink, EscrowSink::Off) || !self.written.insert((*lane, index)) {
            return Ok(());
        }
        let line = format!(
            "{{\"pk_hex\":\"{}\",\"sk_hex\":\"{}\",\"lane\":\"{}\",\"index\":{}}}",
            hexfmt::encode(pk),
            hexfmt::encode(sk),
            lane.to_hex(),
            index
        );
        match &self.sink {
            EscrowSink::Off => Ok(()),
            EscrowSink::Memory(lines) => {
                lines
                    .lock()
                    .map_err(|_| "escrow lock poisoned".to_string())?
                    .push(line);
                Ok(())
            }
            EscrowSink::File(path) => {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)
                        .map_err(|e| format!("create {}: {e}", dir.display()))?;
                }
                let mut f = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .map_err(|e| format!("open {}: {e}", path.display()))?;
                writeln!(f, "{line}").map_err(|e| format!("write {}: {e}", path.display()))
            }
        }
    }
}
