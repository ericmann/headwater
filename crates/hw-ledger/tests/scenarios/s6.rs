// SPDX-License-Identifier: Apache-2.0

use crate::harness::{Harness, Sealed};
use crate::transcript::Transcript;
use hw_contracts::iou::{IouArgs, TransferArgs};
use hw_crypto::registry::root_scheme;
use hw_crypto::traits::KeyPair;
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_registration,
    new_submission, party_of,
};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Scope};
use hw_types::reject::{Outcome, Reject};
use std::collections::BTreeSet;

struct Actor {
    name: &'static str,
    id: PartyId,
    keys: KeyPair,
    signer: ChainSigner,
    c1: [u8; 32],
}

fn actor(h: &mut Harness, tx: &Transcript, name: &'static str, seed: u8) -> Actor {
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
    let alg = AlgId::P256;
    let c1 = first_commitment(alg, &lane_seed);
    let d = new_delegation(
        scheme,
        &keys,
        DelegationParams {
            party: id,
            domain: h.ordering.domain,
            kind: DelegationKind::Chain {
                alg: alg.to_u8(),
                c1,
            },
            scope: Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: 100,
            supersedes: None,
            nonce: [seed; 16],
        },
    );
    let lane = id_of(&d);
    let s = h.run_one(Envelope::Delegation(d));
    assert_eq!(s.outcome, Outcome::Accepted);
    tx.measured("registered", name);
    Actor {
        name,
        id,
        keys,
        signer: ChainSigner::new(alg, lane_seed, id, lane),
        c1,
    }
}

fn send(
    h: &mut Harness,
    tx: &Transcript,
    tag: u8,
    what: &str,
    command: Command,
    who: &mut Actor,
) -> Sealed {
    let sid = SubmissionId([tag; 16]);
    let max_seq = h.now + 10_000_000;
    let auth = who
        .signer
        .authorize(&h.ordering.domain, &sid, max_seq, &command);
    let env = Envelope::Submission(new_submission(
        h.ordering.domain,
        sid,
        max_seq,
        command,
        vec![auth],
    ));
    tx.submit(h.now, &format!("{what} authorizing={}", who.name));
    let s = h.run_one(env);
    tx.outcome(s.record_time, s.outcome, s.batch);
    s
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn scenario_s6_authority_follows_contract() {
    let tx = Transcript::new("S6");
    let mut h = Harness::new();
    let mut a = actor(&mut h, &tx, "A", 1);
    let mut b = actor(&mut h, &tx, "B", 2);
    let mut c = actor(&mut h, &tx, "C", 3);

    let iou = |issuer: &Actor, owner: &Actor, amount: u64| {
        IouArgs {
            issuer: issuer.id,
            owner: owner.id,
            amount,
        }
        .to_bytes()
    };
    let s = send(
        &mut h,
        &tx,
        1,
        "Iou.Create issuer=A owner=B amount=100",
        Command::Create {
            template: "Iou".into(),
            args: iou(&a, &b, 100),
        },
        &mut a,
    );
    tx.expect(
        s.outcome == Outcome::Accepted,
        "A creates Iou { A, B, 100 }",
    );
    let original: ContractId = *h.ordering.contracts.keys().next().expect("one contract");

    let transfer_to = |id: ContractId, to: &Actor| Command::Exercise {
        contract_id: id,
        choice: "Transfer".into(),
        args: TransferArgs { new_owner: to.id }.to_bytes(),
    };

    let s = send(
        &mut h,
        &tx,
        2,
        "Iou.Transfer new_owner=C",
        transfer_to(original, &c),
        &mut c,
    );
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::Authorization),
        "C cannot transfer an Iou it does not own",
    );

    let s = send(
        &mut h,
        &tx,
        3,
        "Iou.Create issuer=A owner=B amount=1000000",
        Command::Create {
            template: "Iou".into(),
            args: iou(&a, &b, 1_000_000),
        },
        &mut b,
    );
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::Authorization),
        "B cannot create an Iou with A as issuer",
    );

    let s = send(
        &mut h,
        &tx,
        4,
        "Iou.Transfer new_owner=C",
        transfer_to(original, &c),
        &mut b,
    );
    tx.expect(s.outcome == Outcome::Accepted, "B transfers the Iou to C");

    // The new Iou has signatory A although A signed nothing in that transaction.
    let new = h
        .ordering
        .contracts
        .values()
        .find(|k| k.id != original)
        .expect("the transferred Iou")
        .clone();
    tx.measured("authorizing_parties", b.name);
    let signatories: Vec<&str> = [&a, &b, &c]
        .iter()
        .filter(|x| new.signatories.contains(&x.id))
        .map(|x| x.name)
        .collect();
    tx.measured("new_contract_signatories", signatories.join(","));
    tx.expect(
        new.signatories == BTreeSet::from([a.id]),
        "the new Iou has signatory A",
    );
    tx.expect(
        !new.signatories.contains(&b.id),
        "A signed nothing in the transfer; B alone authorized it",
    );
    tx.expect(
        !h.ordering.contracts.contains_key(&original),
        "the original Iou is archived",
    );

    // No contract contains a key, a commitment or a delegation id.
    let mut secrets: Vec<(String, Vec<u8>)> = Vec::new();
    for x in [&a, &b, &c] {
        secrets.push((format!("root public key of {}", x.name), x.keys.pk.clone()));
        secrets.push((format!("first commitment of {}", x.name), x.c1.to_vec()));
        secrets.push((
            format!("delegation id of {}", x.name),
            x.signer.delegation_id.0.to_vec(),
        ));
    }
    for batch in &h.batches {
        for e in &batch.entries {
            if let Envelope::Submission(s) = &e.envelope {
                for auth in &s.authorizations {
                    secrets.push(("revealed key".into(), auth.pk.clone()));
                    secrets.push(("next commitment".into(), auth.c_next.to_vec()));
                }
            }
        }
    }
    tx.measured("contracts_scanned", h.ordering.contracts.len());
    tx.measured("patterns_scanned", secrets.len());
    let mut leaks: Vec<&str> = Vec::new();
    for contract in h.ordering.contracts.values() {
        let bytes = to_bytes(contract);
        for (what, pattern) in &secrets {
            if contains(&bytes, pattern) {
                leaks.push(what);
            }
        }
    }
    tx.measured("leaks_found", leaks.len());
    tx.expect(
        leaks.is_empty(),
        "no contract contains a root key, commitment, revealed key or delegation id",
    );
}
