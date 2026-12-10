// SPDX-License-Identifier: Apache-2.0

//! The canonical sizes of the records 0.3 adds (SPEC 6.7): the link, the three
//! reassignment commands and the evidence they carry, on a classical and on a
//! post-quantum lane. Sizes come from real records with real signatures and do not
//! depend on the values in them.

use crate::model::{PROFILE_CNSA, ReassignSizeRow};
use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{attestor, governance_scheme, lane_scheme, root_scheme, seal, seal2};
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::State;
use hw_ledger::build::{
    ChainSigner, StaticSigner, approve_domain_link, approve_domain_link2, assign_command,
    new_domain_link, new_domain_link2, new_submission, reclaim_command, unassign_command,
};
use hw_ledger::build_batch;
use hw_ledger::evidence::evidence;
use hw_ledger::hashes::{domain_id, domain_id_v2};
use hw_ledger::state::genesis_state_of;
use hw_types::alg::{AlgId, Profile, Role};
use hw_types::batch::Evidence;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::{DomainGenesis, Genesis, Genesis2};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope, Inbound};
use std::collections::BTreeSet;

/// The lanes measured: the classical default and the post-quantum static lane.
pub const LANES: [AlgId; 2] = [AlgId::P256, AlgId::MlDsa44];
/// The lanes measured in a `cnsa` domain.
pub const CNSA_LANES: [AlgId; 2] = [AlgId::P384, AlgId::StaticMlDsa87];
/// The entries of the batches whose unassign evidence is measured.
pub const BATCHES: [u64; 3] = [1, 16, 256];

const PARTY: PartyId = PartyId([1; 32]);
const ISSUER: PartyId = PartyId([2; 32]);
const LANE: DelegationId = DelegationId([9; 32]);
const SUBMISSION: SubmissionId = SubmissionId([3; 16]);
const CONTRACT: ContractId = ContractId([4; 32]);
const LANE_SEED: [u8; 32] = [6; 32];
const RECORD_TIME: u64 = 1_000;
const MAX_SEQUENCING_TIME: u64 = u64::MAX;
const PPM: u64 = 1_000_000;

/// A domain's genesis with the default governance, as a sequencer would make it.
fn genesis(config: &Config, label: &str, seed: u8) -> Result<(Genesis, Vec<KeyPair>), String> {
    let scheme = root_scheme(AlgId::MlDsa65).ok_or("no ML-DSA-65 scheme")?;
    let members = (0..config.governance.members)
        .map(|i| {
            scheme
                .keygen(&vec![seed + i as u8; scheme.seed_len()])
                .ok_or_else(|| "governance key generation failed".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let sealing = seal().keygen(&[seed; 96]);
    let made = Genesis {
        domain_label: label.to_string(),
        ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
        ordering_pk: MlDsa65Attestor::from_seed(&[seed; 32]).public_key(),
        seal_classical_pk: sealing.x25519_pk,
        seal_kem_pk: sealing.mlkem_pk,
        governance: members.iter().map(|k| k.pk.clone()).collect(),
        threshold: config.governance.threshold,
        created_at: RECORD_TIME,
    };
    Ok((made, members))
}

/// `command` in a submission authorized once on a lane of `alg`.
fn signed(alg: AlgId, domain: DomainId, command: Command) -> Result<Envelope, String> {
    let authorization = if alg.is_classical() {
        let mut signer = ChainSigner::new(alg, LANE_SEED, PARTY, LANE);
        signer.authorize(&domain, &SUBMISSION, MAX_SEQUENCING_TIME, &command)
    } else {
        let scheme = lane_scheme(alg).ok_or_else(|| format!("no scheme for {}", alg.name()))?;
        let signer = StaticSigner {
            alg,
            keys: scheme
                .keypair_from_bytes(&LANE_SEED)
                .ok_or("lane key generation failed")?,
            party: PARTY,
            delegation_id: LANE,
        };
        signer.authorize(&domain, &SUBMISSION, MAX_SEQUENCING_TIME, &command)
    };
    Ok(Envelope::Submission(new_submission(
        domain,
        SUBMISSION,
        MAX_SEQUENCING_TIME,
        command,
        vec![authorization],
    )))
}

/// A domain to measure in: its genesis, the governance keys that approve its links, and the
/// ordering key that attests its batches.
pub(crate) struct World {
    pub genesis: DomainGenesis,
    pub members: Vec<KeyPair>,
    attestor: Box<dyn Attestor + Send>,
    config: Config,
}

impl World {
    /// A version-1 domain with the default governance, as `genesis` makes it.
    fn default_profile(config: &Config, label: &str, seed: u8) -> Result<World, String> {
        let (g, members) = genesis(config, label, seed)?;
        Ok(World {
            genesis: DomainGenesis::V1(g),
            members,
            attestor: Box::new(MlDsa65Attestor::from_seed(&[1; 32])),
            config: config.clone(),
        })
    }

    /// A version-2 domain of the `cnsa` profile: its rows are the profile's, its keys are
    /// made here from fixed seeds.
    pub(crate) fn cnsa(config: &Config, label: &str, seed: u8) -> Result<World, String> {
        let p = Profile::Cnsa;
        let ordering = attestor(p.row(Role::Ordering), &[seed; 32]).ok_or("no ordering scheme")?;
        let scheme = governance_scheme(p.row(Role::Governance)).ok_or("no governance scheme")?;
        let members = (0..config.governance.members)
            .map(|i| {
                scheme
                    .keygen(&vec![seed + i as u8; scheme.seed_len()])
                    .ok_or_else(|| "governance key generation failed".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let sealer = seal2(p.row(Role::Seal)).ok_or("no sealing scheme")?;
        let sealing = sealer
            .keygen(&vec![seed; sealer.seed_len()])
            .ok_or("sealing key generation failed")?;
        let ids = |role| vec![p.row(role).to_u8()];
        let genesis = Genesis2 {
            domain_label: label.to_string(),
            ordering_alg: p.row(Role::Ordering).to_u8(),
            ordering_pk: ordering.public_key(),
            seal_alg: p.row(Role::Seal).to_u8(),
            seal_classical_pk: sealing.classical_pk,
            seal_kem_pk: sealing.kem_pk,
            governance_alg: p.row(Role::Governance).to_u8(),
            governance: members.iter().map(|k| k.pk.clone()).collect(),
            threshold: config.governance.threshold,
            root_algs: ids(Role::Root),
            chain_algs: ids(Role::ChainLane),
            static_algs: ids(Role::StaticLane),
            created_at: RECORD_TIME,
        };
        Ok(World {
            genesis: DomainGenesis::V2(genesis),
            members,
            attestor: ordering,
            config: config.clone(),
        })
    }

    /// The state of the domain at genesis.
    pub(crate) fn state(&self) -> Result<State, String> {
        genesis_state_of(&self.genesis, &self.config).map_err(|e| e.to_string())
    }

    /// The domain's ordering key, which signs its batches.
    pub(crate) fn into_attestor(self) -> Box<dyn Attestor> {
        self.attestor
    }

    pub(crate) fn id(&self) -> DomainId {
        match &self.genesis {
            DomainGenesis::V1(g) => domain_id(g),
            DomainGenesis::V2(g) => domain_id_v2(g),
        }
    }

    /// The evidence for `envelope` as the first of `entries` copies in one attested batch.
    /// What the ledger decides about them does not change a size.
    pub(crate) fn bundle(&self, envelope: &Envelope, entries: u64) -> Result<Evidence, String> {
        let mut state = genesis_state_of(&self.genesis, &self.config).map_err(|e| e.to_string())?;
        let batch = build_batch(
            &mut state,
            None,
            (0..entries)
                .map(|i| (RECORD_TIME + i, envelope.clone()))
                .collect(),
            self.attestor.as_ref(),
        );
        Ok(evidence(&batch, 0))
    }

    /// A link to `peer` with the threshold of approvals, in the form of this domain's version.
    fn link(&self, peer: &World) -> Result<Envelope, String> {
        let from = self.id();
        match (&self.genesis, &peer.genesis) {
            (DomainGenesis::V1(_), DomainGenesis::V1(p)) => {
                let mut link = new_domain_link(from, p.clone(), Inbound::Any, true, [5; 16]);
                for (i, keys) in (0..self.config.governance.threshold).zip(&self.members) {
                    approve_domain_link(&mut link, i, keys);
                }
                Ok(Envelope::DomainLink(link))
            }
            (DomainGenesis::V2(_), DomainGenesis::V2(p)) => {
                let mut link = new_domain_link2(from, p.clone(), Inbound::Any, true, [5; 16]);
                for (i, keys) in (0..self.config.governance.threshold).zip(&self.members) {
                    approve_domain_link2(&mut link, i, keys);
                }
                Ok(Envelope::DomainLink2(link))
            }
            _ => Err("a link between domains of two genesis versions".to_string()),
        }
    }
}

/// The sizes of the reassignment records of one lane between `source` and `target`.
fn row(
    alg: AlgId,
    source: &World,
    target: &World,
    profile: Option<&str>,
) -> Result<ReassignSizeRow, String> {
    let (from, to) = (source.id(), target.id());
    let link = source.link(target)?;
    let contract = Contract {
        id: CONTRACT,
        template: "Iou".into(),
        args: IouArgs {
            issuer: ISSUER,
            owner: PARTY,
            amount: 100,
        }
        .to_bytes(),
        signatories: BTreeSet::from([ISSUER]),
        observers: BTreeSet::from([PARTY]),
        created_at: RECORD_TIME,
    };
    let unassign = signed(alg, from, unassign_command(&contract, to))?;
    let sizes = BATCHES
        .iter()
        .map(|n| Ok(to_bytes(&source.bundle(&unassign, *n)?).len() as u64))
        .collect::<Result<Vec<u64>, String>>()?;
    let carried = source.bundle(&unassign, 1)?;
    let attestation = carried.attestation.len() as u64;
    let assign = signed(alg, to, assign_command(contract, carried))?;
    let reclaim = signed(alg, from, reclaim_command(target.bundle(&assign, 1)?))?;
    let assign_bytes = to_bytes(&assign).len() as u64;
    Ok(ReassignSizeRow {
        profile: profile.map(str::to_string),
        lane: alg.name().to_string(),
        domain_link_bytes: to_bytes(&link).len() as u64,
        unassign_bytes: to_bytes(&unassign).len() as u64,
        evidence_1_bytes: sizes[0],
        evidence_16_bytes: sizes[1],
        evidence_256_bytes: sizes[2],
        assign_bytes,
        reclaim_bytes: to_bytes(&reclaim).len() as u64,
        assign_attestation_share_ppm: attestation * PPM / assign_bytes.max(1),
    })
}

/// One row per measured lane.
pub fn measure() -> Result<Vec<ReassignSizeRow>, String> {
    let config = Config::default();
    let source = World::default_profile(&config, "coop", 10)?;
    let target = World::default_profile(&config, "main", 30)?;
    LANES
        .iter()
        .map(|alg| row(*alg, &source, &target, None))
        .collect()
}

/// One row per lane of a `cnsa` domain moving a contract to another `cnsa` domain.
pub fn measure_cnsa() -> Result<Vec<ReassignSizeRow>, String> {
    let config = Config::default();
    let source = World::cnsa(&config, "coop", 10)?;
    let target = World::cnsa(&config, "main", 30)?;
    CNSA_LANES
        .iter()
        .map(|alg| row(*alg, &source, &target, Some(PROFILE_CNSA)))
        .collect()
}
