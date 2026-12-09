// SPDX-License-Identifier: Apache-2.0

//! The forgeries the scenarios ask for (S11, S13, S16). Each carries signatures that are
//! valid as signatures; only the protocol refuses it.

use crate::escrow::Recovered;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::lane_scheme;
use hw_crypto::traits::Attestor;
use hw_ledger::build::{first_commitment, new_submission};
use hw_ledger::hashes::{batch_hash, command_hash, delegation_hash, tx_hash};
use hw_types::alg::AlgId;
use hw_types::batch::{Entry, Evidence};
use hw_types::ids::{DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, Delegation, DelegationKind, Envelope, Scope};

/// What the adversary knows about the lane it attacks.
#[derive(Clone, Copy, Debug)]
pub struct Victim {
    pub domain: DomainId,
    pub party: PartyId,
    pub lane: DelegationId,
    pub alg: AlgId,
}

/// The authorization digest a lane key signs.
pub fn authorization_digest(
    auth: &Authorization,
    v: &Victim,
    submission_id: &SubmissionId,
    max_sequencing_time: u64,
    command: &Command,
) -> [u8; 32] {
    tx_hash(
        auth,
        &v.domain,
        submission_id,
        max_sequencing_time,
        &command_hash(command),
    )
}

fn sign_submission(
    r: &Recovered,
    v: &Victim,
    claimed_index: u64,
    submission_id: SubmissionId,
    max_sequencing_time: u64,
    command: Command,
) -> Envelope {
    let mut auth = Authorization {
        party: v.party,
        delegation_id: v.lane,
        index: claimed_index,
        pk: r.pk.clone(),
        c_next: [0u8; 32],
        sig: Vec::new(),
    };
    if let Some(scheme) = lane_scheme(v.alg) {
        let digest = authorization_digest(&auth, v, &submission_id, max_sequencing_time, &command);
        auth.sig = scheme.sign(&r.sk, &digest).unwrap_or_default();
    }
    Envelope::Submission(new_submission(
        v.domain,
        submission_id,
        max_sequencing_time,
        command,
        vec![auth],
    ))
}

/// A new submission signed with an already-revealed key `sk_i`, at the index it was
/// revealed for.
pub fn reuse_key(
    r: &Recovered,
    v: &Victim,
    submission_id: SubmissionId,
    max_sequencing_time: u64,
    command: Command,
) -> Envelope {
    sign_submission(r, v, r.index, submission_id, max_sequencing_time, command)
}

/// A key revealed on one domain, used on the party's lane on another: `v` names that
/// other lane. A party has one root everywhere, and a chain per domain.
pub fn cross_domain_reuse(
    r: &Recovered,
    v: &Victim,
    submission_id: SubmissionId,
    max_sequencing_time: u64,
    command: Command,
) -> Envelope {
    sign_submission(r, v, r.index, submission_id, max_sequencing_time, command)
}

/// A submission that claims an index and a `max_sequencing_time` of the adversary's
/// choosing, as if it had been sent before the key was revealed.
pub fn backdated(
    r: &Recovered,
    v: &Victim,
    claimed_index: u64,
    max_sequencing_time: u64,
    submission_id: SubmissionId,
    command: Command,
) -> Envelope {
    sign_submission(
        r,
        v,
        claimed_index,
        submission_id,
        max_sequencing_time,
        command,
    )
}

/// A `Delegation` for the victim party whose root signature is a classical signature
/// by the recovered key. The adversary's own lane seed is the recovered secret.
pub fn forged_delegation(v: &Victim, r: &Recovered) -> Envelope {
    let seed = <[u8; 32]>::try_from(r.sk.as_slice()).unwrap_or([0u8; 32]);
    let mut nonce = [0u8; 16];
    for (n, b) in nonce.iter_mut().zip(r.pk.iter()) {
        *n = *b;
    }
    let mut d = Delegation {
        party: v.party,
        domain: v.domain,
        kind: DelegationKind::Chain {
            alg: v.alg.to_u8(),
            c1: first_commitment(v.alg, &seed),
        },
        scope: Scope {
            templates: Vec::new(),
            max_amount: None,
        },
        not_before: 0,
        not_after: u64::MAX,
        max_uses: u64::MAX,
        supersedes: None,
        nonce,
        root_sig: Vec::new(),
    };
    if let Some(scheme) = lane_scheme(v.alg) {
        d.root_sig = scheme.sign(&r.sk, &delegation_hash(&d)).unwrap_or_default();
    }
    Envelope::Delegation(d)
}

/// A "historical" transfer, validly signed with the recovered key, placed in a
/// bundle with the genuine batch header, Merkle path and attestation.
pub fn forged_evidence(
    r: &Recovered,
    v: &Victim,
    genuine: &Evidence,
    command: Command,
) -> Evidence {
    let record_time = genuine.entry.record_time;
    let envelope = sign_submission(r, v, r.index, SubmissionId([0u8; 16]), record_time, command);
    Evidence {
        entry: Entry {
            record_time,
            envelope,
            outcome: genuine.entry.outcome,
        },
        index: genuine.index,
        path: genuine.path.clone(),
        header: genuine.header.clone(),
        attestation: genuine.attestation.clone(),
    }
}

/// A genuine bundle re-attested by a key the adversary made: the same entry, path and
/// header, still naming the source domain, signed by somebody who is not its operator.
pub fn reattest_with_fresh_key(genuine: &Evidence, seed: &[u8; 32]) -> Evidence {
    let mut forged = genuine.clone();
    forged.attestation = MlDsa65Attestor::from_seed(seed).attest(&batch_hash(&forged.header));
    forged
}
