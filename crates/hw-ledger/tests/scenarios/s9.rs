// SPDX-License-Identifier: Apache-2.0

use crate::harness::Harness;
use crate::s8::{
    actor, chain_envelope, create_cmd, install_governance, notice_micros, quantum_day,
};
use crate::transcript::Transcript;
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};

#[test]
fn scenario_s9_moving_the_date() {
    let tx = Transcript::new("S9");
    let mut h = Harness::new();
    let gov = install_governance(&mut h);
    let mut a = actor(&mut h, &tx, "A", 1);
    let notice = notice_micros(&h);

    // A pending quantum day at T.
    let t_late = h.now + notice + 10_000_000;
    let q = quantum_day(&h, &gov, &[0, 1], t_late, 1);
    tx.submit(h.now, "QuantumDay effective=T");
    let s = h.run_one(Envelope::QuantumDay(q));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Accepted,
        "a quantum day is pending at T",
    );

    // A second record at T' < T, still honouring the notice period.
    h.advance(1_000_000);
    let t_early = h.now + notice + 2_000_000;
    let q = quantum_day(&h, &gov, &[1, 2], t_early, 2);
    tx.submit(h.now, "QuantumDay effective=T'");
    let s = h.run_one(Envelope::QuantumDay(q));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Accepted && t_early < t_late,
        "the pending day moves earlier to T'",
    );
    tx.measured("T", t_late);
    tx.measured("T_prime", t_early);

    // A classical submission before T' is accepted.
    let cmd = create_cmd(a.id, a.id, 1);
    let (env, _) = chain_envelope(&h, 10, cmd, &mut a);
    tx.submit(h.now, "Iou.Create lane=chain (before T')");
    let s = h.run_one(env);
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Accepted && s.record_time < t_early,
        "a classical submission before T' is accepted",
    );

    // Between T' and T the classical lane is already closed.
    h.advance(t_early + 1_000_000 - h.now);
    let cmd = create_cmd(a.id, a.id, 2);
    let (env, _) = chain_envelope(&h, 11, cmd, &mut a);
    tx.submit(h.now, "Iou.Create lane=chain (between T' and T)");
    let s = h.run_one(env);
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::QuantumDay)
            && s.record_time > t_early
            && s.record_time < t_late,
        "a classical submission between T' and T is E_QUANTUM_DAY",
    );

    // After T', a record with a later time.
    let later = h.now + notice + 5_000_000;
    let q = quantum_day(&h, &gov, &[0, 2], later, 3);
    tx.submit(h.now, "QuantumDay effective=later");
    let s = h.run_one(Envelope::QuantumDay(q));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(
        s.outcome == Outcome::Rejected(Reject::Duplicate),
        "a later record after T' is E_DUPLICATE",
    );
    tx.expect(
        hw_ledger::quantum_day::quantum_day_time(&h.ordering) == Some(t_early),
        "the effective day is still T'",
    );
}
