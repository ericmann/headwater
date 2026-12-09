// SPDX-License-Identifier: Apache-2.0

//! The domains a participant follows (SPEC 3.22): one node each, all over one keystore.
//!
//! The data directory holds `keystore/` and one directory per domain, named by its id,
//! with that domain's `batches.log`. A participant of one domain whose data directory
//! already has a `batches.log` at the top (the 0.2 layout) keeps using it there.

use crate::keystore::Keystore;
use crate::link::SequencerLink;
use crate::node::{Entropy, NodeError, NodeParts, Participant};
use crate::reassign::journal::Journal;
use hw_ledger::hashes::domain_id;
use hw_sequencer::clock::Clock;
use hw_types::canon::from_bytes;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::hexfmt;
use hw_types::ids::DomainId;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

/// One entry of `participant.domains`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainSpec {
    /// Empty when the domain is to be called by its genesis `domain_label`.
    pub label: String,
    pub url: String,
}

/// Parse `label=url` pairs separated by commas. An empty specification means the one
/// domain at `default_url`, labelled by its genesis.
pub fn parse_domains(spec: &str, default_url: &str) -> Result<Vec<DomainSpec>, String> {
    if spec.trim().is_empty() {
        return Ok(vec![DomainSpec {
            label: String::new(),
            url: default_url.to_string(),
        }]);
    }
    let mut out: Vec<DomainSpec> = Vec::new();
    for item in spec.split(',') {
        let (label, url) = item
            .split_once('=')
            .map(|(l, u)| (l.trim(), u.trim()))
            .ok_or_else(|| format!("domain entry {item:?} is not label=url"))?;
        if label.is_empty() || url.is_empty() {
            return Err(format!("domain entry {item:?} has an empty label or url"));
        }
        if out.iter().any(|d| d.label == label) {
            return Err(format!("domain label {label:?} is given twice"));
        }
        out.push(DomainSpec {
            label: label.to_string(),
            url: url.to_string(),
        });
    }
    Ok(out)
}

/// What a participant reports of one domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainSummary {
    pub label: String,
    pub domain_id: DomainId,
    pub height: u64,
    pub state_digest: [u8; 32],
}

pub struct Domains {
    keystore: Keystore,
    nodes: BTreeMap<DomainId, Participant>,
    labels: BTreeMap<String, DomainId>,
    /// The reassignments this participant has started.
    pub(crate) journal: Journal,
    /// Those whose current submission did not leave this process.
    pub(crate) unsent: BTreeSet<u64>,
    /// Those this process started, which `HW_DEBUG_REASSIGN_PAUSE` applies to.
    pub(crate) started_here: BTreeSet<u64>,
    /// Those the pause has stopped.
    pub(crate) paused: BTreeSet<u64>,
    pub(crate) pause: Option<Box<dyn FnMut() + Send>>,
}

impl Domains {
    /// Build one node per specification. `link` makes a node's own connection to its
    /// sequencer, `entropy` its source of random bytes.
    pub fn open(
        specs: &[DomainSpec],
        config: &Config,
        data_dir: Option<PathBuf>,
        clock: Arc<dyn Clock>,
        link: impl FnMut(&DomainSpec) -> Box<dyn SequencerLink>,
        entropy: impl FnMut() -> Entropy,
    ) -> Result<Domains, NodeError> {
        let clock_of = move |_: &DomainSpec| clock.clone();
        Domains::open_with_clocks(specs, config, data_dir, clock_of, link, entropy)
    }

    /// `open` with a clock per domain, for an environment whose sequencers do not share
    /// one.
    pub fn open_with_clocks(
        specs: &[DomainSpec],
        config: &Config,
        data_dir: Option<PathBuf>,
        clock_of: impl Fn(&DomainSpec) -> Arc<dyn Clock>,
        mut link: impl FnMut(&DomainSpec) -> Box<dyn SequencerLink>,
        mut entropy: impl FnMut() -> Entropy,
    ) -> Result<Domains, NodeError> {
        let keystore = Keystore::open(data_dir.as_ref().map(|d| d.join("keystore")))
            .map_err(NodeError::Local)?;
        let mut domains = Domains {
            keystore: keystore.clone(),
            nodes: BTreeMap::new(),
            labels: BTreeMap::new(),
            journal: Journal::in_memory(),
            unsent: BTreeSet::new(),
            started_here: BTreeSet::new(),
            paused: BTreeSet::new(),
            pause: None,
        };
        let one = specs.len() == 1;
        for spec in specs {
            let mut connection = link(spec);
            let bytes = connection.genesis().map_err(NodeError::Link)?;
            let genesis: Genesis = from_bytes(&bytes, u32::MAX)
                .map_err(|e| NodeError::Local(format!("undecodable genesis: {e:?}")))?;
            let id = domain_id(&genesis);
            if domains.nodes.contains_key(&id) {
                return Err(NodeError::Local(format!(
                    "domain {} is followed twice",
                    id.to_hex()
                )));
            }
            let domain_dir = data_dir.as_ref().map(|d| {
                if one && d.join("batches.log").exists() {
                    d.clone()
                } else {
                    d.join(id.to_hex())
                }
            });
            let node = Participant::open(
                connection,
                config.clone(),
                NodeParts {
                    keystore: keystore.clone(),
                    domain_dir,
                    data_dir: data_dir.clone(),
                },
                clock_of(spec),
                entropy(),
            )?;
            domains.insert(&spec.label, id, node)?;
        }
        if let Some(dir) = &data_dir {
            domains.journal =
                Journal::open(&dir.join("reassign.journal")).map_err(NodeError::Local)?;
        }
        Ok(domains)
    }

    /// The one domain of an already built node.
    pub fn single(node: Participant) -> Domains {
        let id = domain_id(node.genesis());
        let label = node.genesis().domain_label.clone();
        Domains {
            keystore: node.keystore().clone(),
            nodes: BTreeMap::from([(id, node)]),
            labels: BTreeMap::from([(label, id)]),
            journal: Journal::in_memory(),
            unsent: BTreeSet::new(),
            started_here: BTreeSet::new(),
            paused: BTreeSet::new(),
            pause: None,
        }
    }

    fn insert(&mut self, label: &str, id: DomainId, node: Participant) -> Result<(), NodeError> {
        let label = if label.is_empty() {
            node.genesis().domain_label.clone()
        } else {
            label.to_string()
        };
        if self.labels.insert(label.clone(), id).is_some() {
            return Err(NodeError::Local(format!(
                "domain label {label:?} is given twice"
            )));
        }
        self.nodes.insert(id, node);
        Ok(())
    }

    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    pub fn keystore(&self) -> &Keystore {
        &self.keystore
    }

    /// The followed domains, in id order.
    pub fn ids(&self) -> Vec<DomainId> {
        self.nodes.keys().copied().collect()
    }

    pub fn label_of(&self, id: &DomainId) -> Option<&str> {
        self.labels
            .iter()
            .find(|(_, d)| *d == id)
            .map(|(l, _)| l.as_str())
    }

    fn label_list(&self) -> String {
        self.labels.keys().cloned().collect::<Vec<_>>().join(", ")
    }

    /// The domain a request names, by label or 64-hex id. A request that names none
    /// resolves only when exactly one domain is followed.
    pub fn resolve(&self, name: Option<&str>) -> Result<DomainId, String> {
        let Some(name) = name.filter(|n| !n.is_empty()) else {
            let mut ids = self.nodes.keys();
            return match (ids.next(), ids.next()) {
                (Some(only), None) => Ok(*only),
                _ => Err(format!(
                    "a domain is required; this participant follows: {}",
                    self.label_list()
                )),
            };
        };
        if let Some(id) = self.labels.get(name) {
            return Ok(*id);
        }
        hexfmt::decode(name)
            .and_then(|v| <[u8; 32]>::try_from(v).ok())
            .map(DomainId)
            .filter(|id| self.nodes.contains_key(id))
            .ok_or_else(|| {
                format!(
                    "unknown domain {name:?}; this participant follows: {}",
                    self.label_list()
                )
            })
    }

    pub fn node(&self, id: &DomainId) -> Option<&Participant> {
        self.nodes.get(id)
    }

    pub fn node_mut(&mut self, id: &DomainId) -> Option<&mut Participant> {
        self.nodes.get_mut(id)
    }

    /// Every followed domain, in label order.
    pub fn summaries(&self) -> Vec<DomainSummary> {
        self.labels
            .iter()
            .filter_map(|(label, id)| {
                let (height, state_digest) = self.nodes.get(id)?.health();
                Some(DomainSummary {
                    label: label.clone(),
                    domain_id: *id,
                    height,
                    state_digest,
                })
            })
            .collect()
    }
}
