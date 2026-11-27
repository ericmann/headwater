// SPDX-License-Identifier: Apache-2.0

//! S5: evidence without trusting classical signatures (`docs/scenarios.md`).

use super::Scenario;
use super::env::{DemoEnv, Who};
use super::s01;
use super::transcript::Transcript;
use hw_ledger::evidence::{EvidenceError, verify_evidence};
use hw_types::records::Envelope;
use hw_types::reject::Outcome;

pub const ID: &str = "S5";
pub const TITLE: &str = "evidence without trusting classical signatures";
pub const SETTINGS: &str = "";
/// The numbered assertions of this scenario; none are registered yet.
pub const ASSERTIONS: &[&str] = &[];

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        run,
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
    let verdict = verify_evidence(&good, &ordering_pk);
    t.expect(
        verdict.is_ok(),
        "the evidence verifies with only the ordering public key",
    );
    t.measured("record_time", good.entry.record_time);
    t.measured(
        "outcome",
        good.entry
            .outcome()
            .unwrap_or(Outcome::Rejected(hw_types::reject::Reject::Malformed)),
    );
    t.measured("batch_height", good.header.height);

    // One bit of the entry's envelope.
    let mut flipped = good.clone();
    if let Envelope::Submission(s) = &mut flipped.entry.envelope {
        s.max_sequencing_time ^= 1;
    }
    let entry_err = verify_evidence(&flipped, &ordering_pk);
    t.measured("flipped_entry", describe(&entry_err));
    t.expect(
        entry_err == Err(EvidenceError::EntryNotInBatch),
        "a flipped entry bit is caught by the entry root",
    );

    // One bit of the attestation.
    let mut bad_attestation = good.clone();
    if let Some(b) = bad_attestation.attestation.first_mut() {
        *b ^= 1;
    }
    let attestation_err = verify_evidence(&bad_attestation, &ordering_pk);
    t.measured("flipped_attestation", describe(&attestation_err));
    t.expect(
        attestation_err == Err(EvidenceError::BadAttestation),
        "a flipped attestation bit is caught",
    );

    // Another batch's header, with that batch's own attestation.
    let other = env
        .batches(1)
        .into_iter()
        .find(|b| b.header.height != good.header.height)
        .ok_or("the feed holds only one batch")?;
    let mut swapped = good.clone();
    swapped.header = other.header;
    swapped.attestation = other.attestation;
    let swap_err = verify_evidence(&swapped, &ordering_pk);
    t.measured("swapped_header", describe(&swap_err));
    t.expect(
        swap_err == Err(EvidenceError::RecordTimeOutsideBatch),
        "another batch's header is caught by the time range",
    );

    t.expect(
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
