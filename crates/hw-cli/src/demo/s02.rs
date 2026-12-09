// SPDX-License-Identifier: Apache-2.0

//! S2: a key is good once (`docs/scenarios.md`).

use super::env::{DemoEnv, Located, Who, submission_entry};
use super::s01;
use super::transcript::{IdKind, Transcript};
use super::{Run, Scenario, Topology};
use hw_contracts::iou::IouArgs;
use hw_crypto::registry::lane_scheme;
use hw_ledger::build::new_submission;
use hw_ledger::hashes::{command_hash, domain_id, tx_hash};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::ids::SubmissionId;
use hw_types::records::{Authorization, Command, Envelope};
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S2";
pub const TITLE: &str = "a key is good once";
/// S2 signs with the first single-use key, which only the escrow (SPEC 6.5) releases.
pub const SETTINGS: &str = include_str!("../../../../deploy/scenarios/S2.env");
/// One assertion per `Expect:` line of scenarios.md S2, in order.
pub const ASSERTIONS: &[&str] = &["S2-E1", "S2-E2"];

/// scenarios.md S2: the lane was used once.
const LANE_USES: u64 = 1;
/// The id of the second, newly built command.
const NEW_COMMAND_ID: [u8; 16] = [0x2A; 16];
/// Amount of the second command; any value would do.
const NEW_AMOUNT: u64 = 7;
const MICROS_PER_MS: u64 = 1_000;

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        topology: Topology::Single,
        run: Run::Single(run),
    }
}

fn last_outcome(env: &mut dyn DemoEnv, sid: &SubmissionId) -> Result<Located, String> {
    env.settle();
    submission_entry(env, sid).ok_or_else(|| "the submission is not in the batch feed".to_string())
}

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    let w = s01::setup(env, t)?;
    let first_height = w.create.height;

    // 1. The S1 envelope again, byte for byte, from the batch feed.
    env.wait_ms(1);
    env.submit_raw(&to_bytes(&w.create.entry.envelope))?;
    let again = last_outcome(env, &w.create_sid)?;
    t.event(
        again.entry.record_time,
        "Iou.Create resubmitted byte for byte",
    );
    t.outcome(again.entry.record_time, &again.outcome(), again.height);
    t.expect(
        again.height > first_height,
        "the resubmission was sequenced in a later batch",
    );
    t.assert_outcome(
        "S2-E1",
        &again.outcome(),
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "the resubmitted create",
    );

    // 2. A new command signed with the same sk_1, released by the escrow.
    let sk = env
        .escrow_secret(&w.auth.pk)
        .ok_or("the escrow holds no key for the revealed public key")?;
    let command = Command::Create {
        template: "Iou".into(),
        args: IouArgs {
            issuer: w.a,
            owner: w.b,
            amount: NEW_AMOUNT,
        }
        .to_bytes(),
    };
    let sid = SubmissionId(NEW_COMMAND_ID);
    let max_seq = env.now_micros().saturating_add(
        env.config()
            .submit
            .max_sequencing_ms
            .saturating_mul(MICROS_PER_MS),
    );
    let domain = domain_id(&env.genesis());
    let mut auth = Authorization {
        party: w.a,
        delegation_id: w.lane,
        index: w.auth.index,
        pk: w.auth.pk.clone(),
        c_next: w.auth.c_next,
        sig: Vec::new(),
    };
    let lane_alg = AlgId::from_name(&env.config().algs.lane).ok_or("unknown lane algorithm")?;
    let scheme = lane_scheme(lane_alg).ok_or("no scheme for the lane algorithm")?;
    let digest = tx_hash(&auth, &domain, &sid, max_seq, &command_hash(&command));
    auth.sig = scheme
        .sign(&sk, &digest)
        .ok_or("signing with sk_1 failed")?;
    let submission = new_submission(domain, sid, max_seq, command, vec![auth]);
    env.submit_raw(&to_bytes(&Envelope::Submission(submission)))?;
    let reuse = last_outcome(env, &sid)?;
    t.event(
        reuse.entry.record_time,
        "Iou.Create new command signed with sk_1",
    );
    t.outcome(reuse.entry.record_time, &reuse.outcome(), reuse.height);
    t.assert_outcome(
        "S2-E1",
        &reuse.outcome(),
        &Outcome::Rejected(Reject::CommitmentMismatch),
        "the new command under the spent key",
    );

    // 3. The lane is untouched.
    let listing = env
        .participant(Who::A)
        .lanes(w.a)
        .map_err(|e| e.to_string())?;
    let lane = listing
        .lanes
        .iter()
        .find(|l| l.id == w.lane)
        .ok_or("the lane is missing from the listing")?;
    t.measured_id("lane", IdKind::Lane, &w.lane.0);
    t.measured_count("lane_uses", lane.uses);
    t.assert_that(
        "S2-E2",
        lane.uses == LANE_USES,
        "the lane's uses is still 1",
    );
    t.assert_that("S2-E2", lane.status == "open", "the lane is still open");
    Ok(())
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
