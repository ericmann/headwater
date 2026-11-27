// SPDX-License-Identifier: Apache-2.0

use crate::harness::{Harness, iou_args};
use crate::s1;
use crate::transcript::Transcript;
use hw_ledger::build::new_submission;
use hw_types::ids::SubmissionId;
use hw_types::records::{Command, LaneStatus};
use hw_types::reject::{Outcome, Reject};

#[test]
fn scenario_s2_a_key_is_good_once() {
    let tx = Transcript::new("S2");
    let mut h = Harness::new();
    let w = s1::setup(&mut h, &tx);

    h.advance(1_000);
    tx.submit(
        h.now,
        "Iou.Create party=A lane=1 index=1 (S1 envelope, byte for byte)",
    );
    let s = h.run_one(w.create.clone());
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::CommitmentMismatch),
        "resubmitted create rejected: the key is spent",
    );

    // A new command signed with the same sk_1.
    let command = Command::Create {
        template: "Iou".into(),
        args: iou_args(&w.a, &w.b, 7),
    };
    let sid = SubmissionId([2; 16]);
    let max_seq = h.now + 10_000_000;
    let c_next = w.create_auth.c_next;
    let auth = w
        .signer
        .authorize_at(1, c_next, &h.ordering.domain, &sid, max_seq, &command);
    let sub = new_submission(h.ordering.domain, sid, max_seq, command, vec![auth]);
    tx.submit(
        h.now,
        "Iou.Create party=A lane=1 index=1 (new command, same sk_1)",
    );
    let s = h.run_one(hw_types::records::Envelope::Submission(sub));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::CommitmentMismatch),
        "a new command under the same key rejected",
    );

    let lane = &h.ordering.lanes[&w.lane].state;
    tx.measured("lane_uses", lane.uses);
    tx.expect(lane.uses == 1, "lane uses is still 1");
    tx.expect(lane.status == LaneStatus::Open, "lane status is still Open");
}
