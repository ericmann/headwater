// SPDX-License-Identifier: Apache-2.0

//! The network environment: three participants and a sequencer reached over HTTP.

use super::adversary_api::{AdversaryApi, HttpAdversary};
use super::env::{DemoEnv, Who};
use crate::client::{HttpParticipant, ParticipantApi};
use crate::envnames;
use crate::governance;
use hw_types::batch::{Batch, decode_batches};
use hw_types::canon::from_bytes;
use hw_types::config::Config;
use hw_types::genesis::{DomainGenesis, Genesis, SealedForm};
use hw_types::reject::{Outcome, Reject};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct HttpEnv {
    config: Config,
    participants: [HttpParticipant; 3],
    sequencer: String,
    agent: ureq::Agent,
    escrow_path: Option<PathBuf>,
    governance_dir: Option<PathBuf>,
    adversary: HttpAdversary,
}

fn json_height(body: &[u8]) -> Option<u64> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    v.get("height")?.as_u64()
}

impl HttpEnv {
    pub fn new(
        config: Config,
        participant_urls: [String; 3],
        sequencer: String,
        escrow_path: Option<PathBuf>,
    ) -> HttpEnv {
        let timeout = hw_sequencer::boot::http_timeout(&config);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .build()
            .into();
        let adversary = HttpAdversary::new(
            &envnames::var_or(envnames::ADVERSARY_URL, envnames::DEFAULT_ADVERSARY_URL),
            &config,
        );
        let [a, b, c] = participant_urls;
        HttpEnv {
            config,
            participants: [
                HttpParticipant::new(&a, timeout),
                HttpParticipant::new(&b, timeout),
                HttpParticipant::new(&c, timeout),
            ],
            sequencer: sequencer.trim_end_matches('/').to_string(),
            agent,
            escrow_path,
            governance_dir: None,
            adversary,
        }
    }

    /// Read governance member keys (`member-<i>.key`) from `dir`.
    pub fn with_governance_dir(mut self, dir: PathBuf) -> HttpEnv {
        self.governance_dir = Some(dir);
        self
    }

    /// From the process environment: `HW_PARTICIPANT_{A,B,C}_URL`, `HW_SEQUENCER_URL`,
    /// `HW_ESCROW_PATH`, `HW_GOVERNANCE_DIR`.
    pub fn from_process_env(config: Config) -> HttpEnv {
        let env = HttpEnv::new(
            config,
            [
                envnames::var_or(
                    envnames::PARTICIPANT_A_URL,
                    envnames::DEFAULT_PARTICIPANT_A_URL,
                ),
                envnames::var_or(
                    envnames::PARTICIPANT_B_URL,
                    envnames::DEFAULT_PARTICIPANT_B_URL,
                ),
                envnames::var_or(
                    envnames::PARTICIPANT_C_URL,
                    envnames::DEFAULT_PARTICIPANT_C_URL,
                ),
            ],
            envnames::var_or(envnames::SEQUENCER_URL, envnames::DEFAULT_SEQUENCER_URL),
            envnames::var(envnames::ESCROW_PATH).map(PathBuf::from),
        );
        match envnames::var(envnames::GOVERNANCE_DIR) {
            Some(dir) => env.with_governance_dir(PathBuf::from(dir)),
            None => env,
        }
    }

    fn get(&self, path: &str) -> Result<(u16, Vec<u8>), String> {
        let mut resp = self
            .agent
            .get(format!("{}{}", self.sequencer, path))
            .call()
            .map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .with_config()
            .limit(u64::MAX)
            .read_to_vec()
            .map_err(|e| e.to_string())?;
        Ok((status, body))
    }

    fn sequencer_height(&self) -> Option<u64> {
        let (status, body) = self.get("/v1/health").ok()?;
        if status == 200 {
            json_height(&body)
        } else {
            None
        }
    }

    fn pause(&self) -> Duration {
        Duration::from_millis(self.config.batch.interval_ms.max(1))
    }

    fn all_at(&mut self, height: u64) -> bool {
        self.participants
            .iter_mut()
            .all(|p| p.health().map(|h| h.height == height).unwrap_or(false))
    }
}

impl DemoEnv for HttpEnv {
    fn participant(&mut self, who: Who) -> &mut dyn ParticipantApi {
        let i = match who {
            Who::A => 0,
            Who::B => 1,
            Who::C => 2,
        };
        &mut self.participants[i]
    }

    /// Poll until all three participants report the sequencer's height, and the
    /// height has not moved for one batch interval (nothing is still queued).
    fn settle(&mut self) {
        let pause = self.pause();
        let rounds = self
            .config
            .demo
            .max_scenario_secs
            .saturating_mul(1000)
            .checked_div(self.config.batch.interval_ms.max(1))
            .unwrap_or(0);
        for _ in 0..rounds {
            if let Some(h) = self.sequencer_height()
                && self.all_at(h)
            {
                std::thread::sleep(pause);
                if self.sequencer_height() == Some(h) && self.all_at(h) {
                    return;
                }
                continue;
            }
            std::thread::sleep(pause);
        }
    }

    fn wait_ms(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    fn now_micros(&mut self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| u64::try_from(d.as_micros()).unwrap_or(u64::MAX))
            .unwrap_or(0)
    }

    fn batches(&mut self, from: u64) -> Vec<Batch> {
        match self.get(&format!("/v1/batches?from={from}&wait_ms=0")) {
            Ok((200, body)) => decode_batches(&body, u32::MAX).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn genesis(&mut self) -> Genesis {
        let (status, body) = self.get("/v1/genesis").unwrap_or((0, Vec::new()));
        assert!(status != 404, "version-2 domain: use domain_genesis()");
        from_bytes(&body, u32::MAX).expect("the sequencer's genesis decodes")
    }

    fn domain_genesis(&mut self) -> DomainGenesis {
        // A version-2 genesis first; a version-1 domain answers 404 there (D11).
        if let Ok((200, body)) = self.get("/v1/genesis2") {
            return DomainGenesis::V2(
                from_bytes(&body, u32::MAX).expect("the sequencer's genesis decodes"),
            );
        }
        DomainGenesis::V1(self.genesis())
    }

    fn submit_sealed_raw(&mut self, form: SealedForm, bytes: &[u8]) -> Result<(), String> {
        let content_type = match form {
            SealedForm::Plain => "application/octet-stream",
            SealedForm::Sealed => "application/x-hw-sealed",
            SealedForm::Sealed2 => "application/x-hw-sealed2",
        };
        let mut resp = self
            .agent
            .post(format!("{}/v1/submit", self.sequencer))
            .header("content-type", content_type)
            .send(bytes)
            .map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let body = resp.body_mut().read_to_vec().unwrap_or_default();
        if status == 202 {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&body).into_owned())
        }
    }

    fn submit_raw(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut resp = self
            .agent
            .post(format!("{}/v1/submit", self.sequencer))
            .header("content-type", "application/octet-stream")
            .send(bytes)
            .map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let body = resp.body_mut().read_to_vec().unwrap_or_default();
        if status == 202 {
            Ok(())
        } else {
            Err(format!(
                "submit: status {status}: {}",
                String::from_utf8_lossy(&body)
            ))
        }
    }

    fn escrow_secret(&mut self, pk: &[u8]) -> Option<Vec<u8>> {
        let text = std::fs::read_to_string(self.escrow_path.as_ref()?).ok()?;
        let want = format!("\"pk_hex\":\"{}\"", hw_types::hexfmt::encode(pk));
        let line = text.lines().find(|l| l.contains(&want))?;
        let sk = line.split("\"sk_hex\":\"").nth(1)?.split('"').next()?;
        hw_types::hexfmt::decode(sk)
    }

    fn config(&self) -> &Config {
        &self.config
    }

    fn adversary(&mut self) -> Option<&mut dyn AdversaryApi> {
        Some(&mut self.adversary)
    }

    fn schedule_quantum_day(&mut self, effective: u64, signers: &[u32]) -> Outcome {
        self.schedule_quantum_day_with(effective, signers, None)
    }

    fn schedule_quantum_day_for(
        &mut self,
        effective: u64,
        signers: &[u32],
        affected: &[u8],
    ) -> Outcome {
        self.schedule_quantum_day_with(effective, signers, Some(affected.to_vec()))
    }
}

impl HttpEnv {
    fn schedule_quantum_day_with(
        &mut self,
        effective: u64,
        signers: &[u32],
        affected: Option<Vec<u8>>,
    ) -> Outcome {
        let Some(dir) = self.governance_dir.clone() else {
            return Outcome::Rejected(Reject::Malformed);
        };
        let Ok(keys) = governance::load_members(&dir) else {
            return Outcome::Rejected(Reject::Malformed);
        };
        let mut nonce = [0u8; 16];
        hw_crypto::random::os_random(&mut nonce);
        let pause = self.pause();
        // The sequencer batches on its own timer; wait one interval between polls.
        governance::schedule_for(
            self,
            &keys,
            effective,
            signers,
            nonce,
            affected,
            &mut |_| {
                std::thread::sleep(pause);
            },
        )
    }
}
