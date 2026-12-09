// SPDX-License-Identifier: Apache-2.0

use hw_types::batch::{BatchHeader, Entry, Evidence};
use hw_types::canon::{CanonError, from_bytes, to_bytes};
use hw_types::contract::Contract;
use hw_types::genesis::{Genesis, Genesis2, Sealed2};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::*;
use proptest::prelude::*;

const LIMIT: u32 = 1 << 20;

fn bytes(max: usize) -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec(any::<u8>(), 0..max)
}

fn party() -> impl Strategy<Value = PartyId> {
    any::<[u8; 32]>().prop_map(PartyId)
}

fn delegation() -> impl Strategy<Value = Delegation> {
    let kind = prop_oneof![
        (any::<u8>(), any::<[u8; 32]>()).prop_map(|(alg, c1)| DelegationKind::Chain { alg, c1 }),
        (any::<u8>(), bytes(40)).prop_map(|(alg, pk)| DelegationKind::Static { alg, pk }),
    ];
    let scope = (
        proptest::collection::vec(".{0,8}", 0..3),
        proptest::option::of(any::<u64>()),
    )
        .prop_map(|(templates, max_amount)| Scope {
            templates,
            max_amount,
        });
    (
        party(),
        any::<[u8; 32]>(),
        kind,
        scope,
        any::<[u64; 3]>(),
        proptest::option::of(any::<[u8; 32]>()),
        any::<[u8; 16]>(),
        bytes(40),
    )
        .prop_map(|(p, d, kind, scope, t, sup, nonce, root_sig)| Delegation {
            party: p,
            domain: DomainId(d),
            kind,
            scope,
            not_before: t[0],
            not_after: t[1],
            max_uses: t[2],
            supersedes: sup.map(DelegationId),
            nonce,
            root_sig,
        })
}

fn authorization() -> impl Strategy<Value = Authorization> {
    (
        party(),
        any::<[u8; 32]>(),
        any::<u64>(),
        bytes(40),
        any::<[u8; 32]>(),
        bytes(40),
    )
        .prop_map(|(party, d, index, pk, c_next, sig)| Authorization {
            party,
            delegation_id: DelegationId(d),
            index,
            pk,
            c_next,
            sig,
        })
}

fn command() -> impl Strategy<Value = Command> {
    prop_oneof![
        (".{0,12}", bytes(30)).prop_map(|(template, args)| Command::Create { template, args }),
        (any::<[u8; 32]>(), ".{0,12}", bytes(30)).prop_map(|(c, choice, args)| {
            Command::Exercise {
                contract_id: ContractId(c),
                choice,
                args,
            }
        }),
    ]
}

fn envelope() -> impl Strategy<Value = Envelope> {
    prop_oneof![
        (any::<u8>(), bytes(40), ".{0,12}", bytes(40)).prop_map(
            |(root_alg, root_pk, label, self_sig)| {
                Envelope::PartyRegistration(PartyRegistration {
                    root_alg,
                    root_pk,
                    label,
                    self_sig,
                })
            }
        ),
        delegation().prop_map(Envelope::Delegation),
        (party(), any::<[u8; 32]>(), bytes(40)).prop_map(|(party, d, root_sig)| {
            Envelope::Revocation(Revocation {
                party,
                delegation_id: DelegationId(d),
                root_sig,
            })
        }),
        (
            any::<[u8; 32]>(),
            any::<[u8; 16]>(),
            any::<u64>(),
            command(),
            proptest::collection::vec(authorization(), 0..3)
        )
            .prop_map(|(d, s, max_sequencing_time, command, authorizations)| {
                Envelope::Submission(Submission {
                    domain: DomainId(d),
                    submission_id: SubmissionId(s),
                    max_sequencing_time,
                    command,
                    authorizations,
                })
            }),
        (
            any::<[u8; 32]>(),
            any::<u64>(),
            bytes(4),
            any::<[u8; 16]>(),
            proptest::collection::vec((any::<u32>(), bytes(40)), 0..3)
        )
            .prop_map(|(d, effective_record_time, affected, nonce, ap)| {
                Envelope::QuantumDay(QuantumDay {
                    domain: DomainId(d),
                    effective_record_time,
                    affected,
                    nonce,
                    approvals: ap
                        .into_iter()
                        .map(|(member, sig)| Approval { member, sig })
                        .collect(),
                })
            }),
    ]
}

proptest! {
    #[test]
    fn envelope_roundtrip(e in envelope()) {
        let b = to_bytes(&e);
        prop_assert_eq!(from_bytes::<Envelope>(&b, LIMIT), Ok(e));
    }

    #[test]
    fn decode_rejects_any_truncation(e in envelope(), cut in any::<prop::sample::Index>()) {
        let b = to_bytes(&e);
        let k = cut.index(b.len());
        prop_assert!(from_bytes::<Envelope>(&b[..k], LIMIT).is_err());
        let mut longer = b.clone();
        longer.push(0);
        prop_assert_eq!(from_bytes::<Envelope>(&longer, LIMIT), Err(CanonError::TrailingBytes));
    }
}

fn sample_delegation() -> Delegation {
    Delegation {
        party: PartyId([1; 32]),
        domain: DomainId([2; 32]),
        kind: DelegationKind::Chain {
            alg: 2,
            c1: [3; 32],
        },
        scope: Scope {
            templates: vec![],
            max_amount: None,
        },
        not_before: 10,
        not_after: 20,
        max_uses: 5,
        supersedes: None,
        nonce: [4; 16],
        root_sig: vec![9; 7],
    }
}

#[test]
fn envelope_variant_indexes_are_0_to_4() {
    let d = sample_delegation();
    let idx = |e: Envelope| to_bytes(&e)[0];
    assert_eq!(
        idx(Envelope::PartyRegistration(PartyRegistration {
            root_alg: 1,
            root_pk: vec![],
            label: String::new(),
            self_sig: vec![],
        })),
        0
    );
    assert_eq!(idx(Envelope::Delegation(d.clone())), 1);
    assert_eq!(
        idx(Envelope::Revocation(Revocation {
            party: d.party,
            delegation_id: DelegationId([0; 32]),
            root_sig: vec![],
        })),
        2
    );
    assert_eq!(
        idx(Envelope::Submission(Submission {
            domain: d.domain,
            submission_id: SubmissionId([0; 16]),
            max_sequencing_time: 0,
            command: Command::Create {
                template: String::new(),
                args: vec![],
            },
            authorizations: vec![],
        })),
        3
    );
    assert_eq!(
        idx(Envelope::QuantumDay(QuantumDay {
            domain: d.domain,
            effective_record_time: 0,
            affected: vec![],
            nonce: [0; 16],
            approvals: vec![],
        })),
        4
    );
}

#[test]
fn unknown_envelope_variant_rejected() {
    assert_eq!(
        from_bytes::<Envelope>(&[7], LIMIT),
        Err(CanonError::UnknownVariant)
    );
    assert_eq!(
        from_bytes::<Envelope>(&[255], LIMIT),
        Err(CanonError::UnknownVariant)
    );
}

#[test]
fn delegation_preimage_excludes_root_sig() {
    let mut a = sample_delegation();
    let mut b = a.clone();
    b.root_sig = vec![0xee; 100];
    assert_eq!(a.signing_preimage(), b.signing_preimage());
    // The full encoding does include it, at the end.
    let full = to_bytes(&a);
    let pre = a.signing_preimage();
    assert!(full.starts_with(&pre));
    assert_eq!(full.len(), pre.len() + 4 + a.root_sig.len());
    // Any other field changes the preimage.
    a.max_uses += 1;
    assert_ne!(a.signing_preimage(), b.signing_preimage());
}

#[test]
fn authorization_preimage_field_order() {
    let a = Authorization {
        party: PartyId([1; 32]),
        delegation_id: DelegationId([2; 32]),
        index: 0x0102_0304_0506_0708,
        pk: vec![7; 33],
        c_next: [3; 32],
        sig: vec![8; 64],
    };
    let p = a.signing_preimage(&DomainId([9; 32]), &SubmissionId([5; 16]), 0xAA, &[6; 32]);
    assert_eq!(p.len(), 32 + 16 + 8 + 32 + 32 + 32 + 8 + 32);
    assert_eq!(&p[0..32], &[9; 32]);
    assert_eq!(&p[32..48], &[5; 16]);
    assert_eq!(&p[48..56], &0xAAu64.to_be_bytes());
    assert_eq!(&p[56..88], &[6; 32]);
    assert_eq!(&p[88..120], &[1; 32]);
    assert_eq!(&p[120..152], &[2; 32]);
    assert_eq!(&p[152..160], &0x0102_0304_0506_0708u64.to_be_bytes());
    assert_eq!(&p[160..192], &[3; 32]);
    // pk and sig are not part of the preimage.
}

#[test]
fn static_kind_encodes_pk_length_prefixed() {
    let k = DelegationKind::Static {
        alg: 4,
        pk: vec![0xab, 0xcd, 0xef],
    };
    assert_eq!(to_bytes(&k), vec![1, 4, 0, 0, 0, 3, 0xab, 0xcd, 0xef]);
    let c = DelegationKind::Chain {
        alg: 2,
        c1: [7; 32],
    };
    let b = to_bytes(&c);
    assert_eq!(&b[..2], &[0, 2]);
    assert_eq!(b.len(), 34);
    assert_eq!(from_bytes::<DelegationKind>(&b, LIMIT), Ok(c));
}

#[test]
fn small_preimages_follow_canon() {
    let reg = PartyRegistration {
        root_alg: 1,
        root_pk: vec![1, 2],
        label: "ab".into(),
        self_sig: vec![9; 3],
    };
    assert_eq!(
        reg.signing_preimage(),
        vec![1, 0, 0, 0, 2, 1, 2, 0, 0, 0, 2, b'a', b'b']
    );
    assert_eq!(party_id_preimage(1, &[1, 2]), vec![1, 0, 0, 0, 2, 1, 2]);
    assert_eq!(commit_preimage(2, &[5]), vec![2, 0, 0, 0, 1, 5]);
    let rev = Revocation {
        party: PartyId([1; 32]),
        delegation_id: DelegationId([2; 32]),
        root_sig: vec![0; 5],
    };
    let p = rev.signing_preimage();
    assert_eq!(p.len(), 64);
    let q = QuantumDay {
        domain: DomainId([1; 32]),
        effective_record_time: 7,
        affected: vec![2, 3],
        nonce: [4; 16],
        approvals: vec![Approval {
            member: 1,
            sig: vec![],
        }],
    };
    let p = q.signing_preimage();
    assert_eq!(p.len(), 32 + 8 + 4 + 2 + 16);
    assert_eq!(&p[40..46], &[0, 0, 0, 2, 2, 3]);
}

fn evidence(command: Command) -> Evidence {
    Evidence {
        entry: Entry {
            record_time: 7,
            envelope: Envelope::Submission(Submission {
                domain: DomainId([1; 32]),
                submission_id: SubmissionId([2; 16]),
                max_sequencing_time: 8,
                command,
                authorizations: Vec::new(),
            }),
            outcome: 0,
        },
        index: 0,
        path: vec![[3; 32]],
        header: BatchHeader {
            domain: DomainId([1; 32]),
            height: 1,
            prev_hash: [0; 32],
            first_time: 7,
            last_time: 7,
            entry_root: [4; 32],
            state_digest: [5; 32],
            count: 1,
        },
        attestation: vec![6; 8],
    }
}

fn unassign() -> Command {
    Command::Unassign {
        contract_id: ContractId([9; 32]),
        target: DomainId([10; 32]),
        contract_digest: [11; 32],
    }
}

fn assign() -> Command {
    Command::Assign {
        contract: Contract {
            id: ContractId([9; 32]),
            template: "Iou".into(),
            args: vec![1, 2],
            signatories: [PartyId([12; 32])].into(),
            observers: [PartyId([13; 32])].into(),
            created_at: 3,
        },
        evidence: Box::new(evidence(unassign())),
    }
}

fn domain_link() -> DomainLink {
    DomainLink {
        domain: DomainId([1; 32]),
        peer_genesis: Genesis {
            domain_label: "peer".into(),
            ordering_alg: 5,
            ordering_pk: vec![2; 4],
            seal_classical_pk: [3; 32],
            seal_kem_pk: vec![4; 4],
            governance: vec![vec![5; 4]],
            threshold: 1,
            created_at: 6,
        },
        inbound: Inbound::PqOnly,
        active: true,
        nonce: [7; 16],
        approvals: vec![Approval {
            member: 0,
            sig: vec![8; 4],
        }],
    }
}

#[test]
fn new_command_variants_round_trip() {
    let reclaim = Command::Reclaim {
        evidence: Box::new(evidence(assign())),
    };
    for (index, command) in [(2u8, unassign()), (3, assign()), (4, reclaim)] {
        let bytes = to_bytes(&command);
        assert_eq!(bytes[0], index);
        assert_eq!(from_bytes::<Command>(&bytes, LIMIT), Ok(command));
    }
}

#[test]
fn domain_link_round_trips() {
    for (inbound, active) in [(Inbound::Any, false), (Inbound::PqOnly, true)] {
        let mut link = domain_link();
        link.inbound = inbound;
        link.active = active;
        let envelope = Envelope::DomainLink(link);
        let bytes = to_bytes(&envelope);
        assert_eq!(bytes[0], 5);
        assert_eq!(from_bytes::<Envelope>(&bytes, LIMIT), Ok(envelope));
    }
}

fn domain_link2() -> DomainLink2 {
    DomainLink2 {
        domain: DomainId([1; 32]),
        peer_genesis: Genesis2 {
            domain_label: "peer".into(),
            ordering_alg: 13,
            ordering_pk: vec![2; 4],
            seal_alg: 15,
            seal_classical_pk: vec![3; 49],
            seal_kem_pk: vec![4; 4],
            governance_alg: 14,
            governance: vec![vec![5; 4]],
            threshold: 1,
            root_algs: vec![9],
            chain_algs: vec![10],
            static_algs: vec![12],
            created_at: 6,
        },
        inbound: Inbound::PqOnly,
        active: true,
        nonce: [7; 16],
        approvals: vec![Approval {
            member: 0,
            sig: vec![8; 4],
        }],
    }
}

#[test]
fn domain_link2_round_trips() {
    for (inbound, active) in [(Inbound::Any, false), (Inbound::PqOnly, true)] {
        let mut link = domain_link2();
        link.inbound = inbound;
        link.active = active;
        let envelope = Envelope::DomainLink2(link);
        let bytes = to_bytes(&envelope);
        assert_eq!(bytes[0], 6);
        assert_eq!(from_bytes::<Envelope>(&bytes, LIMIT), Ok(envelope));
    }
}

#[test]
fn domain_link2_with_an_unsorted_peer_list_fails_to_decode() {
    let link = domain_link2();
    let good = to_bytes(&link);
    assert_eq!(from_bytes::<DomainLink2>(&good, LIMIT), Ok(link.clone()));
    // Two root algorithms in descending order: the peer genesis does not decode, so the
    // record is no envelope at all.
    let mut unsorted = link;
    unsorted.peer_genesis.root_algs = vec![9, 1];
    let bytes = to_bytes(&unsorted);
    assert_eq!(
        from_bytes::<DomainLink2>(&bytes, LIMIT),
        Err(CanonError::Unsorted)
    );
    let envelope = to_bytes(&Envelope::DomainLink2(unsorted));
    assert_eq!(
        from_bytes::<Envelope>(&envelope, LIMIT),
        Err(CanonError::Unsorted)
    );
}

#[test]
fn envelope_variant_7_is_rejected() {
    let mut bytes = to_bytes(&Envelope::DomainLink(domain_link()));
    bytes[0] = 7;
    assert_eq!(
        from_bytes::<Envelope>(&bytes, LIMIT),
        Err(CanonError::UnknownVariant)
    );
}

#[test]
fn command_variant_5_is_rejected() {
    let mut bytes = to_bytes(&unassign());
    bytes[0] = 5;
    assert_eq!(
        from_bytes::<Command>(&bytes, LIMIT),
        Err(CanonError::UnknownVariant)
    );
}

#[test]
fn domain_link_active_byte_above_1_is_rejected() {
    let link = domain_link();
    let mut bytes = to_bytes(&link);
    // `domain`, then `peer_genesis`, then one byte of `inbound`.
    let at = 32 + to_bytes(&link.peer_genesis).len() + 1;
    assert_eq!(bytes[at], 1);
    bytes[at] = 2;
    assert_eq!(
        from_bytes::<DomainLink>(&bytes, LIMIT),
        Err(CanonError::BadBool)
    );
}

#[test]
fn domain_link_signing_preimage_layout() {
    let link = domain_link();
    let peer = DomainId([14; 32]);
    let mut want = Vec::new();
    want.extend_from_slice(&[1; 32]);
    want.extend_from_slice(&[14; 32]);
    want.extend_from_slice(&[1, 1]);
    want.extend_from_slice(&[7; 16]);
    assert_eq!(link.signing_preimage(&peer), want);
}

#[test]
fn evidence_nested_without_end_is_rejected_not_recursed() {
    let mut command = unassign();
    for _ in 0..64 {
        command = Command::Reclaim {
            evidence: Box::new(evidence(command)),
        };
    }
    assert_eq!(
        from_bytes::<Command>(&to_bytes(&command), LIMIT),
        Err(CanonError::TooDeep)
    );
}

fn sealed2() -> impl Strategy<Value = Sealed2> {
    (
        any::<u8>(),
        bytes(60),
        bytes(60),
        any::<[u8; 12]>(),
        bytes(80),
    )
        .prop_map(
            |(alg, classical_ephemeral, kem_ct, nonce, ciphertext)| Sealed2 {
                alg,
                classical_ephemeral,
                kem_ct,
                nonce,
                ciphertext,
            },
        )
}

proptest! {
    #[test]
    fn sealed2_round_trips(s in sealed2()) {
        let bytes = to_bytes(&s);
        let back: Sealed2 = from_bytes(&bytes, LIMIT).unwrap();
        prop_assert_eq!(back, s);
    }

    #[test]
    fn sealed2_trailing_bytes_are_rejected(s in sealed2(), extra in 1usize..5) {
        let mut bytes = to_bytes(&s);
        bytes.extend(std::iter::repeat_n(0u8, extra));
        prop_assert!(from_bytes::<Sealed2>(&bytes, LIMIT).is_err());
    }
}

#[test]
fn sealed2_encodes_its_fields_in_order() {
    let s = Sealed2 {
        alg: 15,
        classical_ephemeral: vec![1, 2],
        kem_ct: vec![3],
        nonce: [9; 12],
        ciphertext: vec![4, 5],
    };
    let mut want = vec![15u8];
    want.extend([0, 0, 0, 2, 1, 2]);
    want.extend([0, 0, 0, 1, 3]);
    want.extend([9u8; 12]);
    want.extend([0, 0, 0, 2, 4, 5]);
    assert_eq!(to_bytes(&s), want);
}
