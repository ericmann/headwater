// SPDX-License-Identifier: Apache-2.0

use crate::harness::{Harness, iou_args};
use crate::s1;
use crate::transcript::Transcript;
use hw_ledger::build::{ChainSigner, id_of, new_delegation, new_revocation, new_submission};
use hw_types::ids::SubmissionId;
use hw_types::records::{Command, Envelope};
use hw_types::reject::{Outcome, Reject};

fn submission(
    h: &Harness,
    signer: &mut ChainSigner,
    tag: u8,
    amount: u64,
    a: &hw_types::ids::PartyId,
    b: &hw_types::ids::PartyId,
) -> Envelope {
    let command = Command::Create {
        template: "Iou".into(),
        args: iou_args(a, b, amount),
    };
    let sid = SubmissionId([tag; 16]);
    let max_seq = h.now + 10_000_000;
    let auth = signer.authorize(&h.ordering.domain, &sid, max_seq, &command);
    Envelope::Submission(new_submission(
        h.ordering.domain,
        sid,
        max_seq,
        command,
        vec![auth],
    ))
}

#[test]
fn scenario_s4_revocation_and_supersession() {
    let tx = Transcript::new("S4");
    let mut h = Harness::new();
    let mut w = s1::setup(&mut h, &tx);

    // L1 is the lane S1 created; L2 is a second lane.
    let l1 = w.lane;
    let seed2 = [41; 32];
    let d2 = new_delegation(
        &w.root,
        &w.root_keys,
        s1::lane_params(&w.a, &h, 0, u64::MAX, 2, seed2),
    );
    let l2 = id_of(&d2);
    let s = h.run_one(Envelope::Delegation(d2));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(s.outcome == Outcome::Accepted, "lane L2 accepted");
    let mut signer2 = ChainSigner::new(s1::LANE_ALG, seed2, w.a, l2);

    // Revoke L1 with a root-signed Revocation, then submit on L1.
    h.advance(1_000);
    let rev = new_revocation(&w.root, &w.root_keys, w.a, l1);
    tx.submit(h.now, "Revocation party=A lane=L1");
    let s = h.run_one(Envelope::Revocation(rev));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(s.outcome == Outcome::Accepted, "revocation of L1 accepted");

    let env = submission(&h, &mut w.signer, 5, 10, &w.a, &w.b);
    tx.submit(h.now, "Iou.Create party=A lane=L1");
    let s = h.run_one(env);
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::Revoked),
        "submission on revoked L1 rejected",
    );

    // L3 supersedes L2; L2 is then revoked and L3 works.
    let seed3 = [42; 32];
    let mut p3 = s1::lane_params(&w.a, &h, 0, u64::MAX, 3, seed3);
    p3.supersedes = Some(l2);
    let d3 = new_delegation(&w.root, &w.root_keys, p3);
    let l3 = id_of(&d3);
    tx.submit(h.now, "Delegation party=A lane=L3 supersedes=L2");
    let s = h.run_one(Envelope::Delegation(d3));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(s.outcome == Outcome::Accepted, "lane L3 accepted");
    let mut signer3 = ChainSigner::new(s1::LANE_ALG, seed3, w.a, l3);

    let env = submission(&h, &mut signer2, 6, 20, &w.a, &w.b);
    tx.submit(h.now, "Iou.Create party=A lane=L2");
    let s = h.run_one(env);
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::Revoked),
        "submission on superseded L2 rejected",
    );

    let env = submission(&h, &mut signer3, 7, 30, &w.a, &w.b);
    tx.submit(h.now, "Iou.Create party=A lane=L3");
    let s = h.run_one(env);
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(s.outcome == Outcome::Accepted, "submission on L3 accepted");

    let d = h.digests();
    tx.expect(d[0] == d[1] && d[1] == d[2], "replicas agree");
}
