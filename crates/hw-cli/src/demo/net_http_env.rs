// SPDX-License-Identifier: Apache-2.0

//! The network over compose: three sequencers named by the network map, three
//! participants reached over HTTP, and one governance directory per domain.

use super::adversary_api::AdversaryApi;
use super::env::Who;
use super::net_env::{Domain, NetEnv};
use crate::client::{HttpParticipant, ParticipantApi};
use crate::envnames;
use crate::governance;
use hw_crypto::traits::KeyPair;
use hw_participant::{DomainSpec, HttpLink, SequencerLink, parse_domains};
use hw_types::batch::Batch;
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::genesis::{DomainGenesis, Genesis, Genesis2};
use hw_types::reject::{Outcome, Reject};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How many batch intervals the heights must stay put before the network counts as
/// settled: an orchestrator reacts to a batch by sending one more submission.
const STABLE_INTERVALS: u32 = 2;

pub struct NetHttpEnv {
    config: Config,
    participants: [HttpParticipant; 3],
    network: Vec<DomainSpec>,
    governance_dir: PathBuf,
    escrow_path: Option<PathBuf>,
    timeout: Duration,
}

impl NetHttpEnv {
    /// `network` is the map `label=url,…` naming every domain's sequencer.
    pub fn new(
        config: Config,
        participant_urls: [String; 3],
        network: &str,
        governance_dir: PathBuf,
        escrow_path: Option<PathBuf>,
    ) -> Result<NetHttpEnv, String> {
        let network = parse_domains(network, "")?;
        for domain in Domain::ALL {
            if !network.iter().any(|d| d.label == domain.label()) {
                return Err(format!(
                    "the network map names no sequencer for {}",
                    domain.label()
                ));
            }
        }
        let timeout = hw_sequencer::boot::http_timeout(&config);
        Ok(NetHttpEnv {
            participants: participant_urls.map(|url| HttpParticipant::new(&url, timeout)),
            config,
            network,
            governance_dir,
            escrow_path,
            timeout,
        })
    }

    /// From the process environment: the participant URLs, `HW_NETWORK`,
    /// `HW_GOVERNANCE_DIR` and `HW_ESCROW_PATH`, with the compose defaults.
    pub fn from_process_env(config: Config) -> Result<NetHttpEnv, String> {
        NetHttpEnv::new(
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
            &envnames::var_or(envnames::NETWORK, envnames::DEFAULT_NETWORK),
            PathBuf::from(envnames::var_or(
                envnames::GOVERNANCE_DIR,
                envnames::DEFAULT_GOVERNANCE_DIR,
            )),
            envnames::var(envnames::ESCROW_PATH).map(PathBuf::from),
        )
    }

    /// The sequencer URL the map gives `domain`.
    pub fn url(&self, domain: Domain) -> &str {
        self.network
            .iter()
            .find(|d| d.label == domain.label())
            .map_or("", |d| d.url.as_str())
    }

    fn link(&self, domain: Domain) -> HttpLink {
        HttpLink::new(self.url(domain), self.timeout)
    }

    fn pause(&self) -> Duration {
        Duration::from_millis(self.config.batch.interval_ms.max(1))
    }

    /// The height of every domain's sequencer, if all answer.
    fn heads(&self) -> Option<Vec<u64>> {
        Domain::ALL
            .iter()
            .map(|d| {
                let mut response =
                    ureq::get(format!("{}/v1/health", self.url(*d).trim_end_matches('/')))
                        .config()
                        .timeout_global(Some(self.timeout))
                        .build()
                        .call()
                        .ok()?;
                let body = response.body_mut().read_to_vec().ok()?;
                let value: serde_json::Value = serde_json::from_slice(&body).ok()?;
                value.get("height")?.as_u64()
            })
            .collect()
    }

    /// Every participant reports, for every domain it follows, that domain's head.
    fn all_at(&mut self, heads: &[u64]) -> bool {
        self.participants.iter_mut().all(|p| {
            p.domains().is_ok_and(|followed| {
                !followed.is_empty()
                    && followed.iter().all(|d| {
                        Domain::ALL
                            .iter()
                            .zip(heads)
                            .any(|(x, h)| x.label() == d.label && *h == d.height)
                    })
            })
        })
    }
}

impl NetEnv for NetHttpEnv {
    fn participant(&mut self, who: Who) -> &mut dyn ParticipantApi {
        let i = match who {
            Who::A => 0,
            Who::B => 1,
            Who::C => 2,
        };
        &mut self.participants[i]
    }

    fn settle(&mut self) {
        let pause = self.pause();
        let rounds = self
            .config
            .demo
            .max_scenario_secs
            .saturating_mul(1000)
            .checked_div(self.config.batch.interval_ms.max(1))
            .unwrap_or(0);
        let mut stable = 0;
        let mut last = None;
        for _ in 0..rounds {
            let heads = self.heads();
            let caught_up = heads.as_deref().is_some_and(|h| self.all_at(h));
            if caught_up && heads == last {
                stable += 1;
                if stable >= STABLE_INTERVALS {
                    return;
                }
            } else {
                stable = 0;
            }
            last = heads;
            std::thread::sleep(pause);
        }
    }

    fn wait_ms(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    /// Every container shares the host's clock.
    fn now_micros(&mut self, _domain: Domain) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| u64::try_from(d.as_micros()).unwrap_or(u64::MAX))
            .unwrap_or(0)
    }

    fn batches(&mut self, domain: Domain, from: u64) -> Vec<Batch> {
        self.link(domain).batches(from, 0).unwrap_or_default()
    }

    fn genesis(&mut self, domain: Domain) -> Genesis {
        self.domain_genesis(domain)
            .v1()
            .cloned()
            .expect("a version-2 domain: use domain_genesis()")
    }

    /// `/v1/genesis2` first, and `/v1/genesis` where that answers 404 (D11).
    fn domain_genesis(&mut self, domain: Domain) -> DomainGenesis {
        let (version, bytes) = self
            .link(domain)
            .genesis_versioned()
            .unwrap_or((1, Vec::new()));
        let decoded = match version {
            2 => from_bytes::<Genesis2>(&bytes, u32::MAX).map(DomainGenesis::V2),
            _ => from_bytes::<Genesis>(&bytes, u32::MAX).map(DomainGenesis::V1),
        };
        decoded.expect("the sequencer's genesis decodes")
    }

    fn submit_raw(&mut self, domain: Domain, bytes: &[u8]) -> Result<(), String> {
        self.link(domain).submit(bytes, false).map(|_| ())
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

    fn governance_keys(&mut self, domain: Domain) -> Vec<KeyPair> {
        governance::load_members(&self.governance_dir.join(domain.label())).unwrap_or_default()
    }

    fn schedule_quantum_day(&mut self, domain: Domain, effective: u64, signers: &[u32]) -> Outcome {
        let unsequenced = Outcome::Rejected(Reject::Malformed);
        let mut nonce = [0u8; 16];
        hw_crypto::random::os_random(&mut nonce);
        let id = hw_ledger::hashes::genesis_id(&self.domain_genesis(domain));
        let keys = self.governance_keys(domain);
        let Ok(record) = governance::quantum_day_record(id, &keys, effective, signers, nonce)
        else {
            return unsequenced;
        };
        let bytes = to_bytes(&record);
        if self.submit_raw(domain, &bytes).is_err() {
            return unsequenced;
        }
        self.settle();
        self.outcome_of(domain, &bytes)
            .map_or(unsequenced, |(_, outcome, _)| outcome)
    }

    fn adversary(&mut self) -> Option<&mut dyn AdversaryApi> {
        None
    }
}
