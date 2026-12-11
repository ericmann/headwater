// SPDX-License-Identifier: Apache-2.0

//! What a network scenario needs: three domains and three participants
//! (`docs/scenarios.md`, the network preamble). Participant a follows `coop` and
//! `main`, b `bank` and `main`, c `main`.

use super::adversary_api::AdversaryApi;
use super::env::{Located, Who};
use super::iou_create;
use super::transcript::Transcript;
use crate::client::{CommandRequest, ParticipantApi};
use crate::governance::domain_link_record;
use hw_crypto::traits::KeyPair;
use hw_ledger::hashes::{domain_id, genesis_id};
use hw_participant::{LaneKind, LaneRequest};
use hw_types::batch::{Batch, Evidence};
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::Genesis;
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{DomainLink, Envelope, Inbound};
use hw_types::reject::{Outcome, Reject};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    Coop,
    Bank,
    Main,
}

impl Domain {
    pub const ALL: [Domain; 3] = [Domain::Coop, Domain::Bank, Domain::Main];

    pub fn label(self) -> &'static str {
        match self {
            Domain::Coop => "coop",
            Domain::Bank => "bank",
            Domain::Main => "main",
        }
    }

    /// The domains participant `who` follows.
    pub fn followed_by(who: Who) -> &'static [Domain] {
        match who {
            Who::A => &[Domain::Coop, Domain::Main],
            Who::B => &[Domain::Bank, Domain::Main],
            Who::C => &[Domain::Main],
        }
    }
}

pub trait NetEnv {
    fn participant(&mut self, who: Who) -> &mut dyn ParticipantApi;
    /// Order everything queued on every domain, bring every participant up to date and
    /// let the reassignment orchestrators act.
    fn settle(&mut self);
    /// Let `ms` of the environment's own time pass.
    fn wait_ms(&mut self, ms: u64);
    /// The current time on one domain, in microseconds.
    fn now_micros(&mut self, domain: Domain) -> u64;
    /// One domain's batches with height at or above `from`.
    fn batches(&mut self, domain: Domain, from: u64) -> Vec<Batch>;
    fn genesis(&mut self, domain: Domain) -> Genesis;
    /// A domain's genesis of either version; the default is the version-1 `genesis`.
    fn domain_genesis(&mut self, domain: Domain) -> hw_types::genesis::DomainGenesis {
        hw_types::genesis::DomainGenesis::V1(self.genesis(domain))
    }
    /// Send canonical envelope bytes straight to a domain's sequencer, unsealed.
    fn submit_raw(&mut self, domain: Domain, bytes: &[u8]) -> Result<(), String>;
    /// The private key for a public key a participant escrowed, if any.
    fn escrow_secret(&mut self, pk: &[u8]) -> Option<Vec<u8>>;
    fn config(&self) -> &Config;
    /// The member keys of one domain's governance.
    fn governance_keys(&mut self, domain: Domain) -> Vec<KeyPair>;
    /// Schedule a quantum day on one domain, approved by `signers` of its members, and
    /// return the outcome its ledger gave it.
    fn schedule_quantum_day(&mut self, domain: Domain, effective: u64, signers: &[u32]) -> Outcome;
    /// The simulated quantum adversary, when this environment has one.
    fn adversary(&mut self) -> Option<&mut dyn AdversaryApi>;

    /// Where one domain's feed sequenced exactly these envelope bytes: `(record time,
    /// outcome, height)`. The last such entry wins.
    fn outcome_of(&mut self, domain: Domain, envelope: &[u8]) -> Option<(u64, Outcome, u64)> {
        let mut found = None;
        for batch in self.batches(domain, 1) {
            let height = batch.header.height;
            for entry in &batch.entries {
                if to_bytes(&entry.envelope) == envelope
                    && let Some(outcome) = entry.outcome()
                {
                    found = Some((entry.record_time, outcome, height));
                }
            }
        }
        found
    }

    /// Submit a link record to `domain` and return the outcome. One that is never
    /// sequenced reads as a malformed record.
    fn submit_link(&mut self, domain: Domain, link: &DomainLink) -> Outcome {
        let unsequenced = Outcome::Rejected(Reject::Malformed);
        let bytes = to_bytes(&Envelope::DomainLink(link.clone()));
        if self.submit_raw(domain, &bytes).is_err() {
            return unsequenced;
        }
        self.settle();
        self.outcome_of(domain, &bytes)
            .map_or(unsequenced, |(_, outcome, _)| outcome)
    }
}

/// The links of the network preamble: `coop` and `main`, and `bank` and `main`, in both
/// directions, each accepting anything.
pub fn establish_links(env: &mut dyn NetEnv) -> Result<(), String> {
    let pairs = [
        (Domain::Coop, Domain::Main),
        (Domain::Main, Domain::Coop),
        (Domain::Bank, Domain::Main),
        (Domain::Main, Domain::Bank),
    ];
    for (nonce, (from, to)) in (1u8..).zip(pairs) {
        let own = domain_id(&env.genesis(from));
        let peer = env.genesis(to);
        let signers: Vec<u32> = (0..env.config().governance.threshold).collect();
        let keys = env.governance_keys(from);
        let record =
            domain_link_record(own, peer, Inbound::Any, true, [nonce; 16], &keys, &signers)
                .map_err(|e| e.to_string())?;
        let Envelope::DomainLink(link) = record else {
            return Err("not a link record".into());
        };
        let outcome = env.submit_link(from, &link);
        if !outcome.is_accepted() {
            return Err(format!(
                "the link of {} to {} was refused: {outcome}",
                from.label(),
                to.label()
            ));
        }
    }
    Ok(())
}

// ---- what the network scenarios share ----------------------------------------------------

/// Participant `who`, with later calls scoped to `domain`.
pub fn on(
    env: &mut dyn NetEnv,
    who: Who,
    domain: Domain,
) -> Result<&mut dyn ParticipantApi, String> {
    let api = env.participant(who);
    api.select_domain(Some(domain.label()))
        .map_err(|e| e.to_string())?;
    Ok(api)
}

/// Every entry of one domain's feed, in order.
pub fn entries(env: &mut dyn NetEnv, domain: Domain) -> Vec<Located> {
    env.batches(domain, 1)
        .into_iter()
        .flat_map(|b| {
            let height = b.header.height;
            b.entries
                .into_iter()
                .enumerate()
                .map(move |(index, entry)| Located {
                    entry,
                    height,
                    index,
                })
        })
        .collect()
}

/// The last entry of one domain whose envelope satisfies `pred`.
pub fn last_entry(
    env: &mut dyn NetEnv,
    domain: Domain,
    pred: impl Fn(&Envelope) -> bool,
) -> Option<Located> {
    entries(env, domain)
        .into_iter()
        .rev()
        .find(|l| pred(&l.entry.envelope))
}

/// Where one domain ordered a submission.
pub fn submission_entry(
    env: &mut dyn NetEnv,
    domain: Domain,
    id: &SubmissionId,
) -> Option<Located> {
    last_entry(
        env,
        domain,
        |e| matches!(e, Envelope::Submission(s) if s.submission_id == *id),
    )
}

/// A party made on `who`'s `home` domain and relayed to each of `also`.
pub fn register(
    env: &mut dyn NetEnv,
    who: Who,
    label: &str,
    home: Domain,
    also: &[Domain],
) -> Result<PartyId, String> {
    let api = on(env, who, home)?;
    let party = api.create_party(label).map_err(|e| e.to_string())?;
    let registration = api.registration(party).map_err(|e| e.to_string())?;
    env.settle();
    for domain in also {
        on(env, who, *domain)?
            .relay_registration(&registration)
            .map_err(|e| e.to_string())?;
        env.settle();
    }
    Ok(party)
}

/// One lane for `party` on `domain`.
pub fn lane(
    env: &mut dyn NetEnv,
    who: Who,
    party: PartyId,
    domain: Domain,
    kind: LaneKind,
) -> Result<DelegationId, String> {
    let request = LaneRequest {
        count: 1,
        kind: Some(kind),
        ..LaneRequest::default()
    };
    let ids = on(env, who, domain)?
        .create_lanes(party, &request)
        .map_err(|e| e.to_string())?;
    env.settle();
    ids.first()
        .copied()
        .ok_or_else(|| "no lane was made".into())
}

/// Submit through `who` on `domain`, let the network order it, read the entry back from
/// that domain's feed, and print what its ledger produced.
pub fn submit_and_read(
    env: &mut dyn NetEnv,
    who: Who,
    domain: Domain,
    request: &CommandRequest,
    t: &mut Transcript,
    what: &str,
) -> Result<Located, String> {
    let sid = on(env, who, domain)?
        .submit_command(request)
        .map_err(|e| e.to_string())?;
    env.settle();
    let loc = submission_entry(env, domain, &sid).ok_or("the submission is not in the feed")?;
    t.event(loc.entry.record_time, what);
    t.outcome(loc.entry.record_time, &loc.outcome(), loc.height);
    Ok(loc)
}

/// Send envelope bytes to `domain` as they are, order them, and print what its ledger
/// produced.
pub fn send_bytes(
    env: &mut dyn NetEnv,
    domain: Domain,
    bytes: &[u8],
    t: &mut Transcript,
    what: &str,
) -> Result<Outcome, String> {
    env.submit_raw(domain, bytes)?;
    env.settle();
    let (record_time, outcome, height) = env
        .outcome_of(domain, bytes)
        .ok_or("the record is not in the feed")?;
    t.event(record_time, what);
    t.outcome(record_time, &outcome, height);
    Ok(outcome)
}

/// The domain id of one domain, of either genesis version.
pub fn id_of(env: &mut dyn NetEnv, domain: Domain) -> DomainId {
    genesis_id(&env.domain_genesis(domain))
}

/// The active contracts `who` sees on `domain`.
pub fn active(env: &mut dyn NetEnv, who: Who, domain: Domain) -> Result<Vec<Contract>, String> {
    let list = on(env, who, domain)?
        .contracts(None, None)
        .map_err(|e| e.to_string())?;
    Ok(list
        .into_iter()
        .map(|c| Contract {
            id: c.id,
            template: c.template,
            args: c.args,
            signatories: c.signatories.into_iter().collect(),
            observers: c.observers.into_iter().collect(),
            created_at: c.created_at,
        })
        .collect())
}

/// Create `Iou { issuer, owner, amount }` on `domain` and return the contract.
pub fn issue(
    env: &mut dyn NetEnv,
    who: Who,
    domain: Domain,
    terms: (PartyId, PartyId, u64),
    t: &mut Transcript,
    what: &str,
) -> Result<Contract, String> {
    let (issuer, owner, amount) = terms;
    let before: Vec<ContractId> = active(env, who, domain)?.iter().map(|c| c.id).collect();
    let request = CommandRequest::new(issuer, iou_create(issuer, owner, amount));
    submit_and_read(env, who, domain, &request, t, what)?;
    active(env, who, domain)?
        .into_iter()
        .find(|c| !before.contains(&c.id))
        .ok_or_else(|| "the Iou is not in the store".into())
}

/// The evidence bundle `who` holds for a submission of `domain`.
pub fn evidence(
    env: &mut dyn NetEnv,
    who: Who,
    domain: Domain,
    id: SubmissionId,
) -> Result<Evidence, String> {
    on(env, who, domain)?
        .evidence(id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "no evidence for the submission".into())
}

/// The submission id of a sequenced entry.
pub fn submission_id(located: &Located) -> Result<SubmissionId, String> {
    match &located.entry.envelope {
        Envelope::Submission(s) => Ok(s.submission_id),
        _ => Err("not a submission".into()),
    }
}
