// SPDX-License-Identifier: Apache-2.0

//! The adversary's view of the sequencer: its queue (debug endpoints, S12 only) and
//! its submit endpoint. One HTTP implementation and one in memory for tests.

use hw_sequencer::Sequencer;
use hw_types::canon::{Reader, from_bytes, to_bytes};
use hw_types::records::Envelope;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Largest record the adversary will decode from the sequencer.
const MAX_RECORD: u32 = u32::MAX;
/// How long one HTTP call to the sequencer may take.
const HTTP_TIMEOUT: Duration = Duration::from_secs(30);

/// Access to the sequencer's pre-ordering queue.
pub trait QueueAccess: Send + Sync {
    /// The queued envelopes in arrival order. An error when the debug endpoint is
    /// not enabled.
    fn snapshot(&self) -> Result<Vec<Envelope>, String>;
    /// Put an envelope ahead of everything queued.
    fn insert_front(&self, envelope: &Envelope) -> Result<(), String>;
}

/// Everything the adversary does to the sequencer.
pub trait Upstream: QueueAccess {
    /// Submit an unsealed envelope.
    fn submit(&self, envelope: &Envelope) -> Result<(), String>;
}

pub struct HttpUpstream {
    base: String,
    agent: ureq::Agent,
}

impl HttpUpstream {
    pub fn new(base: &str) -> HttpUpstream {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(HTTP_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        HttpUpstream {
            base: base.trim_end_matches('/').to_string(),
            agent,
        }
    }

    fn body(resp: &mut ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, String> {
        resp.body_mut()
            .with_config()
            .limit(u64::MAX)
            .read_to_vec()
            .map_err(|e| e.to_string())
    }
}

impl QueueAccess for HttpUpstream {
    fn snapshot(&self) -> Result<Vec<Envelope>, String> {
        let mut resp = self
            .agent
            .get(format!("{}/debug/queue", self.base))
            .call()
            .map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let body = Self::body(&mut resp)?;
        if status != 200 {
            return Err(format!(
                "the debug queue is not available (status {status})"
            ));
        }
        let mut r = Reader::new(&body, MAX_RECORD);
        let mut out = Vec::new();
        while r.remaining() > 0 {
            let frame = r.bytes().map_err(|e| format!("{e:?}"))?;
            out.push(from_bytes::<Envelope>(frame, MAX_RECORD).map_err(|e| format!("{e:?}"))?);
        }
        Ok(out)
    }

    fn insert_front(&self, envelope: &Envelope) -> Result<(), String> {
        let mut resp = self
            .agent
            .post(format!("{}/debug/insert-front", self.base))
            .header("content-type", "application/octet-stream")
            .send(&to_bytes(envelope)[..])
            .map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let body = Self::body(&mut resp).unwrap_or_default();
        if status == 202 {
            Ok(())
        } else {
            Err(format!(
                "insert-front: status {status}: {}",
                String::from_utf8_lossy(&body)
            ))
        }
    }
}

impl Upstream for HttpUpstream {
    fn submit(&self, envelope: &Envelope) -> Result<(), String> {
        let mut resp = self
            .agent
            .post(format!("{}/v1/submit", self.base))
            .header("content-type", "application/octet-stream")
            .send(&to_bytes(envelope)[..])
            .map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let body = Self::body(&mut resp).unwrap_or_default();
        if status == 202 {
            Ok(())
        } else {
            Err(format!(
                "submit: status {status}: {}",
                String::from_utf8_lossy(&body)
            ))
        }
    }
}

/// A sequencer in this process, with the debug queue always on.
pub struct MemoryUpstream(pub Arc<Mutex<Sequencer>>);

impl MemoryUpstream {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Sequencer>, String> {
        self.0
            .lock()
            .map_err(|_| "sequencer lock poisoned".to_string())
    }
}

impl QueueAccess for MemoryUpstream {
    fn snapshot(&self) -> Result<Vec<Envelope>, String> {
        Ok(self.lock()?.queue_snapshot())
    }

    fn insert_front(&self, envelope: &Envelope) -> Result<(), String> {
        self.lock()?.insert_front(envelope.clone());
        Ok(())
    }
}

impl Upstream for MemoryUpstream {
    fn submit(&self, envelope: &Envelope) -> Result<(), String> {
        self.lock()?
            .submit_bytes(&to_bytes(envelope), false)
            .map(|_| ())
            .map_err(|r| r.as_str().to_string())
    }
}
