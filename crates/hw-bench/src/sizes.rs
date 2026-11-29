// SPDX-License-Identifier: Apache-2.0

//! Measurement 1 (bytes per transaction, per mode) and the static half of
//! measurement 7 (bytes and verify time of one delegation, per root algorithm).

use crate::model::{
    DelegationRow, MODE_DIRECT_ECDSA, MODE_DIRECT_FALCON512, MODE_DIRECT_MLDSA44,
    MODE_HEADWATER_ED25519, MODE_HEADWATER_P256, SchemeRow, SizeRow,
};
use crate::primitives::{summary, time_ns};
use crate::sweeps::Counts;
use hw_contracts::iou::TransferArgs;
use hw_crypto::falcon::Falcon512;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, StaticSigner, first_commitment, new_delegation, new_submission,
    party_of,
};
use hw_ledger::hashes::delegation_hash;
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, DelegationKind, Envelope, Scope};
use std::hint::black_box;

/// Placeholder ids: the sizes of a record do not depend on the values.
const DOMAIN: DomainId = DomainId([7; 32]);
const PARTY: PartyId = PartyId([1; 32]);
const LANE: DelegationId = DelegationId([9; 32]);
const SUBMISSION: SubmissionId = SubmissionId([3; 16]);
const CONTRACT: ContractId = ContractId([4; 32]);
const NEW_OWNER: PartyId = PartyId([2; 32]);
const LANE_SEED: [u8; 32] = [6; 32];
/// A time far ahead, for `max_sequencing_time`; the value does not change the size.
const MAX_SEQUENCING_TIME: u64 = u64::MAX;

fn transfer() -> Command {
    Command::Exercise {
        contract_id: CONTRACT,
        choice: "Transfer".into(),
        args: TransferArgs {
            new_owner: NEW_OWNER,
        }
        .to_bytes(),
    }
}

fn size_row(mode: &str, auth: Authorization, command: Command, not_wired: bool) -> SizeRow {
    let core = auth.pk.len() + auth.sig.len() + auth.c_next.len();
    let authorization_bytes = to_bytes(&auth).len();
    let envelope = Envelope::Submission(new_submission(
        DOMAIN,
        SUBMISSION,
        MAX_SEQUENCING_TIME,
        command,
        vec![auth],
    ));
    SizeRow {
        mode: mode.to_string(),
        authorization_bytes: authorization_bytes as u64,
        core_bytes: core as u64,
        envelope_bytes: to_bytes(&envelope).len() as u64,
        not_wired_into_ledger: not_wired,
    }
}

fn chain_row(mode: &str, alg: AlgId) -> SizeRow {
    let command = transfer();
    let mut signer = ChainSigner::new(alg, LANE_SEED, PARTY, LANE);
    let auth = signer.authorize(&DOMAIN, &SUBMISSION, MAX_SEQUENCING_TIME, &command);
    size_row(mode, auth, command, false)
}

fn static_row(mode: &str, alg: AlgId) -> Result<SizeRow, String> {
    let scheme = lane_scheme(alg).ok_or_else(|| format!("no lane scheme for {}", alg.name()))?;
    let mut candidate = LANE_SEED;
    let keys = loop {
        if let Some(k) = scheme.keypair_from_bytes(&candidate) {
            break k;
        }
        candidate[0] = candidate[0].wrapping_add(1);
    };
    let command = transfer();
    let signer = StaticSigner {
        alg,
        keys,
        party: PARTY,
        delegation_id: LANE,
    };
    let auth = signer.authorize(&DOMAIN, &SUBMISSION, MAX_SEQUENCING_TIME, &command);
    Ok(size_row(mode, auth, command, false))
}

/// Falcon-512 is measured for size only: a signature of the real length and an empty
/// `pk`, in the same `Authorization` shape as a `Static` lane.
fn falcon_row() -> Result<SizeRow, String> {
    let falcon = Falcon512;
    let keys = falcon.keygen();
    let sig = falcon
        .sign(&keys.sk, &[0u8; 32])
        .ok_or("falcon signing failed")?;
    let auth = Authorization {
        party: PARTY,
        delegation_id: LANE,
        index: 0,
        pk: Vec::new(),
        c_next: [0u8; 32],
        sig,
    };
    Ok(size_row(MODE_DIRECT_FALCON512, auth, transfer(), true))
}

/// The size of a public key and of a signature, taken from a real key pair and a real
/// signature over a fixed message, for every PROTO section 3 scheme that has sizes and for
/// the Falcon-512 baseline.
pub fn measure_schemes() -> Result<Vec<SchemeRow>, String> {
    const MESSAGE: [u8; 32] = [0x5a; 32];
    let mut rows = Vec::new();
    for alg in [AlgId::SlhDsaSha2_128s, AlgId::MlDsa65] {
        let scheme =
            root_scheme(alg).ok_or_else(|| format!("no root scheme for {}", alg.name()))?;
        let keys = scheme
            .keygen(&vec![7; scheme.seed_len()])
            .ok_or("root key generation failed")?;
        let sig = scheme
            .sign(&keys.sk, &MESSAGE)
            .ok_or_else(|| format!("{} signing failed", alg.name()))?;
        rows.push(SchemeRow {
            scheme: alg.name().to_string(),
            pk_bytes: keys.pk.len() as u64,
            sig_bytes: sig.len() as u64,
        });
    }
    for alg in [AlgId::P256, AlgId::Ed25519, AlgId::MlDsa44] {
        let scheme =
            lane_scheme(alg).ok_or_else(|| format!("no lane scheme for {}", alg.name()))?;
        let mut candidate = LANE_SEED;
        let keys = loop {
            if let Some(k) = scheme.keypair_from_bytes(&candidate) {
                break k;
            }
            candidate[0] = candidate[0].wrapping_add(1);
        };
        let sig = scheme
            .sign(&keys.sk, &MESSAGE)
            .ok_or_else(|| format!("{} signing failed", alg.name()))?;
        rows.push(SchemeRow {
            scheme: alg.name().to_string(),
            pk_bytes: keys.pk.len() as u64,
            sig_bytes: sig.len() as u64,
        });
    }
    let falcon = Falcon512;
    let keys = falcon.keygen();
    let sig = falcon
        .sign(&keys.sk, &MESSAGE)
        .ok_or("falcon signing failed")?;
    rows.push(SchemeRow {
        scheme: "falcon-512".to_string(),
        pk_bytes: keys.pk.len() as u64,
        sig_bytes: sig.len() as u64,
    });
    Ok(rows)
}

/// Measurement 1, one row per mode.
pub fn measure_sizes() -> Result<Vec<SizeRow>, String> {
    Ok(vec![
        chain_row(MODE_HEADWATER_P256, AlgId::P256),
        chain_row(MODE_HEADWATER_ED25519, AlgId::Ed25519),
        static_row(MODE_DIRECT_ECDSA, AlgId::P256)?,
        static_row(MODE_DIRECT_MLDSA44, AlgId::MlDsa44)?,
        falcon_row()?,
    ])
}

/// Measurement 7, static part: one `Chain` delegation per root algorithm, its
/// canonical size and the time to verify its root signature.
pub fn measure_delegations(counts: Counts) -> Result<Vec<DelegationRow>, String> {
    let mut rows = Vec::new();
    for alg in [AlgId::SlhDsaSha2_128s, AlgId::MlDsa65] {
        let scheme =
            root_scheme(alg).ok_or_else(|| format!("no root scheme for {}", alg.name()))?;
        let keys = scheme
            .keygen(&vec![5; scheme.seed_len()])
            .ok_or("root key generation failed")?;
        let party = party_of(scheme, &keys);
        let d = new_delegation(
            scheme,
            &keys,
            DelegationParams {
                party,
                domain: DOMAIN,
                kind: DelegationKind::Chain {
                    alg: AlgId::P256.to_u8(),
                    c1: first_commitment(AlgId::P256, &LANE_SEED),
                },
                scope: Scope {
                    templates: Vec::new(),
                    max_amount: None,
                },
                not_before: 0,
                not_after: u64::MAX,
                max_uses: u64::MAX,
                supersedes: None,
                nonce: [8; 16],
            },
        );
        let hash = delegation_hash(&d);
        if !scheme.verify(&keys.pk, &hash, &d.root_sig) {
            return Err(format!("the {} delegation does not verify", alg.name()));
        }
        let samples = time_ns(counts.ops, |_| {
            black_box(scheme.verify(&keys.pk, &hash, &d.root_sig));
        });
        let (median, p99) = summary(&samples);
        rows.push(DelegationRow {
            root_alg: alg.name().to_string(),
            delegation_bytes: to_bytes(&d).len() as u64,
            verify_count: samples.len() as u64,
            verify_median_ns: median,
            verify_p99_ns: p99,
        });
    }
    Ok(rows)
}
