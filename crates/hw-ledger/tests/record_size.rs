// SPDX-License-Identifier: Apache-2.0

//! SPEC 5: the largest record a `cnsa` domain makes must fit `limits.max_record_bytes`.
//! That is a `Reclaim` whose evidence is an `Assign` that carries the evidence of an
//! `Unassign`, every authorization on an ml-dsa-87 `Static` lane and every attestation
//! made with ML-DSA-87.

mod common;

use common::{V2Domain, cnsa_params, v2_domain};
use hw_contracts::iou::IouArgs;
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_ledger::build::{
    DelegationParams, StaticSigner, assign_command, id_of, new_delegation, new_registration,
    new_submission, party_of, reclaim_command, unassign_command,
};
use hw_ledger::evidence::evidence;
use hw_types::alg::AlgId;
use hw_types::batch::Evidence;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::ids::{PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Inbound, Scope};
use hw_types::reject::Outcome;

fn static_lane(d: &mut V2Domain, id: PartyId, seed: u8) -> StaticSigner {
    let root = root_scheme(AlgId::MlDsa87).unwrap();
    let root_keys = root.keygen(&vec![9; root.seed_len()]).unwrap();
    let alg = AlgId::StaticMlDsa87;
    let keys = lane_scheme(alg)
        .unwrap()
        .keypair_from_bytes(&[seed; 32])
        .unwrap();
    let del = new_delegation(
        root,
        &root_keys,
        DelegationParams {
            party: id,
            domain: d.state.domain,
            kind: DelegationKind::Static {
                alg: alg.to_u8(),
                pk: keys.pk.clone(),
            },
            scope: Scope {
                templates: Vec::new(),
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: u64::MAX,
            supersedes: None,
            nonce: [seed; 16],
        },
    );
    let delegation_id = id_of(&del);
    assert_eq!(d.order(Envelope::Delegation(del)).0, Outcome::Accepted);
    StaticSigner {
        alg,
        keys,
        party: id,
        delegation_id,
    }
}

fn submit(d: &mut V2Domain, lane: &StaticSigner, n: u8, command: Command) -> (Outcome, Evidence) {
    let sid = SubmissionId([n; 16]);
    let auth = lane.authorize(&d.state.domain, &sid, u64::MAX, &command);
    let s = new_submission(d.state.domain, sid, u64::MAX, command, vec![auth]);
    let (outcome, batch) = d.order(Envelope::Submission(s));
    (outcome, evidence(&batch, 0))
}

#[test]
fn cnsa_reclaim_on_ml_dsa_87_lane_fits_max_record_bytes() {
    let mut src = v2_domain(&cnsa_params());
    let mut params = cnsa_params();
    params.domain_label = "target".into();
    let mut dst = v2_domain(&params);
    for (a, b) in [(0, 1), (1, 0)] {
        let (from, to) = if a == 0 {
            (&mut src, &dst)
        } else {
            (&mut dst, &src)
        };
        let peer = to.genesis.clone();
        let mut link = hw_ledger::build::new_domain_link2(
            from.state.domain,
            peer,
            Inbound::Any,
            true,
            [b; 16],
        );
        for m in 0..2 {
            hw_ledger::build::approve_domain_link2(&mut link, m, &from.governance[m as usize]);
        }
        assert_eq!(from.order(Envelope::DomainLink2(link)).0, Outcome::Accepted);
    }
    let root = root_scheme(AlgId::MlDsa87).unwrap();
    let keys = root.keygen(&vec![9; root.seed_len()]).unwrap();
    let id = party_of(root, &keys);
    for d in [&mut src, &mut dst] {
        let reg = new_registration(root, &keys, "a");
        assert_eq!(
            d.order(Envelope::PartyRegistration(reg)).0,
            Outcome::Accepted
        );
    }
    let lane_src = static_lane(&mut src, id, 1);
    let lane_dst = static_lane(&mut dst, id, 2);
    let create = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: id,
            owner: id,
            amount: 5,
        }
        .to_bytes(),
    };
    assert_eq!(submit(&mut src, &lane_src, 1, create).0, Outcome::Accepted);
    let iou = src.state.contracts.values().next().unwrap().clone();
    let (outcome, leaving) = submit(
        &mut src,
        &lane_src,
        2,
        unassign_command(&iou, dst.state.domain),
    );
    assert_eq!(outcome, Outcome::Accepted);
    // The `Assign` that carries the `Unassign` evidence; its own evidence is what a
    // `Reclaim` presents. Its outcome byte does not change its size.
    let (outcome, arriving) = submit(&mut dst, &lane_dst, 3, assign_command(iou, leaving));
    assert_eq!(outcome, Outcome::Accepted);
    let command = reclaim_command(arriving);
    let sid = SubmissionId([4; 16]);
    let auth = lane_src.authorize(&src.state.domain, &sid, u64::MAX, &command);
    let reclaim = Envelope::Submission(new_submission(
        src.state.domain,
        sid,
        u64::MAX,
        command,
        vec![auth],
    ));
    let size = to_bytes(&reclaim).len();
    let max = Config::default().limits.max_record_bytes;
    println!("largest cnsa record: a Reclaim of {size} bytes; limits.max_record_bytes is {max}");
    assert!(
        size <= max as usize,
        "a cnsa Reclaim is {size} bytes, above limits.max_record_bytes {max}"
    );
}
