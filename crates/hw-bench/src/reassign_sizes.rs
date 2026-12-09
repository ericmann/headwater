// SPDX-License-Identifier: Apache-2.0

//! The canonical sizes of the records 0.3 adds (SPEC 6.7): the link, the three
//! reassignment commands and the evidence they carry, on a classical and on a
//! post-quantum lane. Sizes come from real records with real signatures and do not
//! depend on the values in them.

use crate::model::ReassignSizeRow;
use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{lane_scheme, root_scheme, seal};
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::build::{
    ChainSigner, StaticSigner, approve_domain_link, assign_command, new_domain_link,
    new_submission, reclaim_command, unassign_command,
};
use hw_ledger::build_batch;
use hw_ledger::evidence::evidence;
use hw_ledger::hashes::domain_id;
use hw_ledger::state::genesis_state;
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::Genesis;
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope, Inbound};
use std::collections::BTreeSet;

/// The lanes measured: the classical default and the post-quantum static lane.
pub const LANES: [AlgId; 2] = [AlgId::P256, AlgId::MlDsa44];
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

/// The evidence for `envelope` as the first of `entries` copies in one attested batch.
/// What the ledger decides about them does not change a size.
fn bundle(genesis: &Genesis, envelope: &Envelope, entries: u64) -> Evidence {
    let mut state = genesis_state(genesis, &Config::default());
    let batch = build_batch(
        &mut state,
        None,
        (0..entries)
            .map(|i| (RECORD_TIME + i, envelope.clone()))
            .collect(),
        &MlDsa65Attestor::from_seed(&[1; 32]),
    );
    evidence(&batch, 0)
}

fn row(alg: AlgId, config: &Config) -> Result<ReassignSizeRow, String> {
    let (source, members) = genesis(config, "coop", 10)?;
    let (target, _) = genesis(config, "main", 30)?;
    let (from, to) = (domain_id(&source), domain_id(&target));
    let mut link = new_domain_link(from, target.clone(), Inbound::Any, true, [5; 16]);
    for (i, keys) in (0..config.governance.threshold).zip(&members) {
        approve_domain_link(&mut link, i, keys);
    }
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
    let sizes: Vec<u64> = BATCHES
        .iter()
        .map(|n| to_bytes(&bundle(&source, &unassign, *n)).len() as u64)
        .collect();
    let carried = bundle(&source, &unassign, 1);
    let attestation = carried.attestation.len() as u64;
    let assign = signed(alg, to, assign_command(contract, carried))?;
    let reclaim = signed(alg, from, reclaim_command(bundle(&target, &assign, 1)))?;
    let assign_bytes = to_bytes(&assign).len() as u64;
    Ok(ReassignSizeRow {
        lane: alg.name().to_string(),
        domain_link_bytes: to_bytes(&Envelope::DomainLink(link)).len() as u64,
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
    LANES.iter().map(|alg| row(*alg, &config)).collect()
}
