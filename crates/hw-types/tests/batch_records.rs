// SPDX-License-Identifier: Apache-2.0

use hw_types::batch::*;
use hw_types::canon::{CanonError, from_bytes, to_bytes};
use hw_types::contract::Contract;
use hw_types::genesis::{Genesis, Sealed, V1_KEM_CT_LEN};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId};
use hw_types::records::{Envelope, Revocation};
use hw_types::reject::{Outcome, Reject};
use proptest::prelude::*;

const LIMIT: u32 = 1 << 20;

fn bytes(max: usize) -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec(any::<u8>(), 0..max)
}

fn entry() -> impl Strategy<Value = Entry> {
    (any::<u64>(), any::<[u8; 32]>(), bytes(20), 0u8..26).prop_map(|(t, p, sig, outcome)| Entry {
        record_time: t,
        envelope: Envelope::Revocation(Revocation {
            party: PartyId(p),
            delegation_id: DelegationId(p),
            root_sig: sig,
        }),
        outcome,
    })
}

fn header() -> impl Strategy<Value = BatchHeader> {
    (
        any::<[u8; 32]>(),
        any::<[u64; 3]>(),
        any::<[[u8; 32]; 3]>(),
        any::<u32>(),
    )
        .prop_map(|(d, n, h, count)| BatchHeader {
            domain: DomainId(d),
            height: n[0],
            prev_hash: h[0],
            first_time: n[1],
            last_time: n[2],
            entry_root: h[1],
            state_digest: h[2],
            count,
        })
}

fn batch() -> impl Strategy<Value = Batch> {
    (
        header(),
        proptest::collection::vec(entry(), 1..4),
        bytes(30),
    )
        .prop_map(|(header, entries, attestation)| Batch {
            header,
            entries,
            attestation,
        })
}

proptest! {
    #[test]
    fn batch_roundtrip(b in batch()) {
        prop_assert_eq!(from_bytes::<Batch>(&to_bytes(&b), LIMIT), Ok(b));
    }

    #[test]
    fn evidence_roundtrip(
        e in entry(), index in any::<u32>(),
        path in proptest::collection::vec(any::<[u8; 32]>(), 0..5),
        h in header(), att in bytes(30),
    ) {
        let ev = Evidence { entry: e, index, path, header: h, attestation: att };
        prop_assert_eq!(from_bytes::<Evidence>(&to_bytes(&ev), LIMIT), Ok(ev));
    }

    #[test]
    fn genesis_roundtrip(
        label in ".{0,12}", alg in any::<u8>(), opk in bytes(40), x in any::<[u8; 32]>(),
        kpk in bytes(40), gov in proptest::collection::vec(bytes(20), 0..4),
        threshold in any::<u32>(), created in any::<u64>(),
    ) {
        let g = Genesis {
            domain_label: label, ordering_alg: alg, ordering_pk: opk, seal_classical_pk: x,
            seal_kem_pk: kpk, governance: gov, threshold, created_at: created,
        };
        prop_assert_eq!(&g.domain_preimage(), &to_bytes(&g));
        prop_assert_eq!(from_bytes::<Genesis>(&to_bytes(&g), LIMIT), Ok(g));
    }

    #[test]
    fn contract_roundtrip(
        id in any::<[u8; 32]>(), template in ".{0,12}", args in bytes(30),
        sig in proptest::collection::btree_set(any::<[u8; 32]>(), 0..4),
        obs in proptest::collection::btree_set(any::<[u8; 32]>(), 0..4),
        created in any::<u64>(),
    ) {
        let c = Contract {
            id: ContractId(id), template, args,
            signatories: sig.into_iter().map(PartyId).collect(),
            observers: obs.into_iter().map(PartyId).collect(),
            created_at: created,
        };
        prop_assert_eq!(from_bytes::<Contract>(&to_bytes(&c), LIMIT), Ok(c));
    }
}

fn sample_batch(n: u64) -> Batch {
    Batch {
        header: BatchHeader {
            domain: DomainId([1; 32]),
            height: n,
            prev_hash: [0; 32],
            first_time: 1,
            last_time: 2,
            entry_root: [3; 32],
            state_digest: [4; 32],
            count: 1,
        },
        entries: vec![Entry {
            record_time: 1,
            envelope: Envelope::Revocation(Revocation {
                party: PartyId([5; 32]),
                delegation_id: DelegationId([6; 32]),
                root_sig: vec![7; 4],
            }),
            outcome: 0,
        }],
        attestation: vec![8; 10],
    }
}

#[test]
fn sealed_ciphertext_field_is_1088_raw_bytes() {
    assert_eq!(V1_KEM_CT_LEN, 1088);
    let s = Sealed {
        classical_ephemeral: [1; 32],
        kem_ct: [2; 1088],
        nonce: [3; 12],
        ciphertext: vec![4; 5],
    };
    let b = to_bytes(&s);
    assert_eq!(b.len(), 32 + 1088 + 12 + 4 + 5);
    assert_eq!(&b[32..1120], &[2u8; 1088][..]);
    assert_eq!(&b[1132..1136], &[0, 0, 0, 5]);
    assert_eq!(from_bytes::<Sealed>(&b, LIMIT), Ok(s));
}

#[test]
fn length_prefixed_batches_roundtrip() {
    let bs = vec![sample_batch(1), sample_batch(2), sample_batch(3)];
    let framed = encode_batches(&bs);
    assert_eq!(decode_batches(&framed, LIMIT), Ok(bs.clone()));
    let first = to_bytes(&bs[0]);
    assert_eq!(&framed[..4], &(first.len() as u32).to_be_bytes());
    assert_eq!(decode_batches(&[], LIMIT), Ok(vec![]));
    // A frame above the caller's bound is refused.
    assert_eq!(
        decode_batches(&framed, first.len() as u32 - 1),
        Err(CanonError::TooLong)
    );
}

#[test]
fn decode_batches_rejects_truncated_frame() {
    let framed = encode_batches(&[sample_batch(1), sample_batch(2)]);
    for cut in [1, 3, 4, 10, framed.len() - 1] {
        assert!(decode_batches(&framed[..cut], LIMIT).is_err(), "cut {cut}");
    }
}

#[test]
fn entry_outcome_zero_is_accepted() {
    let mut e = sample_batch(1).entries.remove(0);
    assert_eq!(e.outcome(), Some(Outcome::Accepted));
    e.outcome = 1;
    assert_eq!(e.outcome(), Some(Outcome::Rejected(Reject::WrongDomain)));
    e.outcome = 25;
    assert_eq!(e.outcome(), Some(Outcome::Rejected(Reject::Malformed)));
    e.outcome = 28;
    assert_eq!(e.outcome(), Some(Outcome::Rejected(Reject::BadEvidence)));
    e.outcome = 29;
    assert_eq!(e.outcome(), Some(Outcome::Rejected(Reject::Algorithm)));
    e.outcome = 30;
    assert_eq!(e.outcome(), None);
}
