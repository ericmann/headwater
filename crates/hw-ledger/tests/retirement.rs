// SPDX-License-Identifier: Apache-2.0

//! Per-algorithm retirement (PROTO 9): the conditions on a record, what retirement does to
//! rule 11 and to new delegations, and the definition of "quantum day effective".

mod common;

use common::{Net, START, V2Domain, cnsa_params, v2_domain};
use hw_contracts::iou::IouArgs;
use hw_crypto::registry::root_scheme;
use hw_crypto::traits::{KeyPair, RootScheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, approve_quantum_day, first_commitment, id_of, new_delegation,
    new_quantum_day, new_registration, new_submission, party_of,
};
use hw_ledger::quantum_day::{quantum_day_effective, quantum_day_time, retired_at};
use hw_ledger::state_digest;
use hw_types::alg::AlgId;
use hw_types::ids::{PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, QuantumDay, Scope};
use hw_types::reject::{Outcome, Reject};

const MS: u64 = 1000;

/// A version-2 domain that accepts `p256` and `p384` on `Chain` lanes.
fn domain() -> V2Domain {
    let mut params = cnsa_params();
    params.chain_algs = vec![AlgId::P256, AlgId::P384];
    v2_domain(&params)
}

fn notice(d: &V2Domain) -> u64 {
    d.state.rules.min_notice_ms * MS
}

fn ids(algs: &[AlgId]) -> Vec<u8> {
    algs.iter().map(|a| a.to_u8()).collect()
}

fn record(d: &V2Domain, members: &[u32], eff: u64, affected: Vec<u8>, nonce: u8) -> QuantumDay {
    let approvals = members
        .iter()
        .map(|m| {
            approve_quantum_day(
                *m,
                &d.governance[*m as usize],
                d.state.domain,
                eff,
                affected.clone(),
                [nonce; 16],
            )
        })
        .collect();
    new_quantum_day(d.state.domain, eff, affected, [nonce; 16], approvals)
}

/// Order a record signed by two members and report the outcome.
fn schedule(d: &mut V2Domain, eff: u64, algs: &[AlgId], nonce: u8) -> Outcome {
    let q = record(d, &[0, 1], eff, ids(algs), nonce);
    d.order(Envelope::QuantumDay(q)).0
}

fn rejected(r: Reject) -> Outcome {
    Outcome::Rejected(r)
}

struct Holder {
    keys: KeyPair,
    id: PartyId,
    scheme: &'static dyn RootScheme,
}

fn holder(d: &mut V2Domain) -> Holder {
    let scheme = root_scheme(AlgId::MlDsa87).unwrap();
    let keys = scheme.keygen(&vec![9; scheme.seed_len()]).unwrap();
    let id = party_of(scheme, &keys);
    let reg = new_registration(scheme, &keys, "h");
    assert_eq!(
        d.order(Envelope::PartyRegistration(reg)).0,
        Outcome::Accepted
    );
    Holder { keys, id, scheme }
}

fn delegation_for(
    d: &V2Domain,
    h: &Holder,
    alg: AlgId,
    seed: &[u8; 32],
    nonce: u8,
) -> hw_types::records::Delegation {
    new_delegation(
        h.scheme,
        &h.keys,
        DelegationParams {
            party: h.id,
            domain: d.state.domain,
            kind: DelegationKind::Chain {
                alg: alg.to_u8(),
                c1: first_commitment(alg, seed),
            },
            scope: Scope {
                templates: Vec::new(),
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: u64::MAX,
            supersedes: None,
            nonce: [nonce; 16],
        },
    )
}

/// A `Chain` lane of `alg` for the holder, made while `alg` is in service.
fn lane(d: &mut V2Domain, h: &Holder, alg: AlgId, seed: u8) -> ChainSigner {
    let seed = [seed; 32];
    let del = delegation_for(d, h, alg, &seed, seed[0]);
    let id = id_of(&del);
    assert_eq!(d.order(Envelope::Delegation(del)).0, Outcome::Accepted);
    ChainSigner::new(alg, seed, h.id, id)
}

fn create_iou(d: &mut V2Domain, h: &Holder, signer: &mut ChainSigner, n: u8) -> Outcome {
    let command = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: h.id,
            owner: h.id,
            amount: 1,
        }
        .to_bytes(),
    };
    let sid = SubmissionId([n; 16]);
    let auth = signer.authorize(&d.state.domain, &sid, u64::MAX, &command);
    let s = new_submission(d.state.domain, sid, u64::MAX, command, vec![auth]);
    d.order(Envelope::Submission(s)).0
}

/// Retire `algs` at `eff` and move the domain's clock to it.
fn retire(d: &mut V2Domain, algs: &[AlgId], nonce: u8) -> u64 {
    let eff = d.now + notice(d) + 10;
    assert_eq!(schedule(d, eff, algs, nonce), Outcome::Accepted);
    d.now = eff;
    eff
}

#[test]
fn rule_9_record_below_threshold_is_e_governance() {
    let mut d = domain();
    let eff = d.now + notice(&d) + 10;
    let q = record(&d, &[0], eff, ids(&[AlgId::P256]), 1);
    assert_eq!(
        d.order(Envelope::QuantumDay(q)).0,
        rejected(Reject::Governance)
    );
    assert!(d.state.retirement.is_empty());
}

#[test]
fn rule_9_empty_affected_is_e_bad_args() {
    let mut d = domain();
    let eff = d.now + notice(&d) + 10;
    assert_eq!(schedule(&mut d, eff, &[], 1), rejected(Reject::BadArgs));
}

#[test]
fn rule_9_duplicate_in_affected_is_e_bad_args() {
    let mut d = domain();
    let eff = d.now + notice(&d) + 10;
    assert_eq!(
        schedule(&mut d, eff, &[AlgId::P256, AlgId::P256], 1),
        rejected(Reject::BadArgs)
    );
}

#[test]
fn rule_9_affected_naming_an_unaccepted_alg_is_e_bad_args() {
    let mut d = domain();
    let eff = d.now + notice(&d) + 10;
    // ed25519 is classical but this domain does not accept it; 200 is no row at all.
    assert_eq!(
        schedule(&mut d, eff, &[AlgId::Ed25519], 1),
        rejected(Reject::BadArgs)
    );
    let q = record(&d, &[0, 1], eff, vec![200], 2);
    assert_eq!(
        d.order(Envelope::QuantumDay(q)).0,
        rejected(Reject::BadArgs)
    );
}

#[test]
fn rule_9_affected_naming_a_non_classical_alg_is_e_bad_args() {
    let mut d = domain();
    let eff = d.now + notice(&d) + 10;
    for alg in [AlgId::MlDsa87, AlgId::StaticMlDsa87, AlgId::OrderingMlDsa87] {
        assert_eq!(
            schedule(&mut d, eff, &[alg], 1),
            rejected(Reject::BadArgs),
            "{alg}"
        );
    }
}

#[test]
fn rule_9_short_notice_is_e_governance() {
    let mut d = domain();
    let eff = d.now + notice(&d) - 1;
    assert_eq!(
        schedule(&mut d, eff, &[AlgId::P256], 1),
        rejected(Reject::Governance)
    );
    let eff = d.now + notice(&d) + 1;
    assert_eq!(schedule(&mut d, eff, &[AlgId::P256], 2), Outcome::Accepted);
}

#[test]
fn rule_9_already_retired_is_e_duplicate() {
    let mut d = domain();
    let eff = retire(&mut d, &[AlgId::P256], 1);
    let later = eff + notice(&d) + 10;
    assert_eq!(
        schedule(&mut d, later, &[AlgId::P256], 2),
        rejected(Reject::Duplicate)
    );
    assert_eq!(d.state.retirement.get(&AlgId::P256), Some(&eff));
}

#[test]
fn rule_9_one_retired_alg_rejects_the_whole_record_and_changes_nothing() {
    let mut d = domain();
    retire(&mut d, &[AlgId::P256], 1);
    let before = d.state.retirement.clone();
    let eff = d.now + notice(&d) + 10;
    assert_eq!(
        schedule(&mut d, eff, &[AlgId::P384, AlgId::P256], 2),
        rejected(Reject::Duplicate)
    );
    assert_eq!(d.state.retirement, before);
    assert!(!d.state.retirement.contains_key(&AlgId::P384));
}

#[test]
fn rule_9_pending_time_moves_later() {
    let mut d = domain();
    let first = d.now + notice(&d) + 100;
    assert_eq!(
        schedule(&mut d, first, &[AlgId::P256], 1),
        Outcome::Accepted
    );
    let later = first + 5_000;
    assert_eq!(
        schedule(&mut d, later, &[AlgId::P256], 2),
        Outcome::Accepted
    );
    assert_eq!(d.state.retirement.get(&AlgId::P256), Some(&later));
    assert!(!retired_at(&d.state, AlgId::P256, later - 1));
}

#[test]
fn rule_9_pending_time_moves_earlier() {
    let mut d = domain();
    let first = d.now + notice(&d) + 5_000;
    assert_eq!(
        schedule(&mut d, first, &[AlgId::P256], 1),
        Outcome::Accepted
    );
    let earlier = d.now + notice(&d) + 100;
    assert_eq!(
        schedule(&mut d, earlier, &[AlgId::P256], 2),
        Outcome::Accepted
    );
    assert_eq!(d.state.retirement.get(&AlgId::P256), Some(&earlier));
}

#[test]
fn rule_9_sunset_retires_only_the_named_alg() {
    let mut d = domain();
    let eff = retire(&mut d, &[AlgId::P256], 1);
    assert!(retired_at(&d.state, AlgId::P256, eff));
    assert!(!retired_at(&d.state, AlgId::P384, u64::MAX));
    assert_eq!(d.state.retirement.len(), 1);
}

#[test]
fn rule_6_1_11_retired_lane_is_e_quantum_day() {
    let mut d = domain();
    let h = holder(&mut d);
    let mut p256 = lane(&mut d, &h, AlgId::P256, 1);
    retire(&mut d, &[AlgId::P256], 1);
    assert_eq!(
        create_iou(&mut d, &h, &mut p256, 1),
        rejected(Reject::QuantumDay)
    );
}

#[test]
fn rule_6_1_11_surviving_lane_is_accepted() {
    let mut d = domain();
    let h = holder(&mut d);
    let mut p384 = lane(&mut d, &h, AlgId::P384, 2);
    retire(&mut d, &[AlgId::P256], 1);
    assert_eq!(create_iou(&mut d, &h, &mut p384, 1), Outcome::Accepted);
}

#[test]
fn rule_4_2_retired_chain_alg_delegation_is_e_quantum_day() {
    let mut d = domain();
    let h = holder(&mut d);
    retire(&mut d, &[AlgId::P256], 1);
    let seed = [3; 32];
    let del = delegation_for(&d, &h, AlgId::P256, &seed, 3);
    assert_eq!(
        d.order(Envelope::Delegation(del)).0,
        rejected(Reject::QuantumDay)
    );
    let del = delegation_for(&d, &h, AlgId::P384, &seed, 4);
    assert_eq!(d.order(Envelope::Delegation(del)).0, Outcome::Accepted);
}

#[test]
fn quantum_day_not_effective_while_a_classical_alg_is_in_service() {
    let mut d = domain();
    let eff = retire(&mut d, &[AlgId::P256], 1);
    assert!(!quantum_day_effective(&d.state, eff));
    assert!(!quantum_day_effective(&d.state, u64::MAX));
    assert_eq!(quantum_day_time(&d.state), None);
}

#[test]
fn quantum_day_effective_when_every_accepted_classical_alg_is_retired() {
    let mut d = domain();
    let first = retire(&mut d, &[AlgId::P256], 1);
    let second = d.now + notice(&d) + 10;
    assert_eq!(
        schedule(&mut d, second, &[AlgId::P384], 2),
        Outcome::Accepted
    );
    assert!(!quantum_day_effective(&d.state, second - 1));
    assert!(quantum_day_effective(&d.state, second));
    assert_ne!(first, second);
}

#[test]
fn quantum_day_effective_from_genesis_with_empty_chain_algs() {
    let mut params = cnsa_params();
    params.chain_algs = vec![];
    let d = v2_domain(&params);
    assert!(quantum_day_effective(&d.state, 0));
    assert!(quantum_day_effective(&d.state, START));
}

#[test]
fn any_record_on_empty_chain_algs_is_e_bad_args() {
    let mut params = cnsa_params();
    params.chain_algs = vec![];
    let mut d = v2_domain(&params);
    let eff = d.now + notice(&d) + 10;
    for alg in [AlgId::P256, AlgId::P384, AlgId::Ed25519] {
        assert_eq!(schedule(&mut d, eff, &[alg], 1), rejected(Reject::BadArgs));
    }
    assert_eq!(schedule(&mut d, eff, &[], 2), rejected(Reject::BadArgs));
}

#[test]
fn v1_record_naming_one_alg_is_e_malformed() {
    let mut net = Net::new(1);
    for affected in [
        vec![AlgId::P256.to_u8()],
        vec![AlgId::Ed25519.to_u8()],
        vec![AlgId::P256.to_u8(), AlgId::P384.to_u8()],
        vec![],
    ] {
        let eff = START + 10 * net.domains[0].state.rules.min_notice_ms * MS;
        let q = new_quantum_day(net.id(0), eff, affected, [1; 16], Vec::new());
        let (outcome, _) = net.apply(0, Envelope::QuantumDay(q));
        assert_eq!(outcome, rejected(Reject::Malformed));
    }
    assert!(net.domains[0].state.retirement.is_empty());
}

#[test]
fn v1_record_naming_both_behaves_as_0_3() {
    let mut net = Net::new(1);
    net.quantum_day(0);
    let state = &net.domains[0].state;
    let at = *state.retirement.get(&AlgId::P256).unwrap();
    assert_eq!(state.retirement.get(&AlgId::Ed25519), Some(&at));
    assert_eq!(state.retirement.len(), 2);
    assert!(quantum_day_effective(state, at));
    assert!(!quantum_day_effective(state, at - 1));
    assert_eq!(quantum_day_time(state), Some(at));
}

#[test]
fn state_digest_unchanged_across_a_retirement() {
    let mut d = domain();
    let before = state_digest(&d.state);
    let eff = d.now + notice(&d) + 10;
    assert_eq!(schedule(&mut d, eff, &[AlgId::P256], 1), Outcome::Accepted);
    assert!(!d.state.retirement.is_empty());
    assert_eq!(state_digest(&d.state), before);
}
