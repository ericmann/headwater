// SPDX-License-Identifier: Apache-2.0

//! Measurement 3: `apply` calls per second through `build_batch`, per mode, single
//! thread. Every submission is built and signed before the clock starts; only
//! `build_batch` is timed.

use crate::model::{
    MODE_CNSA_P384, MODE_CNSA_STATIC_MLDSA87, MODE_DIRECT_ECDSA, MODE_DIRECT_FALCON512,
    MODE_DIRECT_MLDSA44, MODE_DIRECT_MLDSA87, MODE_HEADWATER_ED25519, MODE_HEADWATER_P256,
    PROFILE_CNSA, ThroughputRow,
};
use crate::reassign_sizes::World;
use hw_contracts::iou::IouArgs;
use hw_crypto::falcon::Falcon512;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_crypto::traits::{Attestor, KeyPair};
use hw_ledger::build::{
    ChainSigner, DelegationParams, StaticSigner, first_commitment, id_of, new_delegation,
    new_registration, new_submission, party_of,
};
use hw_ledger::hashes::{command_hash, tx_hash};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply, build_batch};
use hw_types::alg::AlgId;
use hw_types::batch::BatchHeader;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, DelegationKind, Envelope, Scope};
use hw_types::reject::Outcome;
use std::time::Instant;

/// The modes the ledger runs in a `default` domain, in report order. Falcon is never wired in.
pub const LEDGER_MODES: [&str; 5] = [
    MODE_HEADWATER_P256,
    MODE_HEADWATER_ED25519,
    MODE_DIRECT_ECDSA,
    MODE_DIRECT_MLDSA44,
    MODE_DIRECT_MLDSA87,
];

/// The modes of a `cnsa` domain.
pub const CNSA_MODES: [&str; 2] = [MODE_CNSA_P384, MODE_CNSA_STATIC_MLDSA87];

/// Seeds for the setup keys; any fixed values would do.
const ROOT_SEED: u8 = 21;
const LANE_SEED: u8 = 22;
const ATTESTOR_SEED: u8 = 23;
/// Record time of the first entry, in microseconds, and the step between entries.
const FIRST_RECORD_TIME: u64 = 1_000_000;
const RECORD_STEP: u64 = 1;
/// Amount of every benchmarked `Iou`.
const IOU_AMOUNT: u64 = 1;

enum Lane {
    Chain(ChainSigner),
    Static(StaticSigner),
}

struct Party {
    id: PartyId,
    lane: Lane,
}

fn genesis() -> Genesis {
    Genesis {
        domain_label: "bench".into(),
        ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    }
}

/// The lane algorithm and kind of a ledger mode.
fn mode_lane(mode: &str) -> Result<(AlgId, bool), String> {
    match mode {
        MODE_HEADWATER_P256 => Ok((AlgId::P256, false)),
        MODE_HEADWATER_ED25519 => Ok((AlgId::Ed25519, false)),
        MODE_DIRECT_ECDSA => Ok((AlgId::P256, true)),
        MODE_DIRECT_MLDSA44 => Ok((AlgId::MlDsa44, true)),
        MODE_DIRECT_MLDSA87 | MODE_CNSA_STATIC_MLDSA87 => Ok((AlgId::StaticMlDsa87, true)),
        MODE_CNSA_P384 => Ok((AlgId::P384, false)),
        other => Err(format!("{other} does not run through the ledger")),
    }
}

/// Whether a mode runs in a `cnsa` domain.
fn is_cnsa(mode: &str) -> bool {
    CNSA_MODES.contains(&mode)
}

/// The config a mode builds its state from: only `direct-ecdsa` sets
/// `bench.allow_classical_static`; every other mode runs under the caller's config.
pub fn mode_config(mode: &str, base: &Config) -> Config {
    let mut config = base.clone();
    if mode == MODE_DIRECT_ECDSA {
        config.bench.allow_classical_static = true;
    }
    config
}

fn static_keys(alg: AlgId, seed: u8) -> Result<KeyPair, String> {
    let scheme = lane_scheme(alg).ok_or_else(|| format!("no lane scheme for {}", alg.name()))?;
    let mut candidate = vec![seed; scheme.candidate_len()];
    for _ in 0..=u8::MAX {
        if let Some(k) = scheme.keypair_from_candidate(&candidate) {
            return Ok(k);
        }
        candidate[0] = candidate[0].wrapping_add(1);
    }
    Err(format!("no valid {} key in 256 candidates", alg.name()))
}

/// Register `parties` parties and give each one lane of the mode's kind, applying the records
/// to `state`. The roots are the domain's: `ml-dsa-65`, or `ml-dsa-87` in a `cnsa` domain. Any
/// rejection is an error.
fn setup(state: &mut State, mode: &str, parties: u32) -> Result<Vec<Party>, String> {
    let (alg, is_static) = mode_lane(mode)?;
    let root_alg = if is_cnsa(mode) {
        AlgId::MlDsa87
    } else {
        AlgId::MlDsa65
    };
    let root =
        root_scheme(root_alg).ok_or_else(|| format!("no {} root scheme", root_alg.name()))?;
    let mut out = Vec::new();
    let mut t = FIRST_RECORD_TIME;
    for n in 0..parties {
        let seed = ROOT_SEED.wrapping_add(n as u8);
        let keys = root
            .keygen(&vec![seed; root.seed_len()])
            .ok_or("root key generation failed")?;
        let id = party_of(root, &keys);
        let registration = Envelope::PartyRegistration(new_registration(root, &keys, "bench"));
        expect_accepted(apply(state, t, &registration), "registration")?;
        t += RECORD_STEP;

        let lane_seed = [LANE_SEED.wrapping_add(n as u8); 32];
        let (kind, lane) = if is_static {
            let keys_lane = static_keys(alg, lane_seed[0])?;
            (
                DelegationKind::Static {
                    alg: alg.to_u8(),
                    pk: keys_lane.pk.clone(),
                },
                Lane::Static(StaticSigner {
                    alg,
                    keys: keys_lane,
                    party: id,
                    delegation_id: DelegationId([0; 32]),
                }),
            )
        } else {
            (
                DelegationKind::Chain {
                    alg: alg.to_u8(),
                    c1: first_commitment(alg, &lane_seed),
                },
                Lane::Chain(ChainSigner::new(alg, lane_seed, id, DelegationId([0; 32]))),
            )
        };
        let delegation = new_delegation(
            root,
            &keys,
            DelegationParams {
                party: id,
                domain: state.domain,
                kind,
                scope: Scope {
                    templates: Vec::new(),
                    max_amount: None,
                },
                not_before: 0,
                not_after: u64::MAX,
                max_uses: u64::MAX,
                supersedes: None,
                nonce: [n as u8; 16],
            },
        );
        let lane_id = id_of(&delegation);
        expect_accepted(
            apply(state, t, &Envelope::Delegation(delegation)),
            "delegation",
        )?;
        t += RECORD_STEP;
        let lane = match lane {
            Lane::Chain(mut c) => {
                c.delegation_id = lane_id;
                Lane::Chain(c)
            }
            Lane::Static(mut s) => {
                s.delegation_id = lane_id;
                Lane::Static(s)
            }
        };
        out.push(Party { id, lane });
    }
    Ok(out)
}

fn expect_accepted(outcome: Outcome, what: &str) -> Result<(), String> {
    if outcome.is_accepted() {
        Ok(())
    } else {
        Err(format!("the {what} was rejected: {outcome}"))
    }
}

/// `count` signed `Iou` creates, round-robin over the parties, in the order they will
/// be applied.
fn presign(state: &State, parties: &mut [Party], count: usize) -> Vec<Envelope> {
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let p = &mut parties[i % parties.len()];
        let command = Command::Create {
            template: "Iou".into(),
            args: IouArgs {
                issuer: p.id,
                owner: p.id,
                amount: IOU_AMOUNT,
            }
            .to_bytes(),
        };
        let mut sid = [0u8; 16];
        sid[..8].copy_from_slice(&(i as u64).to_be_bytes());
        let sid = SubmissionId(sid);
        let auth = match &mut p.lane {
            Lane::Chain(c) => c.authorize(&state.domain, &sid, u64::MAX, &command),
            Lane::Static(s) => s.authorize(&state.domain, &sid, u64::MAX, &command),
        };
        out.push(Envelope::Submission(new_submission(
            state.domain,
            sid,
            u64::MAX,
            command,
            vec![auth],
        )));
    }
    out
}

/// Measure one mode: set up, pre-sign `transactions` creates, then time `build_batch`
/// over them in batches of `batch.max_entries`. Fails unless every outcome is accepted.
pub fn measure_mode(
    mode: &str,
    config: &Config,
    transactions: usize,
) -> Result<ThroughputRow, String> {
    measure_exact(mode, &mode_config(mode, config), transactions)
}

/// [`measure_mode`] under `config` exactly as given, without the mode's own settings.
pub fn measure_exact(
    mode: &str,
    config: &Config,
    transactions: usize,
) -> Result<ThroughputRow, String> {
    let (mut state, attestor): (State, Box<dyn Attestor>) = if is_cnsa(mode) {
        let world = World::cnsa(config, "bench", ATTESTOR_SEED)?;
        (world.state()?, world.into_attestor())
    } else {
        let mut state = genesis_state(&genesis(), config);
        if mode == MODE_DIRECT_MLDSA87 {
            // A `default` domain that also takes ML-DSA-87 `Static` lanes.
            state.params.static_algs.push(AlgId::StaticMlDsa87);
        }
        (
            state,
            Box::new(MlDsa65Attestor::from_seed(&[ATTESTOR_SEED; 32])),
        )
    };
    let mut parties = setup(&mut state, mode, config.bench.parties.max(1))?;
    let envelopes = presign(&state, &mut parties, transactions);

    let batch_size = usize::try_from(config.batch.max_entries)
        .unwrap_or(1)
        .max(1);
    let mut entries: Vec<(u64, Envelope)> = envelopes
        .into_iter()
        .enumerate()
        .map(|(i, e)| (FIRST_RECORD_TIME * 2 + i as u64 * RECORD_STEP, e))
        .collect();
    let mut prev: Option<BatchHeader> = None;
    let mut accepted = 0u64;
    let mut elapsed = std::time::Duration::ZERO;
    while !entries.is_empty() {
        let rest = entries.split_off(batch_size.min(entries.len()));
        let chunk = std::mem::replace(&mut entries, rest);
        let started = Instant::now();
        let batch = build_batch(&mut state, prev.as_ref(), chunk, attestor.as_ref());
        elapsed += started.elapsed();
        accepted += batch.entries.iter().filter(|e| e.outcome == 0).count() as u64;
        prev = Some(batch.header);
    }
    if accepted != transactions as u64 {
        return Err(format!(
            "{mode}: {accepted} of {transactions} submissions were accepted"
        ));
    }
    let secs = elapsed.as_secs_f64().max(f64::MIN_POSITIVE);
    Ok(ThroughputRow {
        profile: is_cnsa(mode).then(|| PROFILE_CNSA.to_string()),
        mode: mode.to_string(),
        transactions: transactions as u64,
        accepted,
        apply_per_second: transactions as f64 / secs,
        not_wired_into_ledger: false,
    })
}

/// Falcon-512 validation, outside the ledger (it has no such lane): `transactions` creates
/// are pre-signed over the digest a `Static` lane signs, and the timed work is recomputing
/// that digest and checking the signature, which is what a Falcon lane would add to `apply`.
pub fn measure_falcon(transactions: usize) -> Result<ThroughputRow, String> {
    let falcon = Falcon512;
    let keys = falcon.keygen();
    let domain = DomainId([ROOT_SEED; 32]);
    let party = PartyId([LANE_SEED; 32]);
    let empty = Authorization {
        party,
        delegation_id: DelegationId([0; 32]),
        index: 0,
        pk: Vec::new(),
        c_next: [0u8; 32],
        sig: Vec::new(),
    };
    let digest = |sid: &SubmissionId, command: &Command| {
        tx_hash(&empty, &domain, sid, u64::MAX, &command_hash(command))
    };
    let mut signed = Vec::with_capacity(transactions);
    for i in 0..transactions {
        let command = Command::Create {
            template: "Iou".into(),
            args: IouArgs {
                issuer: party,
                owner: party,
                amount: IOU_AMOUNT,
            }
            .to_bytes(),
        };
        let mut sid = [0u8; 16];
        sid[..8].copy_from_slice(&(i as u64).to_be_bytes());
        let sid = SubmissionId(sid);
        let sig = falcon
            .sign(&keys.sk, &digest(&sid, &command))
            .ok_or("falcon signing failed")?;
        signed.push((sid, command, sig));
    }
    let started = Instant::now();
    let mut accepted = 0u64;
    for (sid, command, sig) in &signed {
        if falcon.verify(&keys.pk, &digest(sid, command), sig) {
            accepted += 1;
        }
    }
    let secs = started.elapsed().as_secs_f64().max(f64::MIN_POSITIVE);
    if accepted != transactions as u64 {
        return Err(format!(
            "{MODE_DIRECT_FALCON512}: {accepted} of {transactions} signatures verified"
        ));
    }
    Ok(ThroughputRow {
        profile: None,
        mode: MODE_DIRECT_FALCON512.to_string(),
        transactions: transactions as u64,
        accepted,
        apply_per_second: transactions as f64 / secs,
        not_wired_into_ledger: true,
    })
}

/// Measurement 3 for the ledger modes of a `default` domain, and the Falcon-512 validation
/// beside them.
pub fn measure_inprocess(
    config: &Config,
    transactions: usize,
) -> Result<Vec<ThroughputRow>, String> {
    let mut rows = LEDGER_MODES
        .iter()
        .map(|m| measure_mode(m, config, transactions))
        .collect::<Result<Vec<_>, _>>()?;
    rows.push(measure_falcon(transactions)?);
    Ok(rows)
}

/// Measurement 3 for the lanes of a `cnsa` domain.
pub fn measure_inprocess_cnsa(
    config: &Config,
    transactions: usize,
) -> Result<Vec<ThroughputRow>, String> {
    CNSA_MODES
        .iter()
        .map(|m| measure_mode(m, config, transactions))
        .collect()
}
