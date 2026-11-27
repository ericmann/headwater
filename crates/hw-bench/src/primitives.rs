// SPDX-License-Identifier: Apache-2.0

//! Measurement 2 (sign and verify time per scheme), measurement 6 (single-use key
//! derivation rate) and the timing helpers the other measurements share. Single
//! thread throughout.

use crate::model::{DerivationRow, PrimitiveRow};
use crate::sweeps::Counts;
use hw_crypto::falcon::Falcon512;
use hw_crypto::lane_key::derive_lane_key;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_crypto::traits::KeyPair;
use hw_types::alg::AlgId;
use std::hint::black_box;
use std::time::Instant;

/// The scheme names the report uses.
pub const SLH_DSA: &str = "slh-dsa-sha2-128s";
pub const ML_DSA_65: &str = "ml-dsa-65";
pub const ML_DSA_44: &str = "ml-dsa-44";
pub const P256: &str = "p256";
pub const ED25519: &str = "ed25519";
pub const FALCON_512: &str = "falcon-512";

/// Seed for the keys the timings use; any fixed value would do.
const KEY_SEED: u8 = 0x5A;
/// Percentile reported next to the median.
const P99: f64 = 0.99;

/// The value at fraction `p` of an ascending slice (nearest rank).
pub fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (p * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// Time `count` calls of `op`, in nanoseconds each, sorted ascending.
pub fn time_ns(count: usize, mut op: impl FnMut(usize)) -> Vec<u64> {
    let mut samples = Vec::with_capacity(count);
    for i in 0..count {
        let started = Instant::now();
        op(i);
        samples.push(u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX));
    }
    samples.sort_unstable();
    samples
}

/// Median and 99th percentile of ascending samples.
pub fn summary(sorted: &[u64]) -> (u64, u64) {
    (percentile(sorted, 0.5), percentile(sorted, P99))
}

/// A message that differs for every `i`, so no operation repeats another's input.
fn message(i: usize) -> [u8; 32] {
    let mut m = [KEY_SEED; 32];
    m[..8].copy_from_slice(&(i as u64).to_be_bytes());
    m
}

fn row(scheme: &str, operation: &str, samples: &[u64]) -> PrimitiveRow {
    let (median_ns, p99_ns) = summary(samples);
    PrimitiveRow {
        scheme: scheme.to_string(),
        operation: operation.to_string(),
        count: samples.len() as u64,
        median_ns,
        p99_ns,
    }
}

type SignFn<'a> = Box<dyn Fn(&[u8]) -> Vec<u8> + 'a>;
type VerifyFn<'a> = Box<dyn Fn(&[u8], &[u8]) -> bool + 'a>;

/// Time one scheme: `sign_ops` signatures over distinct messages, then `ops`
/// verifications of one signature.
fn measure_scheme(
    scheme: &str,
    sign: SignFn<'_>,
    verify: VerifyFn<'_>,
    sign_ops: usize,
    ops: usize,
) -> [PrimitiveRow; 2] {
    let signing = time_ns(sign_ops, |i| {
        black_box(sign(&message(i)));
    });
    let m = message(0);
    let sig = sign(&m);
    let verifying = time_ns(ops, |_| {
        black_box(verify(&m, &sig));
    });
    [
        row(scheme, "sign", &signing),
        row(scheme, "verify", &verifying),
    ]
}

/// A key pair for a lane scheme from a fixed seed, advancing until the scheme accepts it.
fn lane_keys(alg: AlgId) -> Result<KeyPair, String> {
    let scheme = lane_scheme(alg).ok_or_else(|| format!("no lane scheme for {}", alg.name()))?;
    let mut candidate = [KEY_SEED; 32];
    loop {
        if let Some(k) = scheme.keypair_from_bytes(&candidate) {
            return Ok(k);
        }
        candidate[0] = candidate[0].wrapping_add(1);
    }
}

/// Measurement 2 for the six schemes of SPEC 6.7: SLH-DSA-SHA2-128s, ML-DSA-65,
/// ML-DSA-44, P-256, Ed25519 and Falcon-512.
pub fn measure_primitives(counts: Counts) -> Result<Vec<PrimitiveRow>, String> {
    let mut rows = Vec::new();

    for (name, alg, sign_ops) in [
        (SLH_DSA, AlgId::SlhDsaSha2_128s, counts.slh_sign_ops),
        (ML_DSA_65, AlgId::MlDsa65, counts.ops),
    ] {
        let scheme = root_scheme(alg).ok_or_else(|| format!("no root scheme for {name}"))?;
        let keys = scheme
            .keygen(&vec![KEY_SEED; scheme.seed_len()])
            .ok_or_else(|| format!("{name} key generation failed"))?;
        rows.extend(measure_scheme(
            name,
            Box::new(|m| scheme.sign(&keys.sk, m).unwrap_or_default()),
            Box::new(|m, s| scheme.verify(&keys.pk, m, s)),
            sign_ops,
            counts.ops,
        ));
    }

    for (name, alg) in [
        (ML_DSA_44, AlgId::MlDsa44),
        (P256, AlgId::P256),
        (ED25519, AlgId::Ed25519),
    ] {
        let scheme = lane_scheme(alg).ok_or_else(|| format!("no lane scheme for {name}"))?;
        let keys = lane_keys(alg)?;
        rows.extend(measure_scheme(
            name,
            Box::new(|m| scheme.sign(&keys.sk, m).unwrap_or_default()),
            Box::new(|m, s| scheme.verify(&keys.pk, m, s)),
            counts.ops,
            counts.ops,
        ));
    }

    let falcon = Falcon512;
    let keys = falcon.keygen();
    rows.extend(measure_scheme(
        FALCON_512,
        Box::new(|m| falcon.sign(&keys.sk, m).unwrap_or_default()),
        Box::new(|m, s| falcon.verify(&keys.pk, m, s)),
        counts.ops,
        counts.ops,
    ));
    Ok(rows)
}

/// Measurement 6: single-use key derivations per second, for both lane algorithms.
pub fn measure_derivation(counts: Counts) -> Result<Vec<DerivationRow>, String> {
    let mut rows = Vec::new();
    for alg in [AlgId::P256, AlgId::Ed25519] {
        let scheme =
            lane_scheme(alg).ok_or_else(|| format!("no lane scheme for {}", alg.name()))?;
        let seed = [KEY_SEED; 32];
        let started = Instant::now();
        for index in 1..=counts.derivations as u64 {
            black_box(derive_lane_key(scheme, &seed, index));
        }
        let secs = started.elapsed().as_secs_f64().max(f64::MIN_POSITIVE);
        rows.push(DerivationRow {
            alg: alg.name().to_string(),
            count: counts.derivations as u64,
            keys_per_second: counts.derivations as f64 / secs,
        });
    }
    Ok(rows)
}
