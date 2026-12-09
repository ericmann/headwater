// SPDX-License-Identifier: Apache-2.0

//! The new `Command` and `Envelope` variants are appended: one value of every 0.1
//! variant still encodes to the bytes the `v0.2.0` tag produced (SPEC 6.1).

use hw_types::canon::{from_bytes, to_bytes};
use hw_types::hexfmt;
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{
    Approval, Authorization, Command, Delegation, DelegationKind, Envelope, PartyRegistration,
    QuantumDay, Revocation, Scope, Submission,
};

fn create() -> Command {
    Command::Create {
        template: "Iou".into(),
        args: vec![1, 2, 3],
    }
}

fn exercise() -> Command {
    Command::Exercise {
        contract_id: ContractId([4; 32]),
        choice: "Transfer".into(),
        args: vec![5, 6],
    }
}

fn delegation(kind: DelegationKind, supersedes: Option<DelegationId>) -> Envelope {
    Envelope::Delegation(Delegation {
        party: PartyId([7; 32]),
        domain: DomainId([8; 32]),
        kind,
        scope: Scope {
            templates: vec!["Iou".into()],
            max_amount: Some(9),
        },
        not_before: 10,
        not_after: 11,
        max_uses: 12,
        supersedes,
        nonce: [13; 16],
        root_sig: vec![14; 4],
    })
}

/// One value of every 0.1 `Command` and `Envelope` variant, under a stable name.
fn commands() -> Vec<(&'static str, Command)> {
    vec![
        ("command_create", create()),
        ("command_exercise", exercise()),
    ]
}

fn envelopes() -> Vec<(&'static str, Envelope)> {
    vec![
        (
            "envelope_party_registration",
            Envelope::PartyRegistration(PartyRegistration {
                root_alg: 1,
                root_pk: vec![2; 4],
                label: "A".into(),
                self_sig: vec![3; 4],
            }),
        ),
        (
            "envelope_delegation_chain",
            delegation(
                DelegationKind::Chain {
                    alg: 2,
                    c1: [15; 32],
                },
                None,
            ),
        ),
        (
            "envelope_delegation_static",
            delegation(
                DelegationKind::Static {
                    alg: 4,
                    pk: vec![16; 4],
                },
                Some(DelegationId([17; 32])),
            ),
        ),
        (
            "envelope_revocation",
            Envelope::Revocation(Revocation {
                party: PartyId([18; 32]),
                delegation_id: DelegationId([19; 32]),
                root_sig: vec![20; 4],
            }),
        ),
        (
            "envelope_submission",
            Envelope::Submission(Submission {
                domain: DomainId([21; 32]),
                submission_id: SubmissionId([22; 16]),
                max_sequencing_time: 23,
                command: exercise(),
                authorizations: vec![Authorization {
                    party: PartyId([24; 32]),
                    delegation_id: DelegationId([25; 32]),
                    index: 26,
                    pk: vec![27; 4],
                    c_next: [28; 32],
                    sig: vec![29; 4],
                }],
            }),
        ),
        (
            "envelope_quantum_day",
            Envelope::QuantumDay(QuantumDay {
                domain: DomainId([30; 32]),
                effective_record_time: 31,
                affected: vec![2, 3],
                nonce: [32; 16],
                approvals: vec![Approval {
                    member: 1,
                    sig: vec![33; 4],
                }],
            }),
        ),
    ]
}

const BYTES_0_2: &str = include_str!("fixtures/variants-0.2.txt");

fn committed(name: &str) -> Vec<u8> {
    let hex = BYTES_0_2
        .lines()
        .filter_map(|l| l.split_once(" = "))
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no committed bytes for {name}"))
        .1;
    hexfmt::decode(hex).unwrap()
}

#[test]
fn every_0_1_variant_encodes_to_its_v0_2_0_bytes() {
    for (name, value) in commands() {
        assert_eq!(to_bytes(&value), committed(name), "{name}");
    }
    for (name, value) in envelopes() {
        assert_eq!(to_bytes(&value), committed(name), "{name}");
    }
    assert_eq!(
        commands().len() + envelopes().len(),
        BYTES_0_2.lines().count()
    );
}

#[test]
fn every_0_1_variant_decodes_from_its_v0_2_0_bytes() {
    for (name, value) in commands() {
        let back: Command = from_bytes(&committed(name), u32::MAX).unwrap();
        assert_eq!(back, value, "{name}");
    }
    for (name, value) in envelopes() {
        let back: Envelope = from_bytes(&committed(name), u32::MAX).unwrap();
        assert_eq!(back, value, "{name}");
    }
}
