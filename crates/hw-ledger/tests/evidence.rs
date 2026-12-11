// SPDX-License-Identifier: Apache-2.0

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::traits::Attestor;
use hw_ledger::evidence::{EvidenceError, try_evidence, verify_evidence};
use hw_ledger::hashes::{batch_hash, leaf_hash};
use hw_ledger::merkle::merkle_root;
use hw_types::batch::{Batch, BatchHeader, Entry};
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::ids::{DelegationId, DomainId, PartyId};
use hw_types::records::{Envelope, Revocation};
use std::collections::BTreeSet;

fn attestor() -> MlDsa65Attestor {
    MlDsa65Attestor::from_seed(&[9; 32])
}

fn entry(i: u8, time: u64) -> Entry {
    Entry {
        record_time: time,
        envelope: Envelope::Revocation(Revocation {
            party: PartyId([i; 32]),
            delegation_id: DelegationId([i; 32]),
            root_sig: vec![i; 4],
        }),
        outcome: 0,
    }
}

fn batch_of(n: u8, height: u64, a: &MlDsa65Attestor) -> Batch {
    let entries: Vec<Entry> = (0..n).map(|i| entry(i, 100 + u64::from(i))).collect();
    let leaves: Vec<[u8; 32]> = entries.iter().map(leaf_hash).collect();
    let header = BatchHeader {
        domain: DomainId([1; 32]),
        height,
        prev_hash: [0; 32],
        first_time: 100,
        last_time: 100 + u64::from(n) - 1,
        entry_root: merkle_root(&leaves).unwrap(),
        state_digest: [2; 32],
        count: u32::from(n),
    };
    let attestation = a.attest(&batch_hash(&header));
    Batch {
        header,
        entries,
        attestation,
    }
}

#[test]
fn evidence_for_every_index_verifies() {
    let a = attestor();
    for n in 1..=7u8 {
        let b = batch_of(n, 1, &a);
        for i in 0..u32::from(n) {
            let e = try_evidence(&b, i).unwrap();
            assert_eq!(
                verify_evidence(&e, hw_types::alg::V1_ORDERING, &a.public_key()),
                Ok(())
            );
        }
    }
}

#[test]
fn flipped_bit_in_entry_envelope_is_entry_not_in_batch() {
    let a = attestor();
    let b = batch_of(5, 1, &a);
    let mut e = try_evidence(&b, 2).unwrap();
    if let Envelope::Revocation(r) = &mut e.entry.envelope {
        r.root_sig[0] ^= 1;
    }
    assert_eq!(
        verify_evidence(&e, hw_types::alg::V1_ORDERING, &a.public_key()),
        Err(EvidenceError::EntryNotInBatch)
    );
}

#[test]
fn flipped_bit_in_attestation_is_bad_attestation() {
    let a = attestor();
    let b = batch_of(5, 1, &a);
    let mut e = try_evidence(&b, 2).unwrap();
    e.attestation[0] ^= 1;
    assert_eq!(
        verify_evidence(&e, hw_types::alg::V1_ORDERING, &a.public_key()),
        Err(EvidenceError::BadAttestation)
    );
}

#[test]
fn other_batch_header_with_its_attestation_is_record_time_outside_batch() {
    let a = attestor();
    let b = batch_of(5, 1, &a);
    let mut other = batch_of(5, 2, &a);
    other.header.first_time = 500;
    other.header.last_time = 600;
    other.attestation = a.attest(&batch_hash(&other.header));
    let mut e = try_evidence(&b, 2).unwrap();
    e.header = other.header;
    e.attestation = other.attestation;
    assert_eq!(
        verify_evidence(&e, hw_types::alg::V1_ORDERING, &a.public_key()),
        Err(EvidenceError::RecordTimeOutsideBatch)
    );
}

#[test]
fn wrong_ordering_key_is_bad_attestation() {
    let a = attestor();
    let b = batch_of(3, 1, &a);
    let e = try_evidence(&b, 0).unwrap();
    let other = MlDsa65Attestor::from_seed(&[10; 32]);
    assert_eq!(
        verify_evidence(&e, hw_types::alg::V1_ORDERING, &other.public_key()),
        Err(EvidenceError::BadAttestation)
    );
}

#[test]
fn index_past_count_is_out_of_range() {
    let a = attestor();
    let b = batch_of(3, 1, &a);
    assert!(try_evidence(&b, 3).is_none());
    let mut e = try_evidence(&b, 2).unwrap();
    e.index = 3;
    assert_eq!(
        verify_evidence(&e, hw_types::alg::V1_ORDERING, &a.public_key()),
        Err(EvidenceError::IndexOutOfRange)
    );
}

#[test]
fn evidence_roundtrips_through_canon() {
    let a = attestor();
    let b = batch_of(4, 1, &a);
    let e = try_evidence(&b, 1).unwrap();
    let back = from_bytes(&to_bytes(&e), 1 << 20).unwrap();
    assert_eq!(e, back);
}

#[test]
fn the_three_s5_tamperings_give_three_distinct_errors() {
    let a = attestor();
    let b = batch_of(5, 1, &a);
    let pk = a.public_key();

    let mut t1 = try_evidence(&b, 2).unwrap();
    if let Envelope::Revocation(r) = &mut t1.entry.envelope {
        r.root_sig[0] ^= 1;
    }
    let mut t2 = try_evidence(&b, 2).unwrap();
    t2.attestation[0] ^= 1;
    let mut other = batch_of(5, 2, &a);
    other.header.first_time = 500;
    other.header.last_time = 600;
    other.attestation = a.attest(&batch_hash(&other.header));
    let mut t3 = try_evidence(&b, 2).unwrap();
    t3.header = other.header;
    t3.attestation = other.attestation;

    let errs: BTreeSet<String> = [t1, t2, t3]
        .iter()
        .map(|e| {
            verify_evidence(e, hw_types::alg::V1_ORDERING, &pk)
                .unwrap_err()
                .to_string()
        })
        .collect();
    assert_eq!(errs.len(), 3);
}

#[test]
fn verify_evidence_names_the_ordering_algorithm() {
    use hw_crypto::mldsa::MlDsa87Attestor;
    use hw_types::alg::AlgId;
    let wide = MlDsa87Attestor::from_seed(&[9; 32]);
    let mut b = batch_of(3, 1, &attestor());
    b.attestation = wide.attest(&batch_hash(&b.header));
    let e = try_evidence(&b, 1).unwrap();
    assert_eq!(
        verify_evidence(&e, AlgId::OrderingMlDsa87, &wide.public_key()),
        Ok(())
    );
    // The same bytes under the other row, or under a row that is no ordering row, fail.
    for alg in [AlgId::OrderingMlDsa65, AlgId::MlDsa87, AlgId::P256] {
        assert_eq!(
            verify_evidence(&e, alg, &wide.public_key()),
            Err(EvidenceError::BadAttestation),
            "{alg}"
        );
    }
}
