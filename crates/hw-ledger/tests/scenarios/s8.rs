// SPDX-License-Identifier: Apache-2.0

use crate::harness::{Harness, Sealed};
use crate::transcript::Transcript;
use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_crypto::traits::KeyPair;
use hw_ledger::build::{
    ChainSigner, DelegationParams, StaticSigner, approve_quantum_day, first_commitment, id_of,
    new_delegation, new_quantum_day, new_registration, new_submission, party_of,
};
use hw_ledger::state_digest;
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, QuantumDay, Scope};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

pub struct Actor {
    pub name: &'static str,
    pub id: PartyId,
    pub keys: KeyPair,
    pub signer: ChainSigner,
}

pub const AFFECTED: [u8; 2] = [2, 3];

/// Put three governance members (threshold 2) into the ordering state and every replica.
pub fn install_governance(h: &mut Harness) -> Vec<KeyPair> {
    let scheme = root_scheme(AlgId::MlDsa65).expect("ml-dsa-65");
    let keys: Vec<KeyPair> = (0..3u8)
        .map(|i| {
            scheme
                .keygen(&vec![200 + i; scheme.seed_len()])
                .expect("governance key")
        })
        .collect();
    let pks: Vec<Vec<u8>> = keys.iter().map(|k| k.pk.clone()).collect();
    for st in std::iter::once(&mut h.ordering).chain(h.replicas.iter_mut()) {
        st.governance = pks.clone();
        st.rules.governance_threshold = 2;
    }
    keys
}

/// A `QuantumDay` signed by the listed members.
pub fn quantum_day(
    h: &Harness,
    gov: &[KeyPair],
    members: &[u32],
    effective: u64,
    nonce: u8,
) -> QuantumDay {
    let approvals = members
        .iter()
        .map(|m| {
            approve_quantum_day(
                *m,
                &gov[*m as usize],
                h.ordering.domain,
                effective,
                AFFECTED.to_vec(),
                [nonce; 16],
            )
        })
        .collect();
    new_quantum_day(
        h.ordering.domain,
        effective,
        AFFECTED.to_vec(),
        [nonce; 16],
        approvals,
    )
}

pub fn notice_micros(h: &Harness) -> u64 {
    h.ordering.rules.min_notice_ms * 1000
}

pub fn actor(h: &mut Harness, tx: &Transcript, name: &'static str, seed: u8) -> Actor {
    let scheme = root_scheme(AlgId::MlDsa65).expect("ml-dsa-65");
    let keys = scheme
        .keygen(&vec![seed; scheme.seed_len()])
        .expect("keypair");
    let id = party_of(scheme, &keys);
    let s = h.run_one(Envelope::PartyRegistration(new_registration(
        scheme, &keys, name,
    )));
    assert_eq!(s.outcome, Outcome::Accepted);
    let lane_seed = [seed.wrapping_add(100); 32];
    let d = chain_delegation(h, &keys, id, lane_seed, seed);
    let lane = id_of(&d);
    let s = h.run_one(Envelope::Delegation(d));
    assert_eq!(s.outcome, Outcome::Accepted);
    tx.measured("registered", name);
    Actor {
        name,
        id,
        keys,
        signer: ChainSigner::new(AlgId::P256, lane_seed, id, lane),
    }
}

pub fn chain_delegation(
    h: &Harness,
    keys: &KeyPair,
    id: PartyId,
    lane_seed: [u8; 32],
    nonce: u8,
) -> hw_types::records::Delegation {
    let scheme = root_scheme(AlgId::MlDsa65).expect("ml-dsa-65");
    new_delegation(
        scheme,
        keys,
        DelegationParams {
            party: id,
            domain: h.ordering.domain,
            kind: DelegationKind::Chain {
                alg: AlgId::P256.to_u8(),
                c1: first_commitment(AlgId::P256, &lane_seed),
            },
            scope: Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: 100,
            supersedes: None,
            nonce: [nonce; 16],
        },
    )
}

pub fn create_cmd(issuer: PartyId, owner: PartyId, amount: u64) -> Command {
    Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer,
            owner,
            amount,
        }
        .to_bytes(),
    }
}

pub fn transfer_cmd(id: ContractId, to: PartyId) -> Command {
    Command::Exercise {
        contract_id: id,
        choice: "Transfer".into(),
        args: TransferArgs { new_owner: to }.to_bytes(),
    }
}

/// A chain submission, built but not sent. Returns the envelope and its authorization size.
pub fn chain_envelope(
    h: &Harness,
    tag: u8,
    command: Command,
    who: &mut Actor,
) -> (Envelope, usize) {
    let sid = SubmissionId([tag; 16]);
    let max_seq = h.now + 10_000_000;
    let auth = who
        .signer
        .authorize(&h.ordering.domain, &sid, max_seq, &command);
    let size = to_bytes(&auth).len();
    let env = Envelope::Submission(new_submission(
        h.ordering.domain,
        sid,
        max_seq,
        command,
        vec![auth],
    ));
    (env, size)
}

pub fn chain_send(
    h: &mut Harness,
    tx: &Transcript,
    tag: u8,
    what: &str,
    command: Command,
    who: &mut Actor,
) -> Sealed {
    let (env, _) = chain_envelope(h, tag, command, who);
    tx.submit(
        h.now,
        &format!("{what} authorizing={} lane=chain", who.name),
    );
    let s = h.run_one(env);
    tx.outcome(s.record_time, s.outcome, s.batch);
    s
}

fn new_contract(h: &Harness, known: &BTreeSet<ContractId>) -> ContractId {
    *h.ordering
        .contracts
        .keys()
        .find(|k| !known.contains(k))
        .expect("a new contract")
}

#[test]
fn scenario_s8_quantum_day() {
    let tx = Transcript::new("S8");
    let mut h = Harness::new();
    let gov = install_governance(&mut h);
    let mut a = actor(&mut h, &tx, "A", 1);
    let mut b = actor(&mut h, &tx, "B", 2);
    let c = actor(&mut h, &tx, "C", 3);

    // A, B and C each hold an Iou issued by A.
    let mut known: BTreeSet<ContractId> = BTreeSet::new();
    let mut ids = Vec::new();
    let owners = [(a.name, a.id), (b.name, b.id), (c.name, c.id)];
    for (i, (owner_name, owner_id)) in owners.into_iter().enumerate() {
        let cmd = create_cmd(a.id, owner_id, 100);
        let s = chain_send(
            &mut h,
            &tx,
            10 + i as u8,
            &format!("Iou.Create issuer=A owner={} amount=100", owner_name),
            cmd,
            &mut a,
        );
        tx.expect(s.outcome == Outcome::Accepted, "an Iou is created");
        let id = new_contract(&h, &known);
        known.insert(id);
        ids.push(id);
    }
    let (a_iou, b_iou) = (ids[0], ids[1]);

    // One member alone.
    h.advance(1_000_000);
    let effective = h.now + notice_micros(&h) + 1_000_000;
    let alone = quantum_day(&h, &gov, &[1], effective, 1);
    tx.submit(h.now, "QuantumDay approvals=1");
    let s = h.run_one(Envelope::QuantumDay(alone));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::Governance),
        "one member alone is rejected with E_GOVERNANCE",
    );

    // Two members, notice plus one second ahead.
    let two = quantum_day(&h, &gov, &[0, 2], effective, 2);
    tx.submit(h.now, "QuantumDay approvals=2");
    let s = h.run_one(Envelope::QuantumDay(two));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Accepted,
        "two members schedule the quantum day",
    );
    tx.measured("effective_record_time", effective);

    // Chain transfers keep working until the effective time.
    let (env, chain_bytes) = chain_envelope(&h, 20, transfer_cmd(a_iou, c.id), &mut a);
    tx.submit(h.now, "Iou.Transfer new_owner=C authorizing=A lane=chain");
    let s = h.run_one(env);
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Accepted && s.record_time < effective,
        "a chain transfer before the effective time is accepted",
    );
    let d1 = state_digest(&h.replicas[0]);

    // After the effective time.
    h.advance(effective - h.now + 1_000_000);
    let (b_env, _) = chain_envelope(&h, 21, transfer_cmd(b_iou, c.id), &mut b);
    let new_chain = Envelope::Delegation(chain_delegation(&h, &a.keys, a.id, [77; 32], 77));
    tx.submit(h.now, "Iou.Transfer new_owner=C authorizing=B lane=chain");
    tx.submit(h.now, "Delegation kind=Chain party=A");
    h.submit(b_env);
    h.submit(new_chain);
    let out = h.seal();
    for s in &out {
        tx.outcome(s.record_time, s.outcome, s.batch);
    }
    let quantum = Outcome::Rejected(Reject::QuantumDay);
    tx.expect(
        out.len() == 2
            && out
                .iter()
                .all(|s| s.outcome == quantum && s.record_time >= effective),
        "a chain submission and a new Chain delegation are both E_QUANTUM_DAY",
    );
    let d2 = state_digest(&h.replicas[0]);
    tx.measured("state_digest_D1", hw_types::hexfmt::encode(&d1));
    tx.measured("state_digest_D2", hw_types::hexfmt::encode(&d2));
    tx.expect(d1 == d2, "the state digest is unchanged across the cutover");

    // B moves to a Static lane and spends the Iou it held before the cutover.
    let alg = AlgId::MlDsa44;
    let sc = lane_scheme(alg).expect("ml-dsa-44 lane");
    let mut cand = [55u8; 32];
    let keys = loop {
        if let Some(k) = sc.keypair_from_bytes(&cand) {
            break k;
        }
        cand[0] = cand[0].wrapping_add(1);
    };
    let scheme = root_scheme(AlgId::MlDsa65).expect("ml-dsa-65");
    let d = new_delegation(
        scheme,
        &b.keys,
        DelegationParams {
            party: b.id,
            domain: h.ordering.domain,
            kind: DelegationKind::Static {
                alg: alg.to_u8(),
                pk: keys.pk.clone(),
            },
            scope: Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: 100,
            supersedes: None,
            nonce: [55; 16],
        },
    );
    let signer = StaticSigner {
        alg,
        keys,
        party: b.id,
        delegation_id: id_of(&d),
    };
    tx.submit(h.now, "Delegation kind=Static party=B");
    let s = h.run_one(Envelope::Delegation(d));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Accepted,
        "B creates a Static lane after the cutover",
    );
    tx.expect(
        h.ordering.contracts.contains_key(&b_iou),
        "the Iou B held before the cutover is still there under the same id",
    );
    let sid = SubmissionId([30; 16]);
    let max_seq = h.now + 10_000_000;
    let cmd = transfer_cmd(b_iou, c.id);
    let auth = signer.authorize(&h.ordering.domain, &sid, max_seq, &cmd);
    let static_bytes = to_bytes(&auth).len();
    tx.submit(h.now, "Iou.Transfer new_owner=C authorizing=B lane=static");
    let s = h.run_one(Envelope::Submission(new_submission(
        h.ordering.domain,
        sid,
        max_seq,
        cmd,
        vec![auth],
    )));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Accepted,
        "B transfers the pre-cutover Iou on a Static lane",
    );
    tx.expect(
        !h.ordering.contracts.contains_key(&b_iou),
        "the exercised Iou is archived by the transfer",
    );
    tx.measured("authorization_bytes_chain_before", chain_bytes);
    tx.measured("authorization_bytes_static_after", static_bytes);
    tx.expect(
        h.digests().iter().all(|d| *d == state_digest(&h.ordering)),
        "all replicas agree with the ordering service",
    );
}
