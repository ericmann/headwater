// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::root_scheme;
use hw_crypto::traits::KeyPair;
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_registration,
    new_submission, party_of,
};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply};
use hw_types::alg::AlgId;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Scope, Submission};
use hw_types::reject::{Outcome, Reject};

struct Limits {
    not_before: u64,
    not_after: u64,
    max_uses: u64,
    templates: Vec<String>,
}

fn limits() -> Limits {
    Limits {
        not_before: 100,
        not_after: 200,
        max_uses: 100,
        templates: vec![],
    }
}

struct Env {
    st: State,
    party: PartyId,
    signer: ChainSigner,
}

fn setup(lim: Limits) -> Env {
    let g = Genesis {
        domain_label: "test".into(),
        ordering_alg: 5,
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    };
    let mut st = genesis_state(&g, &Config::default());
    let scheme = root_scheme(AlgId::MlDsa65).unwrap();
    let keys: KeyPair = scheme.keygen(&vec![1; scheme.seed_len()]).unwrap();
    let reg = new_registration(scheme, &keys, "p");
    assert_eq!(
        apply(&mut st, 1, &Envelope::PartyRegistration(reg)),
        Outcome::Accepted
    );
    let party = party_of(scheme, &keys);
    let alg = AlgId::Ed25519;
    let d = new_delegation(
        scheme,
        &keys,
        DelegationParams {
            party,
            domain: st.domain,
            kind: DelegationKind::Chain {
                alg: alg.to_u8(),
                c1: first_commitment(alg, &[3; 32]),
            },
            scope: Scope {
                templates: lim.templates,
                max_amount: None,
            },
            not_before: lim.not_before,
            not_after: lim.not_after,
            max_uses: lim.max_uses,
            supersedes: None,
            nonce: [1; 16],
        },
    );
    let id = id_of(&d);
    assert_eq!(
        apply(&mut st, 2, &Envelope::Delegation(d)),
        Outcome::Accepted
    );
    let signer = ChainSigner::new(alg, [3; 32], party, id);
    Env { st, party, signer }
}

fn command(party: PartyId, template: &str) -> Command {
    let mut args = Vec::new();
    args.extend_from_slice(&party.0);
    args.extend_from_slice(&party.0);
    args.extend_from_slice(&5u64.to_be_bytes());
    Command::Create {
        template: template.into(),
        args,
    }
}

fn submit(e: &mut Env, t: u64, max_seq: u64, template: &str) -> Outcome {
    let n = (e.signer.next_index & 0xff) as u8;
    let sid = SubmissionId([n; 16]);
    let cmd = command(e.party, template);
    let a = e.signer.authorize(&e.st.domain, &sid, max_seq, &cmd);
    let s: Submission = new_submission(e.st.domain, sid, max_seq, cmd, vec![a]);
    apply(&mut e.st, t, &Envelope::Submission(s))
}

fn assert_link_consumed(e: &Env, uses: u64) {
    let l = &e.st.lanes[&e.signer.delegation_id].state;
    assert_eq!(l.uses, uses);
    assert_ne!(l.open_commit, first_commitment(AlgId::Ed25519, &[3; 32]));
}

#[test]
fn rule_6_1_08_max_sequencing_time() {
    let mut e = setup(limits());
    assert_eq!(
        submit(&mut e, 150, 149, "Iou"),
        Outcome::Rejected(Reject::MaxSequencingTime)
    );
    assert_eq!(submit(&mut e, 150, 150, "Iou"), Outcome::Accepted);
}

#[test]
fn rule_6_1_09_not_yet_valid() {
    let mut e = setup(limits());
    assert_eq!(
        submit(&mut e, 99, 500, "Iou"),
        Outcome::Rejected(Reject::NotYetValid)
    );
}

#[test]
fn rule_6_1_09_expired() {
    let mut e = setup(limits());
    assert_eq!(
        submit(&mut e, 201, 500, "Iou"),
        Outcome::Rejected(Reject::Expired)
    );
}

#[test]
fn rule_6_1_09_bounds_are_inclusive() {
    let mut e = setup(limits());
    assert_eq!(submit(&mut e, 100, 500, "Iou"), Outcome::Accepted);
    assert_eq!(submit(&mut e, 200, 500, "Iou"), Outcome::Accepted);
}

#[test]
fn rule_6_1_10_max_uses() {
    let mut e = setup(Limits {
        max_uses: 2,
        ..limits()
    });
    assert_eq!(submit(&mut e, 150, 500, "Iou"), Outcome::Accepted);
    assert_eq!(submit(&mut e, 150, 500, "Iou"), Outcome::Accepted);
    assert_eq!(
        submit(&mut e, 150, 500, "Iou"),
        Outcome::Rejected(Reject::MaxUses)
    );
}

#[test]
fn rule_6_1_12_template_out_of_scope() {
    let mut e = setup(Limits {
        templates: vec!["Other".into()],
        ..limits()
    });
    assert_eq!(
        submit(&mut e, 150, 500, "Iou"),
        Outcome::Rejected(Reject::OutOfScope)
    );
}

#[test]
fn rule_6_1_12_empty_scope_allows_every_template() {
    let mut e = setup(limits());
    assert_eq!(submit(&mut e, 150, 500, "Iou"), Outcome::Accepted);
    // An unknown template is not a scope question: interpretation reports it.
    assert_eq!(
        submit(&mut e, 150, 500, "Nonesuch"),
        Outcome::Rejected(Reject::UnknownTemplate)
    );
}

#[test]
fn window_failure_keeps_link_consumed() {
    let mut e = setup(limits());
    assert_eq!(
        submit(&mut e, 150, 100, "Iou"),
        Outcome::Rejected(Reject::MaxSequencingTime)
    );
    assert_link_consumed(&e, 1);

    let mut e = setup(limits());
    assert_eq!(
        submit(&mut e, 50, 500, "Iou"),
        Outcome::Rejected(Reject::NotYetValid)
    );
    assert_link_consumed(&e, 1);

    let mut e = setup(Limits {
        max_uses: 1,
        ..limits()
    });
    assert_eq!(submit(&mut e, 150, 500, "Iou"), Outcome::Accepted);
    assert_eq!(
        submit(&mut e, 150, 500, "Iou"),
        Outcome::Rejected(Reject::MaxUses)
    );
    assert_link_consumed(&e, 2);

    let mut e = setup(Limits {
        templates: vec!["Other".into()],
        ..limits()
    });
    assert_eq!(
        submit(&mut e, 150, 500, "Iou"),
        Outcome::Rejected(Reject::OutOfScope)
    );
    assert_link_consumed(&e, 1);
}

#[test]
fn nothing_the_submitter_claims_about_time_is_consulted() {
    let mut e = setup(limits());
    let sid = SubmissionId([9; 16]);
    let cmd = command(e.party, "Iou");
    let far = u64::MAX;
    let c_next = first_commitment(AlgId::Ed25519, &[3; 32]);
    let a = e
        .signer
        .authorize_at(77, c_next, &e.st.domain, &sid, far, &cmd);
    let s = new_submission(e.st.domain, sid, far, cmd, vec![a]);
    // The index is not consulted, the far-future bound does not rescue an expired lane.
    let out = apply(&mut e.st, 300, &Envelope::Submission(s));
    assert_ne!(out, Outcome::Accepted);
    assert_ne!(out, Outcome::Rejected(Reject::MaxSequencingTime));
}

#[test]
fn link_failures_are_reported_before_window_failures() {
    let mut e = setup(limits());
    let sid = SubmissionId([9; 16]);
    let cmd = command(e.party, "Iou");
    let mut a = e.signer.authorize(&e.st.domain, &sid, 10, &cmd);
    a.sig[0] ^= 1;
    let s = new_submission(e.st.domain, sid, 10, cmd, vec![a]);
    // Both the time window and the signature are wrong; the link failure wins.
    assert_eq!(
        apply(&mut e.st, 150, &Envelope::Submission(s)),
        Outcome::Rejected(Reject::BadSignature)
    );
}
