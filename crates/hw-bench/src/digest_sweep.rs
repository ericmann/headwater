// SPDX-License-Identifier: Apache-2.0

//! `hw-bench digest-sweep`: what recomputing `state_digest` costs as active contracts
//! accumulate, and how fast `build_batch` applies on top of that many contracts. The state
//! is built through the ledger's own `apply` (one party, one `Chain` lane, signed `Iou`
//! creates), so the sweep works whatever the state keeps beside its contracts.

use hw_contracts::iou::IouArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::root_scheme;
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_registration,
    new_submission, party_of,
};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply, build_batch, state_digest};
use hw_types::alg::AlgId;
use hw_types::batch::BatchHeader;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::SubmissionId;
use hw_types::records::{Command, DelegationKind, Envelope, Scope};
use hw_types::reject::Outcome;
use std::hint::black_box;
use std::time::Instant;

const ROOT_SEED: u8 = 31;
const LANE_SEED: [u8; 32] = [32; 32];
const ATTESTOR_SEED: u8 = 33;
/// Record time of the first entry, and the step between entries, in microseconds.
const FIRST_RECORD_TIME: u64 = 1_000_000;
const RECORD_STEP: u64 = 1;
const IOU_AMOUNT: u64 = 1;

/// One row of the sweep.
#[derive(Clone, Debug, PartialEq)]
pub struct DigestRow {
    /// Active `Iou` contracts in the state.
    pub contracts: u64,
    /// The median time of one `state_digest` over that state, in nanoseconds.
    pub digest_ns: u64,
    /// Creates applied through `build_batch` on top of it.
    pub applied: u64,
    pub apply_per_second: f64,
}

fn genesis() -> Genesis {
    Genesis {
        domain_label: "digest-sweep".into(),
        ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    }
}

fn accepted(outcome: Outcome, what: &str) -> Result<(), String> {
    if outcome.is_accepted() {
        Ok(())
    } else {
        Err(format!("the {what} was rejected: {outcome}"))
    }
}

/// A state with one party and one open `Chain` lane, and its signer.
fn setup(config: &Config) -> Result<(State, ChainSigner), String> {
    let mut state = genesis_state(&genesis(), config);
    let root = root_scheme(AlgId::MlDsa65).ok_or("no ml-dsa-65 root scheme")?;
    let keys = root
        .keygen(&vec![ROOT_SEED; root.seed_len()])
        .ok_or("root key generation failed")?;
    let party = party_of(root, &keys);
    accepted(
        apply(
            &mut state,
            FIRST_RECORD_TIME,
            &Envelope::PartyRegistration(new_registration(root, &keys, "sweep")),
        ),
        "registration",
    )?;
    let delegation = new_delegation(
        root,
        &keys,
        DelegationParams {
            party,
            domain: state.domain,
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
            nonce: [1; 16],
        },
    );
    let lane = id_of(&delegation);
    accepted(
        apply(
            &mut state,
            FIRST_RECORD_TIME + RECORD_STEP,
            &Envelope::Delegation(delegation),
        ),
        "delegation",
    )?;
    Ok((state, ChainSigner::new(AlgId::P256, LANE_SEED, party, lane)))
}

/// `count` signed creates, numbered from `first`.
fn presign(state: &State, signer: &mut ChainSigner, first: u64, count: u64) -> Vec<Envelope> {
    (first..first + count)
        .map(|i| {
            let command = Command::Create {
                template: "Iou".into(),
                args: IouArgs {
                    issuer: signer.party,
                    owner: signer.party,
                    amount: IOU_AMOUNT,
                }
                .to_bytes(),
            };
            let mut sid = [0u8; 16];
            sid[..8].copy_from_slice(&i.to_be_bytes());
            let sid = SubmissionId(sid);
            let auth = signer.authorize(&state.domain, &sid, u64::MAX, &command);
            Envelope::Submission(new_submission(
                state.domain,
                sid,
                u64::MAX,
                command,
                vec![auth],
            ))
        })
        .collect()
}

/// The median of the samples.
fn median(mut samples: Vec<u64>) -> u64 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

/// For each contract count: build a state with that many active `Iou`s, time
/// `state_digest` `digest_runs` times, then apply `probe` more creates through
/// `build_batch` in batches of `batch.max_entries`. Fails unless every create is accepted.
pub fn measure(
    config: &Config,
    counts: &[u64],
    digest_runs: usize,
    probe: u64,
) -> Result<Vec<DigestRow>, String> {
    let attestor = MlDsa65Attestor::from_seed(&[ATTESTOR_SEED; 32]);
    let batch_size = usize::try_from(config.batch.max_entries)
        .unwrap_or(1)
        .max(1);
    let mut rows = Vec::new();
    for &contracts in counts {
        let (mut state, mut signer) = setup(config)?;
        let mut t = FIRST_RECORD_TIME * 2;
        for envelope in presign(&state, &mut signer, 0, contracts) {
            accepted(apply(&mut state, t, &envelope), "create")?;
            t += RECORD_STEP;
        }
        let samples: Vec<u64> = (0..digest_runs.max(1))
            .map(|_| {
                let started = Instant::now();
                black_box(state_digest(black_box(&state)));
                started.elapsed().as_nanos() as u64
            })
            .collect();
        let envelopes = presign(&state, &mut signer, contracts, probe);
        let mut entries: Vec<(u64, Envelope)> = envelopes
            .into_iter()
            .map(|e| {
                t += RECORD_STEP;
                (t, e)
            })
            .collect();
        let mut prev: Option<BatchHeader> = None;
        let mut applied = 0u64;
        let mut elapsed = std::time::Duration::ZERO;
        while !entries.is_empty() {
            let rest = entries.split_off(batch_size.min(entries.len()));
            let chunk = std::mem::replace(&mut entries, rest);
            let started = Instant::now();
            let batch = build_batch(&mut state, prev.as_ref(), chunk, &attestor);
            elapsed += started.elapsed();
            applied += batch.entries.iter().filter(|e| e.outcome == 0).count() as u64;
            prev = Some(batch.header);
        }
        if applied != probe {
            return Err(format!(
                "{applied} of {probe} creates were accepted on {contracts} contracts"
            ));
        }
        rows.push(DigestRow {
            contracts,
            digest_ns: median(samples),
            applied,
            apply_per_second: probe as f64 / elapsed.as_secs_f64().max(f64::MIN_POSITIVE),
        });
    }
    Ok(rows)
}

/// The sweep as a Markdown table.
pub fn render(rows: &[DigestRow]) -> String {
    let mut out = String::from(
        "| active contracts | state_digest median ns | creates applied | apply calls per second |\n| --- | --- | --- | --- |\n",
    );
    for r in rows {
        out.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            r.contracts, r.digest_ns, r.applied, r.apply_per_second
        ));
    }
    out
}
