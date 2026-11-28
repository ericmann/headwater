// SPDX-License-Identifier: Apache-2.0

//! Each record hash is the domain-separated hash of its documented preimage, and moves
//! when the record does.

use hw_crypto::hash::h;
use hw_ledger::build::new_quantum_day;
use hw_ledger::hashes::{batch_hash, command_hash, quantum_day_hash, revocation_hash};
use hw_types::batch::BatchHeader;
use hw_types::ids::{DelegationId, DomainId, PartyId};
use hw_types::records::{Command, Revocation};
use hw_types::tags;

fn revocation(party: u8, lane: u8) -> Revocation {
    Revocation {
        party: PartyId([party; 32]),
        delegation_id: DelegationId([lane; 32]),
        root_sig: vec![1, 2, 3],
    }
}

fn header(height: u64) -> BatchHeader {
    BatchHeader {
        domain: DomainId([4; 32]),
        height,
        prev_hash: [5; 32],
        first_time: 10,
        last_time: 20,
        entry_root: [6; 32],
        state_digest: [7; 32],
        count: 3,
    }
}

#[test]
fn revocation_hash_is_the_tagged_hash_of_its_signing_preimage() {
    let r = revocation(1, 2);
    assert_eq!(
        revocation_hash(&r),
        h(tags::REVOCATION, &r.signing_preimage())
    );
    assert_ne!(revocation_hash(&r), revocation_hash(&revocation(1, 3)));
    assert_ne!(revocation_hash(&r), revocation_hash(&revocation(9, 2)));
    // The signature is not part of what is signed.
    let mut resigned = r.clone();
    resigned.root_sig = vec![9];
    assert_eq!(revocation_hash(&r), revocation_hash(&resigned));
}

#[test]
fn command_hash_is_the_tagged_hash_of_its_canonical_bytes() {
    let create = Command::Create {
        template: "Iou".into(),
        args: vec![1, 2, 3],
    };
    assert_eq!(
        command_hash(&create),
        h(tags::COMMAND, &create.canonical_bytes())
    );
    let other = Command::Create {
        template: "Iou".into(),
        args: vec![1, 2, 4],
    };
    assert_ne!(command_hash(&create), command_hash(&other));
}

#[test]
fn quantum_day_hash_is_the_tagged_hash_of_its_signing_preimage() {
    let q = new_quantum_day(DomainId([1; 32]), 5_000, vec![3, 2], [8; 16], vec![]);
    assert_eq!(
        quantum_day_hash(&q),
        h(tags::QUANTUM_DAY, &q.signing_preimage())
    );
    let later = new_quantum_day(DomainId([1; 32]), 5_001, vec![3, 2], [8; 16], vec![]);
    assert_ne!(quantum_day_hash(&q), quantum_day_hash(&later));
}

#[test]
fn batch_hash_is_the_tagged_hash_of_its_header() {
    let hd = header(7);
    assert_eq!(batch_hash(&hd), h(tags::BATCH, &hd.canonical_bytes()));
    assert_ne!(batch_hash(&hd), batch_hash(&header(8)));
}
