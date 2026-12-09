// SPDX-License-Identifier: Apache-2.0

//! Client-side construction and signing of records. No randomness here: nonces,
//! seeds and submission ids are arguments. Root keys are passed in, never stored.

use crate::hashes::{
    command_hash, contract_digest, delegation_hash, delegation_id, domain_link_hash,
    domain_link2_hash, party_reg_hash, quantum_day_hash, revocation_hash, tx_hash,
};
use hw_crypto::lane_key::{commit, derive_lane_key};
use hw_crypto::registry::{governance_scheme, lane_scheme, seal, seal2};
use hw_crypto::traits::{KeyPair, RootScheme};
use hw_types::alg::{AlgId, Role};
use hw_types::batch::Evidence;
use hw_types::canon::to_bytes;
use hw_types::contract::Contract;
use hw_types::genesis::{DomainParams, Genesis, Genesis2, SealedForm};
use hw_types::ids::{DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{
    Approval, Authorization, Command, Delegation, DelegationKind, DomainLink, DomainLink2, Inbound,
    PartyRegistration, QuantumDay, Revocation, Scope, Submission,
};

use crate::hashes::party_id;

/// A registration, self-signed by the root key.
pub fn new_registration(scheme: &dyn RootScheme, keys: &KeyPair, label: &str) -> PartyRegistration {
    let mut reg = PartyRegistration {
        root_alg: scheme.alg().to_u8(),
        root_pk: keys.pk.clone(),
        label: label.to_string(),
        self_sig: Vec::new(),
    };
    reg.self_sig = scheme
        .sign(&keys.sk, &party_reg_hash(&reg))
        .unwrap_or_default();
    reg
}

/// The party id of a root key pair.
pub fn party_of(scheme: &dyn RootScheme, keys: &KeyPair) -> PartyId {
    party_id(scheme.alg().to_u8(), &keys.pk)
}

pub struct DelegationParams {
    pub party: PartyId,
    pub domain: DomainId,
    pub kind: DelegationKind,
    pub scope: Scope,
    pub not_before: u64,
    pub not_after: u64,
    pub max_uses: u64,
    pub supersedes: Option<DelegationId>,
    pub nonce: [u8; 16],
}

pub fn new_delegation(scheme: &dyn RootScheme, keys: &KeyPair, p: DelegationParams) -> Delegation {
    let mut d = Delegation {
        party: p.party,
        domain: p.domain,
        kind: p.kind,
        scope: p.scope,
        not_before: p.not_before,
        not_after: p.not_after,
        max_uses: p.max_uses,
        supersedes: p.supersedes,
        nonce: p.nonce,
        root_sig: Vec::new(),
    };
    d.root_sig = scheme
        .sign(&keys.sk, &delegation_hash(&d))
        .unwrap_or_default();
    d
}

pub fn new_revocation(
    scheme: &dyn RootScheme,
    keys: &KeyPair,
    party: PartyId,
    delegation_id: DelegationId,
) -> Revocation {
    let mut r = Revocation {
        party,
        delegation_id,
        root_sig: Vec::new(),
    };
    r.root_sig = scheme
        .sign(&keys.sk, &revocation_hash(&r))
        .unwrap_or_default();
    r
}

pub fn new_submission(
    domain: DomainId,
    submission_id: SubmissionId,
    max_sequencing_time: u64,
    command: Command,
    authorizations: Vec<Authorization>,
) -> Submission {
    Submission {
        domain,
        submission_id,
        max_sequencing_time,
        command,
        authorizations,
    }
}

/// Commitment to the key at `index` (1-based) of a lane seed.
pub fn commitment_at(alg: AlgId, seed: &[u8; 32], index: u64) -> [u8; 32] {
    match lane_scheme(alg) {
        Some(s) => commit(alg, &derive_lane_key(s, seed, index).pk),
        None => [0u8; 32],
    }
}

/// `c_1`, the commitment placed in a `Chain` delegation.
pub fn first_commitment(alg: AlgId, seed: &[u8; 32]) -> [u8; 32] {
    commitment_at(alg, seed, 1)
}

/// Signs authorizations for a `Chain` lane. `next_index` starts at 1.
#[derive(Clone, Debug)]
pub struct ChainSigner {
    pub alg: AlgId,
    pub seed: [u8; 32],
    pub party: PartyId,
    pub delegation_id: DelegationId,
    pub next_index: u64,
}

impl ChainSigner {
    pub fn new(alg: AlgId, seed: [u8; 32], party: PartyId, delegation_id: DelegationId) -> Self {
        ChainSigner {
            alg,
            seed,
            party,
            delegation_id,
            next_index: 1,
        }
    }

    /// Sign with key `next_index`, committing to `c_{next_index+1}`, then advance.
    pub fn authorize(
        &mut self,
        domain: &DomainId,
        submission_id: &SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Authorization {
        let index = self.next_index;
        let c_next = commitment_at(self.alg, &self.seed, index + 1);
        let a = self.authorize_at(
            index,
            c_next,
            domain,
            submission_id,
            max_sequencing_time,
            command,
        );
        self.next_index += 1;
        a
    }

    /// Explicit index and next commitment; no state change.
    pub fn authorize_at(
        &self,
        index: u64,
        c_next: [u8; 32],
        domain: &DomainId,
        submission_id: &SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Authorization {
        let mut a = Authorization {
            party: self.party,
            delegation_id: self.delegation_id,
            index,
            pk: Vec::new(),
            c_next,
            sig: Vec::new(),
        };
        if let Some(s) = lane_scheme(self.alg) {
            let kp = derive_lane_key(s, &self.seed, index);
            let digest = tx_hash(
                &a,
                domain,
                submission_id,
                max_sequencing_time,
                &command_hash(command),
            );
            a.pk = kp.pk;
            a.sig = s.sign(&kp.sk, &digest).unwrap_or_default();
        }
        a
    }
}

/// Signs authorizations for a `Static` lane.
#[derive(Clone, Debug)]
pub struct StaticSigner {
    pub alg: AlgId,
    pub keys: KeyPair,
    pub party: PartyId,
    pub delegation_id: DelegationId,
}

impl StaticSigner {
    pub fn authorize(
        &self,
        domain: &DomainId,
        submission_id: &SubmissionId,
        max_sequencing_time: u64,
        command: &Command,
    ) -> Authorization {
        let mut a = Authorization {
            party: self.party,
            delegation_id: self.delegation_id,
            index: 0,
            pk: Vec::new(),
            c_next: [0u8; 32],
            sig: Vec::new(),
        };
        if let Some(s) = lane_scheme(self.alg) {
            let digest = tx_hash(
                &a,
                domain,
                submission_id,
                max_sequencing_time,
                &command_hash(command),
            );
            a.sig = s.sign(&self.keys.sk, &digest).unwrap_or_default();
        }
        a
    }
}

/// The id of a delegation, re-exported for builder callers.
pub fn id_of(d: &Delegation) -> DelegationId {
    delegation_id(d)
}

/// An unsigned quantum day record (no approvals yet).
pub fn new_quantum_day(
    domain: DomainId,
    effective_record_time: u64,
    affected: Vec<u8>,
    nonce: [u8; 16],
    approvals: Vec<Approval>,
) -> QuantumDay {
    QuantumDay {
        domain,
        effective_record_time,
        affected,
        nonce,
        approvals,
    }
}

/// The governance scheme a member's key pair belongs to: the governance row whose public
/// key size the pair has, so one function signs for a domain of either parameter set.
fn governance_signer(keys: &KeyPair) -> Option<&'static dyn RootScheme> {
    AlgId::ALL
        .iter()
        .copied()
        .filter(|a| a.role() == Role::Governance)
        .find(|a| a.pk_len() == Some(keys.pk.len()))
        .and_then(governance_scheme)
}

/// One governance member's approval of the record described by the arguments.
pub fn approve_quantum_day(
    member: u32,
    keys: &KeyPair,
    domain: DomainId,
    effective_record_time: u64,
    affected: Vec<u8>,
    nonce: [u8; 16],
) -> Approval {
    let q = new_quantum_day(domain, effective_record_time, affected, nonce, Vec::new());
    let sig = governance_signer(keys)
        .and_then(|s| s.sign(&keys.sk, &quantum_day_hash(&q)))
        .unwrap_or_default();
    Approval { member, sig }
}

/// Seal canonical envelope bytes for a domain (PROTO 11): a `Sealed` through the version-1
/// seal for a version-1 domain, a `Sealed2` through the seal row of `params` for a
/// version-2 domain. The randomness is the caller's `entropy`. `None` when the domain's
/// sealing keys cannot seal (a malformed key in its genesis).
pub fn seal_for(
    params: &DomainParams,
    envelope_bytes: &[u8],
    entropy: &mut dyn FnMut(&mut [u8]),
) -> Option<(SealedForm, Vec<u8>)> {
    let mut kem_rnd = [0u8; 32];
    let mut nonce = [0u8; 12];
    if params.version == 1 {
        let mut eph_sk = [0u8; 32];
        entropy(&mut eph_sk);
        entropy(&mut kem_rnd);
        entropy(&mut nonce);
        let classical: [u8; 32] = params.seal_classical_pk.as_slice().try_into().ok()?;
        let sealed = seal().seal(
            &classical,
            &params.seal_kem_pk,
            envelope_bytes,
            &eph_sk,
            &kem_rnd,
            &nonce,
        )?;
        return Some((SealedForm::Sealed, to_bytes(&sealed)));
    }
    let scheme = seal2(params.seal_alg)?;
    // The ephemeral seed is the scheme's seed without the 64 bytes of ML-KEM randomness.
    let mut eph = vec![0u8; scheme.seed_len().saturating_sub(64)];
    entropy(&mut eph);
    entropy(&mut kem_rnd);
    entropy(&mut nonce);
    let sealed = scheme.seal(
        &params.seal_classical_pk,
        &params.seal_kem_pk,
        envelope_bytes,
        &eph,
        &kem_rnd,
        &nonce,
    )?;
    Some((SealedForm::Sealed2, to_bytes(&sealed)))
}

/// A link record with no approvals yet (PROTO 14.2).
pub fn new_domain_link(
    domain: DomainId,
    peer_genesis: Genesis,
    inbound: Inbound,
    active: bool,
    nonce: [u8; 16],
) -> DomainLink {
    DomainLink {
        domain,
        peer_genesis,
        inbound,
        active,
        nonce,
        approvals: Vec::new(),
    }
}

/// A `DomainLink2` with no approvals yet (PROTO 14.2).
pub fn new_domain_link2(
    domain: DomainId,
    peer_genesis: Genesis2,
    inbound: Inbound,
    active: bool,
    nonce: [u8; 16],
) -> DomainLink2 {
    DomainLink2 {
        domain,
        peer_genesis,
        inbound,
        active,
        nonce,
        approvals: Vec::new(),
    }
}

/// Add one governance member's approval to a `DomainLink2`.
pub fn approve_domain_link2(link: &mut DomainLink2, member: u32, keys: &KeyPair) {
    let sig = governance_signer(keys)
        .and_then(|s| s.sign(&keys.sk, &domain_link2_hash(link)))
        .unwrap_or_default();
    link.approvals.push(Approval { member, sig });
}

/// Add one governance member's approval to a link record.
pub fn approve_domain_link(link: &mut DomainLink, member: u32, keys: &KeyPair) {
    let sig = governance_signer(keys)
        .and_then(|s| s.sign(&keys.sk, &domain_link_hash(link)))
        .unwrap_or_default();
    link.approvals.push(Approval { member, sig });
}

/// `Unassign` of `contract` towards `target` (PROTO 15.1).
pub fn unassign_command(contract: &Contract, target: DomainId) -> Command {
    Command::Unassign {
        contract_id: contract.id,
        target,
        contract_digest: contract_digest(contract),
    }
}

/// `Assign` of `contract` with the evidence of its `Unassign` (PROTO 15.2).
pub fn assign_command(contract: Contract, evidence: Evidence) -> Command {
    Command::Assign {
        contract,
        evidence: Box::new(evidence),
    }
}

/// `Reclaim` with the evidence of the refused `Assign` (PROTO 15.3).
pub fn reclaim_command(evidence: Evidence) -> Command {
    Command::Reclaim {
        evidence: Box::new(evidence),
    }
}
