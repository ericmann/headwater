// SPDX-License-Identifier: Apache-2.0

use crate::harness::Harness;
use crate::s1;
use crate::transcript::Transcript;
use hw_crypto::traits::Attestor;
use hw_ledger::evidence::{EvidenceError, try_evidence, verify_evidence};
use hw_types::records::Envelope;
use hw_types::reject::Outcome;

fn attestor_pk() -> Vec<u8> {
    hw_crypto::mldsa::MlDsa65Attestor::from_seed(&[42; 32]).public_key()
}

#[test]
fn scenario_s5_evidence_without_classical_signatures() {
    let tx = Transcript::new("S5");
    let mut h = Harness::new();
    let w = s1::setup(&mut h, &tx);
    let pk = attestor_pk();

    // The accepted S1 create is the last batch, entry 0.
    let batch = h.batches.last().expect("a batch").clone();
    let good = try_evidence(&batch, 0).expect("evidence for entry 0");
    tx.expect(
        good.entry.envelope == w.create,
        "the evidence is for the S1 create",
    );
    let ok = verify_evidence(&good, hw_types::alg::V1_ORDERING, &pk);
    tx.expect(
        ok.is_ok(),
        "evidence verifies with only the ordering public key",
    );
    let outcome = Outcome::from_u8(good.entry.outcome).expect("outcome code");
    tx.measured("record_time", good.entry.record_time);
    tx.measured("outcome", outcome);
    tx.measured("batch_height", good.header.height);

    // Flip one bit inside the entry's envelope.
    let mut flipped = good.clone();
    if let Envelope::Submission(s) = &mut flipped.entry.envelope {
        s.max_sequencing_time ^= 1;
    }
    let e1 = verify_evidence(&flipped, hw_types::alg::V1_ORDERING, &pk)
        .expect_err("flipped entry must fail");
    tx.measured("flipped_entry_error", e1);
    tx.expect(
        e1 == EvidenceError::EntryNotInBatch,
        "a flipped entry bit is caught by the entry root",
    );

    // Flip one bit in the attestation.
    let mut bad_att = good.clone();
    bad_att.attestation[0] ^= 1;
    let e2 = verify_evidence(&bad_att, hw_types::alg::V1_ORDERING, &pk)
        .expect_err("flipped attestation must fail");
    tx.measured("flipped_attestation_error", e2);
    tx.expect(
        e2 == EvidenceError::BadAttestation,
        "a flipped attestation bit is caught",
    );

    // Another batch's header, together with that batch's attestation.
    let other = &h.batches[h.batches.len() - 2];
    let mut swapped = good.clone();
    swapped.header = other.header.clone();
    swapped.attestation = other.attestation.clone();
    let e3 = verify_evidence(&swapped, hw_types::alg::V1_ORDERING, &pk)
        .expect_err("swapped header must fail");
    tx.measured("swapped_header_error", e3);
    tx.expect(
        e3 == EvidenceError::RecordTimeOutsideBatch,
        "another batch's header is caught by the time range",
    );

    tx.expect(
        e1 != e2 && e2 != e3 && e1 != e3,
        "the three errors are pairwise distinct",
    );
}
