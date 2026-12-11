// SPDX-License-Identifier: Apache-2.0

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_crypto::traits::{Attestor, KeyPair, RootScheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, StaticSigner, commitment_at, first_commitment, id_of,
    new_delegation, new_registration, new_revocation, new_submission, party_of,
};
use hw_ledger::hashes::{batch_hash, leaf_hash};
use hw_ledger::merkle::merkle_root;
use hw_ledger::state::{genesis_state, genesis_state_params};
use hw_ledger::{LinkState, State, apply, state_digest, verify_and_replay};
use hw_types::alg::AlgId;
use hw_types::batch::{Batch, BatchHeader, Entry, Evidence};
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::config::Config;
use hw_types::contract::Contract;
use hw_types::genesis::{DomainParams, Genesis, Genesis2};
use hw_types::ids::{ContractId, DelegationId, DomainId, PartyId, SubmissionId};
use hw_types::records::{
    Approval, Authorization, Command, Delegation, DelegationKind, DomainLink, DomainLink2,
    Envelope, Inbound, PartyRegistration, QuantumDay, Revocation, Scope, Submission,
};
use hw_types::reject::Outcome;
use proptest::prelude::*;
use std::sync::OnceLock;

/// A peer the fixture holds a link record for, so that generated evidence can get past
/// the first step of a reassignment.
const PEER: DomainId = DomainId([77; 32]);

fn config() -> Config {
    Config::default()
}

fn genesis() -> Genesis {
    Genesis {
        domain_label: "props".into(),
        ordering_alg: 5,
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    }
}

struct Fixture {
    base: State,
    /// Correctly signed envelopes that are valid against `base`.
    valid: Vec<Envelope>,
}

fn build_fixture() -> Fixture {
    let mut st = genesis_state(&genesis(), &config());
    st.links.insert(
        PEER,
        LinkState {
            ordering_pk: MlDsa65Attestor::from_seed(&[77; 32]).public_key(),
            ordering_alg: AlgId::OrderingMlDsa65,
            inbound: Inbound::Any,
            active: true,
            used_nonces: Default::default(),
        },
    );
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let mut parties: Vec<(KeyPair, PartyId)> = Vec::new();
    for seed in [1u8, 2] {
        let keys = scheme.keygen(&vec![seed; scheme.seed_len()]).unwrap();
        let reg = new_registration(scheme, &keys, "p");
        assert_eq!(
            apply(&mut st, 1, &Envelope::PartyRegistration(reg)),
            Outcome::Accepted
        );
        let id = party_of(scheme, &keys);
        parties.push((keys, id));
    }
    let delegate = |st: &mut State, who: usize, kind: DelegationKind, nonce: u8| {
        let (keys, id) = &parties[who];
        let d = new_delegation(
            scheme,
            keys,
            DelegationParams {
                party: *id,
                domain: st.domain,
                kind,
                scope: Scope {
                    templates: vec![],
                    max_amount: None,
                },
                not_before: 0,
                not_after: 1_000_000,
                max_uses: 1000,
                supersedes: None,
                nonce: [nonce; 16],
            },
        );
        let did = id_of(&d);
        assert_eq!(apply(st, 2, &Envelope::Delegation(d)), Outcome::Accepted);
        did
    };
    let p256 = AlgId::P256;
    let ed = AlgId::Ed25519;
    let c1 = delegate(
        &mut st,
        0,
        DelegationKind::Chain {
            alg: p256.to_u8(),
            c1: first_commitment(p256, &[11; 32]),
        },
        1,
    );
    let c2 = delegate(
        &mut st,
        1,
        DelegationKind::Chain {
            alg: ed.to_u8(),
            c1: first_commitment(ed, &[12; 32]),
        },
        2,
    );
    let ml44 = AlgId::MlDsa44;
    let sc = lane_scheme(ml44).unwrap();
    let mut cand = [13u8; 32];
    let skeys = loop {
        if let Some(k) = sc.keypair_from_bytes(&cand) {
            break k;
        }
        cand[0] = cand[0].wrapping_add(1);
    };
    let c3 = delegate(
        &mut st,
        0,
        DelegationKind::Static {
            alg: ml44.to_u8(),
            pk: skeys.pk.clone(),
        },
        3,
    );
    let mut s1 = ChainSigner::new(p256, [11; 32], parties[0].1, c1);
    let mut s2 = ChainSigner::new(ed, [12; 32], parties[1].1, c2);
    let s3 = StaticSigner {
        alg: ml44,
        keys: skeys,
        party: parties[0].1,
        delegation_id: c3,
    };
    let command = |who: usize| {
        let mut args = Vec::new();
        args.extend_from_slice(&parties[who].1.0);
        args.extend_from_slice(&parties[who].1.0);
        args.extend_from_slice(&5u64.to_be_bytes());
        Command::Create {
            template: "Iou".into(),
            args,
        }
    };
    let dom = st.domain;
    let mut valid = Vec::new();
    let sid1 = SubmissionId([1; 16]);
    let cmd = command(0);
    let a = s1.authorize(&dom, &sid1, 900_000, &cmd);
    valid.push(Envelope::Submission(new_submission(
        dom,
        sid1,
        900_000,
        cmd,
        vec![a],
    )));
    let sid2 = SubmissionId([2; 16]);
    let cmd = command(1);
    let a = s2.authorize(&dom, &sid2, 900_000, &cmd);
    valid.push(Envelope::Submission(new_submission(
        dom,
        sid2,
        900_000,
        cmd,
        vec![a],
    )));
    let sid3 = SubmissionId([3; 16]);
    let cmd = command(0);
    let a = s3.authorize(&dom, &sid3, 900_000, &cmd);
    valid.push(Envelope::Submission(new_submission(
        dom,
        sid3,
        900_000,
        cmd,
        vec![a],
    )));
    // A two-party submission.
    let sid4 = SubmissionId([4; 16]);
    let cmd = command(0);
    let a1 = s1.authorize(&dom, &sid4, 900_000, &cmd);
    let a2 = s2.authorize(&dom, &sid4, 900_000, &cmd);
    valid.push(Envelope::Submission(new_submission(
        dom,
        sid4,
        900_000,
        cmd,
        vec![a1, a2],
    )));
    valid.push(Envelope::Revocation(new_revocation(
        scheme,
        &parties[1].0,
        parties[1].1,
        c2,
    )));
    let keys3 = scheme.keygen(&vec![3; scheme.seed_len()]).unwrap();
    valid.push(Envelope::PartyRegistration(new_registration(
        scheme, &keys3, "q",
    )));
    Fixture { base: st, valid }
}

/// Two fixtures built separately from the same seeds.
fn fixtures() -> &'static (Fixture, Fixture) {
    static F: OnceLock<(Fixture, Fixture)> = OnceLock::new();
    F.get_or_init(|| (build_fixture(), build_fixture()))
}

fn max_bytes() -> u32 {
    fixtures().0.base.rules.max_record_bytes
}

fn arr<const N: usize>() -> impl Strategy<Value = [u8; N]> {
    prop::collection::vec(any::<u8>(), N).prop_map(|v| {
        let mut a = [0u8; N];
        a.copy_from_slice(&v);
        a
    })
}

fn bytes(max: usize) -> impl Strategy<Value = Vec<u8>> {
    prop::collection::vec(any::<u8>(), 0..max)
}

/// Evidence whose entry holds `command`: attested by the linked peer's key or not,
/// under the peer's domain or another.
fn arb_evidence(
    command: impl Strategy<Value = Command> + 'static,
) -> impl Strategy<Value = Evidence> {
    (
        command,
        (arr::<32>(), any::<bool>(), any::<bool>()),
        (any::<u64>(), any::<u8>(), any::<u32>()),
        prop::collection::vec(arr::<32>(), 0..3),
    )
        .prop_map(
            |(command, (other, from_peer, signed), (record_time, outcome, index), path)| {
                let entry = Entry {
                    record_time,
                    envelope: Envelope::Submission(Submission {
                        domain: DomainId(other),
                        submission_id: SubmissionId([6; 16]),
                        max_sequencing_time: u64::MAX,
                        command,
                        authorizations: Vec::new(),
                    }),
                    outcome,
                };
                let header = BatchHeader {
                    domain: if from_peer { PEER } else { DomainId(other) },
                    height: 1,
                    prev_hash: [0; 32],
                    first_time: record_time,
                    last_time: record_time,
                    entry_root: merkle_root(&[leaf_hash(&entry)]).unwrap_or([0; 32]),
                    state_digest: [0; 32],
                    count: 1,
                };
                let attestation = if signed {
                    MlDsa65Attestor::from_seed(&[77; 32]).attest(&batch_hash(&header))
                } else {
                    Vec::new()
                };
                Evidence {
                    entry,
                    index: index % 2,
                    path,
                    header,
                    attestation,
                }
            },
        )
}

fn arb_contract() -> impl Strategy<Value = Contract> {
    (
        arr::<32>(),
        prop_oneof![Just("Iou".to_string()), ".{0,8}"],
        bytes(80),
        prop::collection::btree_set(arr::<32>().prop_map(PartyId), 0..3),
        any::<u64>(),
    )
        .prop_map(|(id, template, args, parties, created_at)| Contract {
            id: ContractId(id),
            template,
            args,
            signatories: parties.clone(),
            observers: parties,
            created_at,
        })
}

fn arb_plain_command() -> impl Strategy<Value = Command> {
    prop_oneof![
        (".{0,8}", bytes(80)).prop_map(|(template, args)| Command::Create { template, args }),
        (arr::<32>(), ".{0,8}", bytes(40)).prop_map(|(c, choice, args)| Command::Exercise {
            contract_id: ContractId(c),
            choice,
            args
        }),
        (arr::<32>(), arr::<32>(), arr::<32>()).prop_map(|(c, t, d)| Command::Unassign {
            contract_id: ContractId(c),
            target: DomainId(t),
            contract_digest: d,
        }),
    ]
}

fn arb_assign() -> impl Strategy<Value = Command> {
    (arb_contract(), arb_evidence(arb_plain_command())).prop_map(|(contract, evidence)| {
        Command::Assign {
            contract,
            evidence: Box::new(evidence),
        }
    })
}

fn arb_command() -> impl Strategy<Value = Command> {
    prop_oneof![
        3 => arb_plain_command(),
        1 => arb_assign(),
        1 => arb_evidence(arb_assign()).prop_map(|evidence| Command::Reclaim {
            evidence: Box::new(evidence),
        }),
    ]
}

fn arb_auth() -> impl Strategy<Value = Authorization> {
    (
        arr::<32>(),
        arr::<32>(),
        any::<u64>(),
        bytes(70),
        arr::<32>(),
        bytes(70),
    )
        .prop_map(|(p, d, index, pk, c_next, sig)| Authorization {
            party: PartyId(p),
            delegation_id: DelegationId(d),
            index,
            pk,
            c_next,
            sig,
        })
}

fn arb_kind() -> impl Strategy<Value = DelegationKind> {
    prop_oneof![
        (any::<u8>(), arr::<32>()).prop_map(|(alg, c1)| DelegationKind::Chain { alg, c1 }),
        (any::<u8>(), bytes(70)).prop_map(|(alg, pk)| DelegationKind::Static { alg, pk }),
    ]
}

fn arb_envelope() -> impl Strategy<Value = Envelope> {
    let reg = (any::<u8>(), bytes(70), ".{0,70}", bytes(70)).prop_map(
        |(root_alg, root_pk, label, self_sig)| {
            Envelope::PartyRegistration(PartyRegistration {
                root_alg,
                root_pk,
                label,
                self_sig,
            })
        },
    );
    let deleg = (
        (arr::<32>(), arr::<32>(), arb_kind()),
        (
            prop::collection::vec(".{0,6}", 0..3),
            prop::option::of(any::<u64>()),
        ),
        (any::<u64>(), any::<u64>(), any::<u64>()),
        (prop::option::of(arr::<32>()), arr::<16>(), bytes(70)),
    )
        .prop_map(
            |((p, dom, kind), (templates, max_amount), (nb, na, mu), (sup, nonce, root_sig))| {
                Envelope::Delegation(Delegation {
                    party: PartyId(p),
                    domain: DomainId(dom),
                    kind,
                    scope: Scope {
                        templates,
                        max_amount,
                    },
                    not_before: nb,
                    not_after: na,
                    max_uses: mu,
                    supersedes: sup.map(DelegationId),
                    nonce,
                    root_sig,
                })
            },
        );
    let revoke = (arr::<32>(), arr::<32>(), bytes(70)).prop_map(|(p, d, root_sig)| {
        Envelope::Revocation(Revocation {
            party: PartyId(p),
            delegation_id: DelegationId(d),
            root_sig,
        })
    });
    let sub = (
        arr::<32>(),
        arr::<16>(),
        any::<u64>(),
        arb_command(),
        prop::collection::vec(arb_auth(), 0..4),
    )
        .prop_map(|(dom, sid, max, command, authorizations)| {
            Envelope::Submission(Submission {
                domain: DomainId(dom),
                submission_id: SubmissionId(sid),
                max_sequencing_time: max,
                command,
                authorizations,
            })
        });
    let qd = (
        arr::<32>(),
        any::<u64>(),
        bytes(8),
        arr::<16>(),
        prop::collection::vec((any::<u32>(), bytes(70)), 0..3),
    )
        .prop_map(|(dom, t, affected, nonce, approvals)| {
            Envelope::QuantumDay(QuantumDay {
                domain: DomainId(dom),
                effective_record_time: t,
                affected,
                nonce,
                approvals: approvals
                    .into_iter()
                    .map(|(member, sig)| Approval { member, sig })
                    .collect(),
            })
        });
    let link = (
        (arr::<32>(), ".{0,8}", any::<u8>(), bytes(70)),
        (any::<bool>(), any::<bool>(), arr::<16>()),
        prop::collection::vec((any::<u32>(), bytes(70)), 0..3),
    )
        .prop_map(
            |((dom, label, ordering_alg, ordering_pk), (pq_only, active, nonce), approvals)| {
                let mut peer = genesis();
                peer.domain_label = label;
                peer.ordering_alg = ordering_alg;
                peer.ordering_pk = ordering_pk;
                Envelope::DomainLink(DomainLink {
                    domain: DomainId(dom),
                    peer_genesis: peer,
                    inbound: if pq_only {
                        Inbound::PqOnly
                    } else {
                        Inbound::Any
                    },
                    active,
                    nonce,
                    approvals: approvals
                        .into_iter()
                        .map(|(member, sig)| Approval { member, sig })
                        .collect(),
                })
            },
        );
    let link2 = (
        (arr::<32>(), ".{0,8}", any::<u8>(), bytes(70)),
        (any::<bool>(), any::<bool>(), arr::<16>()),
        (
            any::<u8>(),
            any::<u8>(),
            bytes(20),
            bytes(6),
            bytes(6),
            bytes(6),
        ),
        prop::collection::vec((any::<u32>(), bytes(70)), 0..3),
    )
        .prop_map(
            |(
                (dom, label, ordering_alg, ordering_pk),
                (pq_only, active, nonce),
                (seal_alg, governance_alg, seal_pk, roots, chains, statics),
                approvals,
            )| {
                // The lists are arbitrary: `apply` takes a decoded record, and a decoder
                // that refuses an unsorted list is tested elsewhere.
                let peer = Genesis2 {
                    domain_label: label,
                    ordering_alg,
                    ordering_pk,
                    seal_alg,
                    seal_classical_pk: seal_pk,
                    seal_kem_pk: vec![5],
                    governance_alg,
                    governance: vec![vec![7]],
                    threshold: 1,
                    root_algs: roots,
                    chain_algs: chains,
                    static_algs: statics,
                    created_at: 0,
                };
                Envelope::DomainLink2(DomainLink2 {
                    domain: DomainId(dom),
                    peer_genesis: peer,
                    inbound: if pq_only {
                        Inbound::PqOnly
                    } else {
                        Inbound::Any
                    },
                    active,
                    nonce,
                    approvals: approvals
                        .into_iter()
                        .map(|(member, sig)| Approval { member, sig })
                        .collect(),
                })
            },
        );
    prop_oneof![reg, deleg, revoke, sub, qd, link, link2]
}

/// A correctly signed fixture envelope with one byte of its encoding changed.
fn arb_mutated() -> impl Strategy<Value = Envelope> {
    let n = fixtures().0.valid.len();
    (0..n, any::<prop::sample::Index>(), any::<u8>()).prop_filter_map(
        "mutation must decode",
        move |(i, pos, x)| {
            let mut b = to_bytes(&fixtures().0.valid[i]);
            let at = pos.index(b.len());
            b[at] ^= x | 1;
            from_bytes::<Envelope>(&b, max_bytes()).ok()
        },
    )
}

fn arb_any_envelope() -> impl Strategy<Value = Envelope> {
    let n = fixtures().0.valid.len();
    prop_oneof![
        arb_envelope(),
        arb_mutated(),
        (0..n).prop_map(|i| fixtures().0.valid[i].clone()),
    ]
}

/// `command` under a fresh authorization of the first fixture party's `Chain` lane.
fn signed(command: Command) -> Envelope {
    let state = &fixtures().0.base;
    let (id, lane) = state
        .lanes
        .iter()
        .find(|(_, l)| matches!(l.delegation.kind, DelegationKind::Chain { alg, .. } if alg == AlgId::P256.to_u8()))
        .unwrap();
    let signer = ChainSigner::new(AlgId::P256, [11; 32], lane.delegation.party, *id);
    let sid = SubmissionId([9; 16]);
    let next = commitment_at(AlgId::P256, &[11; 32], 2);
    let a = signer.authorize_at(1, next, &state.domain, &sid, u64::MAX, &command);
    Envelope::Submission(new_submission(
        state.domain,
        sid,
        u64::MAX,
        command,
        vec![a],
    ))
}

/// The envelope aimed at `domain`, so the checks past `E_WRONG_DOMAIN` run.
fn retarget(env: Envelope, domain: DomainId) -> Envelope {
    match env {
        Envelope::Delegation(mut d) => {
            d.domain = domain;
            Envelope::Delegation(d)
        }
        Envelope::Submission(mut s) => {
            s.domain = domain;
            Envelope::Submission(s)
        }
        Envelope::QuantumDay(mut q) => {
            q.domain = domain;
            Envelope::QuantumDay(q)
        }
        Envelope::DomainLink(mut l) => {
            l.domain = domain;
            Envelope::DomainLink(l)
        }
        Envelope::DomainLink2(mut l) => {
            l.domain = domain;
            Envelope::DomainLink2(l)
        }
        other => other,
    }
}

fn cfg() -> ProptestConfig {
    ProptestConfig::with_cases(96)
}

proptest! {
    #![proptest_config(cfg())]

    #[test]
    fn apply_never_panics(
        env in arb_any_envelope(),
        data in bytes(600),
        command in arb_command(),
        t in any::<u64>(),
    ) {
        let mut st = fixtures().0.base.clone();
        let _ = apply(&mut st, t, &env);
        // The same reassignment commands, signed validly on a fixture lane, reach
        // interpretation.
        let _ = apply(&mut st, 20, &signed(command));
        if let Ok(env) = from_bytes::<Envelope>(&data, max_bytes()) {
            let _ = apply(&mut st, t, &env);
        }
    }

    /// A version-2 domain that accepts an arbitrary subset of rows: registrations,
    /// delegations, quantum days and links aimed at it, and arbitrary bytes decoded as an
    /// envelope, a `Genesis2` or a `DomainLink2`.
    #[test]
    fn apply_never_panics_on_v2_domains(
        roots in prop::sample::subsequence(vec![1u8, 9], 1..=2),
        chains in prop::sample::subsequence(vec![2u8, 3, 10], 0..=3),
        statics in prop::sample::subsequence(vec![4u8, 11, 12], 1..=3),
        ordering in prop::sample::select(vec![5u8, 13]),
        governance in prop::sample::select(vec![6u8, 14]),
        peer_alg in prop::sample::select(vec![5u8, 13]),
        envs in prop::collection::vec(arb_envelope(), 1..6),
        data in bytes(600),
        t in any::<u64>(),
    ) {
        let rows = |v: &[u8]| v.iter().filter_map(|b| AlgId::from_u8(*b)).collect::<Vec<_>>();
        let params = DomainParams {
            version: 2,
            domain_label: "v2".into(),
            ordering_alg: AlgId::from_u8(ordering).unwrap(),
            ordering_pk: vec![1],
            governance_alg: AlgId::from_u8(governance).unwrap(),
            governance: vec![vec![7], vec![8]],
            threshold: 1,
            seal_alg: AlgId::HybridSealP384,
            seal_classical_pk: vec![4; 49],
            seal_kem_pk: vec![5],
            root_algs: rows(&roots),
            chain_algs: rows(&chains),
            static_algs: rows(&statics),
            created_at: 0,
        };
        let mut st = genesis_state_params(DomainId([88; 32]), &params, &config());
        st.links.insert(
            PEER,
            LinkState {
                ordering_pk: vec![9; 8],
                ordering_alg: AlgId::from_u8(peer_alg).unwrap(),
                inbound: Inbound::Any,
                active: true,
                used_nonces: Default::default(),
            },
        );
        for env in envs {
            let aimed = retarget(env, st.domain);
            let _ = apply(&mut st, t, &aimed);
        }
        if let Ok(env) = from_bytes::<Envelope>(&data, max_bytes()) {
            let _ = apply(&mut st, t, &env);
        }
        let _ = from_bytes::<Genesis2>(&data, max_bytes());
        let _ = from_bytes::<DomainLink2>(&data, max_bytes());
    }

    #[test]
    fn apply_returns_for_arbitrary_bytes(data in bytes(600), t in any::<u64>()) {
        let mut st = fixtures().0.base.clone();
        if let Ok(env) = from_bytes::<Envelope>(&data, max_bytes()) {
            let _ = apply(&mut st, t, &env);
        }
    }

    #[test]
    fn apply_returns_for_arbitrary_well_formed_envelopes(env in arb_envelope(), t in any::<u64>()) {
        let mut st = fixtures().0.base.clone();
        let _ = apply(&mut st, t, &env);
    }

    #[test]
    fn apply_returns_for_mutated_valid_envelopes(env in arb_mutated(), t in 0u64..2_000_000) {
        let mut st = fixtures().0.base.clone();
        let _ = apply(&mut st, t, &env);
    }

    #[test]
    fn rejection_changes_only_lane_use_state(
        envs in prop::collection::vec(arb_any_envelope(), 1..8),
        t in 0u64..2_000_000,
    ) {
        let mut st = fixtures().0.base.clone();
        for env in envs {
            let before = st.clone();
            let out = apply(&mut st, t, &env);
            if out != Outcome::Accepted {
                prop_assert_eq!(&st.parties, &before.parties);
                prop_assert_eq!(&st.contracts, &before.contracts);
                prop_assert_eq!(&st.domain, &before.domain);
                prop_assert_eq!(&st.retirement, &before.retirement);
                prop_assert_eq!(&st.links, &before.links);
                prop_assert_eq!(&st.outbound, &before.outbound);
                prop_assert_eq!(&st.inbound, &before.inbound);
                prop_assert_eq!(st.lanes.len(), before.lanes.len());
                for (id, lane) in &st.lanes {
                    let old = &before.lanes[id];
                    prop_assert_eq!(&lane.delegation, &old.delegation);
                }
            }
        }
    }

    #[test]
    fn two_replicas_agree_on_every_outcome_and_digest(
        envs in prop::collection::vec(arb_any_envelope(), 1..10),
        t0 in 0u64..1_000_000,
    ) {
        let mut a = fixtures().0.base.clone();
        let mut b = fixtures().1.base.clone();
        prop_assert_eq!(&a, &b);
        for (i, env) in envs.iter().enumerate() {
            let t = t0 + i as u64;
            prop_assert_eq!(apply(&mut a, t, env), apply(&mut b, t, env));
            prop_assert_eq!(state_digest(&a), state_digest(&b));
            prop_assert_eq!(&a.lanes, &b.lanes);
        }
    }

    #[test]
    fn verify_and_replay_returns_for_arbitrary_batches(
        envs in prop::collection::vec(arb_any_envelope(), 0..5),
        outcomes in prop::collection::vec(any::<u8>(), 5),
        times in prop::collection::vec(any::<u64>(), 5),
        count_delta in 0u32..3,
        prev_height in any::<u64>(),
        use_prev in any::<bool>(),
        real_root in any::<bool>(),
        sign in any::<bool>(),
        raw_sig in bytes(40),
        domain_ok in any::<bool>(),
    ) {
        let attestor = MlDsa65Attestor::from_seed(&[9; 32]);
        let entries: Vec<Entry> = envs
            .into_iter()
            .enumerate()
            .map(|(i, envelope)| Entry { record_time: times[i], envelope, outcome: outcomes[i] })
            .collect();
        let st0 = &fixtures().0.base;
        let leaves: Vec<[u8; 32]> = entries.iter().map(leaf_hash).collect();
        let prev = BatchHeader {
            domain: st0.domain,
            height: prev_height,
            prev_hash: [0; 32],
            first_time: 0,
            last_time: times[4] % 1000,
            entry_root: [0; 32],
            state_digest: [0; 32],
            count: 1,
        };
        let header = BatchHeader {
            domain: if domain_ok { st0.domain } else { DomainId([0; 32]) },
            height: if use_prev { prev_height.saturating_add(1) } else { 1 },
            prev_hash: if use_prev { batch_hash(&prev) } else { [0; 32] },
            first_time: entries.first().map_or(0, |e| e.record_time),
            last_time: entries.last().map_or(0, |e| e.record_time),
            entry_root: if real_root { merkle_root(&leaves).unwrap_or([0; 32]) } else { [5; 32] },
            state_digest: [0; 32],
            count: (entries.len() as u32).saturating_add(count_delta),
        };
        let attestation = if sign { attestor.attest(&batch_hash(&header)) } else { raw_sig };
        let batch = Batch { header, entries, attestation };
        let mut st = st0.clone();
        let _ = verify_and_replay(&mut st, use_prev.then_some(&prev), &batch, &attestor.public_key());
    }
}

#[test]
fn fixture_valid_envelopes_are_accepted_in_order() {
    let f = &fixtures().0;
    let mut st = f.base.clone();
    for (i, env) in f.valid.iter().enumerate() {
        assert_eq!(apply(&mut st, 10 + i as u64, env), Outcome::Accepted, "{i}");
    }
    let _: &dyn RootScheme = root_scheme(AlgId::MlDsa65).unwrap();
}

/// PROTO 10, last line, written from the definition and nothing else:
/// `H("hw/state/v1", canonical list of active contracts ordered by id)`.
fn naive_state_digest(state: &State) -> [u8; 32] {
    let mut contracts: Vec<hw_types::contract::Contract> =
        state.contracts.values().cloned().collect();
    contracts.sort_by_key(|c| c.id);
    hw_crypto::hash::h(hw_types::tags::STATE, &to_bytes(&contracts))
}

/// One party with a P-256 `Chain` lane, registered and delegated once.
fn iou_fixture() -> &'static (State, ChainSigner) {
    static F: OnceLock<(State, ChainSigner)> = OnceLock::new();
    F.get_or_init(|| {
        let mut st = genesis_state(&genesis(), &config());
        let scheme = root_scheme(AlgId::MlDsa65).unwrap();
        let keys = scheme.keygen(&vec![9; scheme.seed_len()]).unwrap();
        let party = party_of(scheme, &keys);
        assert_eq!(
            apply(
                &mut st,
                1,
                &Envelope::PartyRegistration(new_registration(scheme, &keys, "digest"))
            ),
            Outcome::Accepted
        );
        let seed = [3u8; 32];
        let d = new_delegation(
            scheme,
            &keys,
            DelegationParams {
                party,
                domain: st.domain,
                kind: DelegationKind::Chain {
                    alg: AlgId::P256.to_u8(),
                    c1: first_commitment(AlgId::P256, &seed),
                },
                scope: Scope {
                    templates: vec![],
                    max_amount: None,
                },
                not_before: 0,
                not_after: u64::MAX,
                max_uses: u64::MAX,
                supersedes: None,
                nonce: [1; 16],
            },
        );
        let lane = id_of(&d);
        assert_eq!(
            apply(&mut st, 2, &Envelope::Delegation(d)),
            Outcome::Accepted
        );
        (st, ChainSigner::new(AlgId::P256, seed, party, lane))
    })
}

#[derive(Clone, Debug)]
enum IouOp {
    Create(u64),
    /// Redeem the n-th active contract (taken modulo the number there are).
    Redeem(usize),
    /// Transfer the n-th active contract to the same party, which archives it and creates
    /// another with a new id.
    Transfer(usize),
    /// Redeem a contract that does not exist: refused, and the store is unchanged.
    RedeemMissing(u8),
}

fn iou_op() -> impl Strategy<Value = IouOp> {
    prop_oneof![
        4 => (1u64..1000).prop_map(IouOp::Create),
        2 => any::<usize>().prop_map(IouOp::Redeem),
        2 => any::<usize>().prop_map(IouOp::Transfer),
        1 => any::<u8>().prop_map(IouOp::RedeemMissing),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// The digest the ledger reports is the one PROTO 10 defines, after every create,
    /// transfer and redemption, whatever the state keeps beside its contracts.
    #[test]
    fn state_digest_equals_a_naive_recomputation(ops in prop::collection::vec(iou_op(), 1..16)) {
        let (base, signer) = iou_fixture();
        let mut st = base.clone();
        let mut signer = signer.clone();
        let party = signer.party;
        prop_assert_eq!(state_digest(&st), naive_state_digest(&st));
        let mut t = 10u64;
        for (n, op) in ops.iter().enumerate() {
            let active: Vec<ContractId> = st.contracts.keys().copied().collect();
            let command = match op {
                IouOp::Create(amount) => Command::Create {
                    template: "Iou".into(),
                    args: hw_contracts::iou::IouArgs { issuer: party, owner: party, amount: *amount }
                        .to_bytes(),
                },
                IouOp::Redeem(i) if !active.is_empty() => Command::Exercise {
                    contract_id: active[i % active.len()],
                    choice: "Redeem".into(),
                    args: vec![],
                },
                IouOp::Transfer(i) if !active.is_empty() => Command::Exercise {
                    contract_id: active[i % active.len()],
                    choice: "Transfer".into(),
                    args: hw_contracts::iou::TransferArgs { new_owner: party }.to_bytes(),
                },
                IouOp::RedeemMissing(b) => Command::Exercise {
                    contract_id: ContractId([*b; 32]),
                    choice: "Redeem".into(),
                    args: vec![],
                },
                _ => continue,
            };
            let mut sid = [0u8; 16];
            sid[..8].copy_from_slice(&(n as u64).to_be_bytes());
            let sid = SubmissionId(sid);
            let auth = signer.authorize(&st.domain, &sid, u64::MAX, &command);
            let env = Envelope::Submission(new_submission(st.domain, sid, u64::MAX, command, vec![auth]));
            let before = st.contracts.clone();
            let outcome = apply(&mut st, t, &env);
            t += 1;
            if !outcome.is_accepted() {
                // A refused command leaves the store as it was.
                prop_assert_eq!(&st.contracts, &before);
            }
            prop_assert_eq!(state_digest(&st), naive_state_digest(&st));
        }
    }
}
