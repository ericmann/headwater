// SPDX-License-Identifier: Apache-2.0

use crate::harness::{Harness, iou_args};
use crate::s1;
use crate::transcript::Transcript;
use hw_ledger::build::{ChainSigner, id_of, new_delegation, new_submission};
use hw_types::ids::SubmissionId;
use hw_types::records::{Command, Envelope};
use hw_types::reject::{Outcome, Reject};

const TWO_SECONDS: u64 = 2_000_000;

#[test]
fn scenario_s3_record_time_decides_expiry() {
    let tx = Transcript::new("S3");
    let mut h = Harness::new();
    let w = s1::setup(&mut h, &tx);

    // A lane that expires two seconds from now.
    let not_after = h.now + TWO_SECONDS;
    let seed = [31; 32];
    let d = new_delegation(
        &w.root,
        &w.root_keys,
        s1::lane_params(&w.a, &h, 0, not_after, 2, seed),
    );
    let lane = id_of(&d);
    let s = h.run_one(Envelope::Delegation(d));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(s.outcome == Outcome::Accepted, "short-lived lane accepted");
    let mut signer = ChainSigner::new(s1::LANE_ALG, seed, w.a, lane);

    h.advance(TWO_SECONDS + 1_000_000);
    let command = Command::Create {
        template: "Iou".into(),
        args: iou_args(&w.a, &w.b, 5),
    };
    let sid = SubmissionId([3; 16]);
    let far_future = u64::MAX;
    let auth = signer.authorize(&h.ordering.domain, &sid, far_future, &command);
    let sub = new_submission(h.ordering.domain, sid, far_future, command, vec![auth]);
    tx.submit(
        h.now,
        "Iou.Create party=A lane=2 index=1 max_sequencing_time=far future",
    );
    let s = h.run_one(Envelope::Submission(sub));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::Expired),
        "expired delegation rejected by record time",
    );
    let uses = h.ordering.lanes[&lane].state.uses;
    tx.measured("lane_uses", uses);
    tx.expect(uses == 1, "the link is consumed on an expired rejection");

    // A fresh lane that starts in the future.
    let seed = [32; 32];
    let not_before = h.now + 60_000_000;
    let d = new_delegation(
        &w.root,
        &w.root_keys,
        s1::lane_params(&w.a, &h, not_before, u64::MAX, 3, seed),
    );
    let lane = id_of(&d);
    let s = h.run_one(Envelope::Delegation(d));
    assert_eq!(s.outcome, Outcome::Accepted);
    let mut signer = ChainSigner::new(s1::LANE_ALG, seed, w.a, lane);
    let command = Command::Create {
        template: "Iou".into(),
        args: iou_args(&w.a, &w.b, 6),
    };
    let sid = SubmissionId([4; 16]);
    let max_seq = h.now + 10_000_000;
    let auth = signer.authorize(&h.ordering.domain, &sid, max_seq, &command);
    let sub = new_submission(h.ordering.domain, sid, max_seq, command, vec![auth]);
    tx.submit(
        h.now,
        "Iou.Create party=A lane=3 index=1 (not_before in the future)",
    );
    let s = h.run_one(Envelope::Submission(sub));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::NotYetValid),
        "not-yet-valid delegation rejected",
    );

    let d = h.digests();
    tx.expect(
        d[0] == d[1] && d[1] == d[2],
        "replicas agree after the rejections",
    );
}
