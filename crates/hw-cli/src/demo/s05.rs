// SPDX-License-Identifier: Apache-2.0

//! S5: evidence without trusting classical signatures (`docs/scenarios.md`).

use super::env::{DemoEnv, Who};
use super::s01;
use super::transcript::Transcript;
use super::{Run, Scenario, Topology};
use hw_ledger::evidence::{EvidenceError, verify_evidence};
use hw_types::records::Envelope;
use hw_types::reject::Outcome;

pub const ID: &str = "S5";
pub const TITLE: &str = "evidence without trusting classical signatures";
pub const SETTINGS: &str = "";
/// One assertion per `Expect:` line of scenarios.md S5, in order.
pub const ASSERTIONS: &[&str] = &["S5-E1", "S5-E2"];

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

fn try_run(env: &mut dyn DemoEnv, t: &mut Transcript) -> Result<(), String> {
    // Setup: an accepted Iou create from S1.
    let w = s01::setup(env, t)?;
    let ordering_pk = env.genesis().ordering_pk;

    let good = env
        .participant(Who::A)
        .evidence(w.create_sid)
        .map_err(|e| e.to_string())?
        .ok_or("the participant has no evidence for the create")?;
    let verdict = verify_evidence(&good, hw_types::alg::V1_ORDERING, &ordering_pk);
    t.assert_that(
        "S5-E1",
        verdict.is_ok(),
        "the evidence verifies with only the ordering public key",
    );
    t.measured_time("record_time", good.entry.record_time);
    t.measured_text(
        "outcome",
        &good
            .entry
            .outcome()
            .unwrap_or(Outcome::Rejected(hw_types::reject::Reject::Malformed))
            .to_string(),
    );
    // The height depends on how many batches the run produced before this one.
    t.env_dependent(|t| t.measured_count("batch_height", good.header.height));

    // The three tamperings start from a second, separate fetch of the same bundle.
    let fresh = env
        .participant(Who::A)
        .evidence(w.create_sid)
        .map_err(|e| e.to_string())?
        .ok_or("the participant has no evidence for the create")?;

    // One bit of the entry's envelope.
    let mut flipped = fresh.clone();
    if let Envelope::Submission(s) = &mut flipped.entry.envelope {
        s.max_sequencing_time ^= 1;
    }
    let entry_err = verify_evidence(&flipped, hw_types::alg::V1_ORDERING, &ordering_pk);
    t.measured_text("flipped_entry", &describe(&entry_err));
    t.assert_that(
        "S5-E2",
        entry_err == Err(EvidenceError::EntryNotInBatch),
        "a flipped entry bit is caught by the entry root",
    );

    // One bit of the attestation.
    let mut bad_attestation = fresh.clone();
    if let Some(b) = bad_attestation.attestation.first_mut() {
        *b ^= 1;
    }
    let attestation_err =
        verify_evidence(&bad_attestation, hw_types::alg::V1_ORDERING, &ordering_pk);
    t.measured_text("flipped_attestation", &describe(&attestation_err));
    t.assert_that(
        "S5-E2",
        attestation_err == Err(EvidenceError::BadAttestation),
        "a flipped attestation bit is caught",
    );

    // Another batch's header, with that batch's own attestation.
    let feed = env.batches(1);
    let own = feed
        .iter()
        .position(|b| b.header.height == fresh.header.height)
        .ok_or("the bundle's batch is not in the feed")?;
    let other = feed
        .into_iter()
        .enumerate()
        .find(|(i, _)| *i != own)
        .map(|(_, b)| b)
        .ok_or("the feed holds only one batch")?;
    let mut swapped = fresh.clone();
    swapped.header = other.header;
    swapped.attestation = other.attestation;
    let swap_err = verify_evidence(&swapped, hw_types::alg::V1_ORDERING, &ordering_pk);
    t.measured_text("swapped_header", &describe(&swap_err));
    t.assert_that(
        "S5-E2",
        swap_err == Err(EvidenceError::RecordTimeOutsideBatch),
        "another batch's header is caught by the time range",
    );

    t.assert_that(
        "S5-E2",
        entry_err != attestation_err && attestation_err != swap_err && entry_err != swap_err,
        "the three failures are pairwise distinct",
    );
    Ok(())
}

fn describe(r: &Result<(), EvidenceError>) -> String {
    match r {
        Ok(()) => "verified".to_string(),
        Err(e) => e.to_string(),
    }
}

pub fn run(env: &mut dyn DemoEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.abort(&e);
    }
}
