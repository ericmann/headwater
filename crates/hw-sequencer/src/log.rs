// SPDX-License-Identifier: Apache-2.0

//! The append-only batch log: `u32_be(len) || canonical Batch`, fsync per batch.

use hw_types::batch::{Batch, encode_batches};
use hw_types::canon::from_bytes;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct BatchLog {
    path: PathBuf,
    file: File,
}

impl BatchLog {
    /// Open for appending, creating the file when it does not exist.
    pub fn open(path: &Path) -> Result<BatchLog, String> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| format!("open {}: {e}", path.display()))?;
        Ok(BatchLog {
            path: path.to_path_buf(),
            file,
        })
    }

    /// Write one frame and fsync before returning.
    pub fn append(&mut self, batch: &Batch) -> Result<(), String> {
        let frame = encode_batches(std::slice::from_ref(batch));
        self.file
            .write_all(&frame)
            .and_then(|()| self.file.sync_all())
            .map_err(|e| format!("append {}: {e}", self.path.display()))
    }

    /// Every batch in the file, in order.
    pub fn read_all(&self) -> Result<Vec<Batch>, String> {
        read_batches(&self.path)
    }
}

/// Read a batch log without opening it for writing.
pub fn read_batches(path: &Path) -> Result<Vec<Batch>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let Some(head) = bytes.get(at..at + 4) else {
            return Err(format!("truncated frame header at offset {at}"));
        };
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let Some(frame) = bytes.get(at + 4..at + 4 + len) else {
            return Err(format!("truncated frame at offset {at}"));
        };
        let batch = from_bytes::<Batch>(frame, u32::MAX)
            .map_err(|e| format!("bad batch at offset {at}: {e:?}"))?;
        out.push(batch);
        at += 4 + len;
    }
    Ok(out)
}
