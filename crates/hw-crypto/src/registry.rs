// SPDX-License-Identifier: Apache-2.0

//! Scheme registry by algorithm id. Names resolve through `AlgId::from_name`.

use crate::ecdsa_lane::P256Lane;
use crate::ecdsa_p384::P384Lane;
use crate::eddsa_lane::Ed25519Lane;
use crate::hybrid_seal::HybridSeal;
use crate::mldsa::{
    MlDsa44Lane, MlDsa65Attestor, MlDsa65Lane, MlDsa65Root, MlDsa87Attestor, MlDsa87Lane,
    MlDsa87Root, verify_attestation as verify_65, verify_attestation_87,
};
use crate::seal2::{SealP384MlKem1024, SealX25519MlKem768};
use crate::slhdsa::SlhDsaSha2_128sRoot;
use crate::traits::{Attestor, LaneScheme, RootScheme, Seal, Seal2};
use hw_types::alg::AlgId;

static SLH: SlhDsaSha2_128sRoot = SlhDsaSha2_128sRoot;
static MLDSA65: MlDsa65Root = MlDsa65Root;
static P256: P256Lane = P256Lane;
static ED: Ed25519Lane = Ed25519Lane;
static MLDSA44: MlDsa44Lane = MlDsa44Lane;
static SEAL: HybridSeal = HybridSeal;
static MLDSA87: MlDsa87Root = MlDsa87Root;
static P384: P384Lane = P384Lane;
static STATIC65: MlDsa65Lane = MlDsa65Lane;
static STATIC87: MlDsa87Lane = MlDsa87Lane;
static SEAL2_X: SealX25519MlKem768 = SealX25519MlKem768;
static SEAL2_P384: SealP384MlKem1024 = SealP384MlKem1024;

pub fn root_scheme(alg: AlgId) -> Option<&'static dyn RootScheme> {
    match alg {
        AlgId::SlhDsaSha2_128s => Some(&SLH),
        AlgId::MlDsa65 => Some(&MLDSA65),
        AlgId::MlDsa87 => Some(&MLDSA87),
        _ => None,
    }
}

pub fn lane_scheme(alg: AlgId) -> Option<&'static dyn LaneScheme> {
    match alg {
        AlgId::P256 => Some(&P256),
        AlgId::Ed25519 => Some(&ED),
        AlgId::MlDsa44 => Some(&MLDSA44),
        AlgId::P384 => Some(&P384),
        AlgId::StaticMlDsa65 => Some(&STATIC65),
        AlgId::StaticMlDsa87 => Some(&STATIC87),
        _ => None,
    }
}

pub fn seal() -> &'static dyn Seal {
    &SEAL
}

/// The governance signature scheme of a governance row (6 or 14).
pub fn governance_scheme(alg: AlgId) -> Option<&'static dyn RootScheme> {
    match alg {
        AlgId::GovernanceMlDsa65 => Some(&MLDSA65),
        AlgId::GovernanceMlDsa87 => Some(&MLDSA87),
        _ => None,
    }
}

/// The batch signer of an ordering row (5 or 13).
pub fn attestor(alg: AlgId, seed: &[u8; 32]) -> Option<Box<dyn Attestor + Send>> {
    match alg {
        AlgId::OrderingMlDsa65 => Some(Box::new(MlDsa65Attestor::from_seed(seed))),
        AlgId::OrderingMlDsa87 => Some(Box::new(MlDsa87Attestor::from_seed(seed))),
        _ => None,
    }
}

/// Verify an attestation under an ordering row; `false` for any other id.
pub fn verify_attestation(alg: AlgId, pk: &[u8], msg: &[u8], sig: &[u8]) -> bool {
    match alg {
        AlgId::OrderingMlDsa65 => verify_65(pk, msg, sig),
        AlgId::OrderingMlDsa87 => verify_attestation_87(pk, msg, sig),
        _ => false,
    }
}

/// The version-2 seal of a seal row (7 or 15).
pub fn seal2(alg: AlgId) -> Option<&'static dyn Seal2> {
    match alg {
        AlgId::HybridSeal => Some(&SEAL2_X),
        AlgId::HybridSealP384 => Some(&SEAL2_P384),
        _ => None,
    }
}
