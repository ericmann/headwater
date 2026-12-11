// SPDX-License-Identifier: Apache-2.0

//! A blocking HTTP link to the sequencer (SPEC 6.3).

use crate::link::SequencerLink;
use hw_types::batch::{Batch, decode_batches};
use hw_types::genesis::SealedForm;
use std::time::Duration;

const SEALED_CONTENT_TYPE: &str = "application/x-hw-sealed";
const SEALED2_CONTENT_TYPE: &str = "application/x-hw-sealed2";
const OCTET_STREAM: &str = "application/octet-stream";
/// Where the sequencer is reached unless `HW_SEQUENCER_URL` says otherwise.
pub const DEFAULT_SEQUENCER_URL: &str = "http://sequencer:7000";

pub struct HttpLink {
    base: String,
    agent: ureq::Agent,
}

impl HttpLink {
    /// `timeout` bounds every request, so it must exceed the longest long-poll.
    pub fn new(base: &str, timeout: Duration) -> HttpLink {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .build()
            .into();
        HttpLink {
            base: base.trim_end_matches('/').to_string(),
            agent,
        }
    }

    /// `HW_SEQUENCER_URL`, default [`DEFAULT_SEQUENCER_URL`].
    pub fn url_from_env() -> String {
        std::env::var("HW_SEQUENCER_URL")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_SEQUENCER_URL.to_string())
    }
}

fn read_body(mut resp: ureq::http::Response<ureq::Body>) -> Result<(u16, Vec<u8>), String> {
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .with_config()
        .limit(u64::MAX)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    Ok((status, body))
}

impl SequencerLink for HttpLink {
    fn genesis_versioned(&mut self) -> Result<(u8, Vec<u8>), String> {
        // Ask for a version-2 genesis first; a version-1 domain answers 404 there (D11).
        let resp = self
            .agent
            .get(format!("{}/v1/genesis2", self.base))
            .call()
            .map_err(|e| e.to_string())?;
        let (status, body) = read_body(resp)?;
        if status == 200 {
            return Ok((2, body));
        }
        if status != 404 {
            return Err(format!("genesis2: status {status}"));
        }
        self.genesis().map(|bytes| (1, bytes))
    }

    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        let resp = self
            .agent
            .get(format!("{}/v1/genesis", self.base))
            .call()
            .map_err(|e| e.to_string())?;
        let (status, body) = read_body(resp)?;
        if status == 200 {
            Ok(body)
        } else {
            Err(format!("genesis: status {status}"))
        }
    }

    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        let form = if sealed {
            SealedForm::Sealed
        } else {
            SealedForm::Plain
        };
        self.submit_form(body, form)
    }

    fn submit_form(&mut self, body: &[u8], form: SealedForm) -> Result<[u8; 16], String> {
        let content_type = match form {
            SealedForm::Plain => OCTET_STREAM,
            SealedForm::Sealed => SEALED_CONTENT_TYPE,
            SealedForm::Sealed2 => SEALED2_CONTENT_TYPE,
        };
        let resp = self
            .agent
            .post(format!("{}/v1/submit", self.base))
            .header("content-type", content_type)
            .send(body)
            .map_err(|e| e.to_string())?;
        let (status, reply) = read_body(resp)?;
        if status == 202 {
            <[u8; 16]>::try_from(reply.as_slice()).map_err(|_| "bad receipt length".to_string())
        } else {
            Err(format!(
                "submit: status {status}: {}",
                String::from_utf8_lossy(&reply)
            ))
        }
    }

    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<Batch>, String> {
        let resp = self
            .agent
            .get(format!(
                "{}/v1/batches?from={from}&wait_ms={wait_ms}",
                self.base
            ))
            .call()
            .map_err(|e| e.to_string())?;
        let (status, body) = read_body(resp)?;
        if status != 200 {
            return Err(format!("batches: status {status}"));
        }
        decode_batches(&body, u32::MAX).map_err(|e| format!("undecodable batches: {e:?}"))
    }
}
