// SPDX-License-Identifier: Apache-2.0

//! Scheme registry by algorithm id. Names resolve through `AlgId::from_name`.

use crate::ecdsa_lane::P256Lane;
use crate::eddsa_lane::Ed25519Lane;
use crate::hybrid_seal::HybridSeal;
use crate::mldsa::{MlDsa44Lane, MlDsa65Root};
use crate::slhdsa::SlhDsaSha2_128sRoot;
use crate::traits::{LaneScheme, RootScheme, Seal};
use hw_types::alg::AlgId;

static SLH: SlhDsaSha2_128sRoot = SlhDsaSha2_128sRoot;
static MLDSA65: MlDsa65Root = MlDsa65Root;
static P256: P256Lane = P256Lane;
static ED: Ed25519Lane = Ed25519Lane;
static MLDSA44: MlDsa44Lane = MlDsa44Lane;
static SEAL: HybridSeal = HybridSeal;

pub fn root_scheme(alg: AlgId) -> Option<&'static dyn RootScheme> {
    match alg {
        AlgId::SlhDsaSha2_128s => Some(&SLH),
        AlgId::MlDsa65 => Some(&MLDSA65),
        _ => None,
    }
}

pub fn lane_scheme(alg: AlgId) -> Option<&'static dyn LaneScheme> {
    match alg {
        AlgId::P256 => Some(&P256),
        AlgId::Ed25519 => Some(&ED),
        AlgId::MlDsa44 => Some(&MLDSA44),
        _ => None,
    }
}

pub fn seal() -> &'static dyn Seal {
    &SEAL
}
