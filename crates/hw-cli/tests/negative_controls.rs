// SPDX-License-Identifier: Apache-2.0

//! Negative controls: for every assertion id, run the scenario behind a `Tamper` that
//! alters the one value that assertion reads, and check the scenario fails naming
//! exactly that id.

mod common;

use common::{Rules, run_tampered};
use hw_cli::demo::env::Who;
use hw_types::ids::PartyId;
use hw_types::records::Envelope;
use hw_types::reject::{Outcome, Reject};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

/// The scenario must fail, its verdict line must name `id`, and `id` must be the only
/// assertion that did not hold.
fn assert_control(scenario: &str, id: &str, rules: Rules) {
    let run = run_tampered(scenario, rules);
    assert!(!run.passed, "{scenario} still passes with {id} tampered");
    let verdict = run.lines.last().unwrap();
    assert!(
        verdict.starts_with(&format!("[{scenario}] FAIL {id}")),
        "verdict: {verdict}"
    );
    let failed: BTreeSet<&str> = run.failed.iter().map(String::as_str).collect();
    assert_eq!(failed, BTreeSet::from([id]), "{:#?}", run.lines);
}

#[test]
fn untampered_wrapper_changes_nothing() {
    let run = run_tampered("S1", Rules::default());
    assert!(run.passed, "{:#?}", run.lines);
    assert!(run.failed.is_empty());
    let verdict = run.lines.last().unwrap();
    assert!(verdict.starts_with("[S1] PASS"), "{verdict}");
}

#[test]
fn negative_s1_e1() {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if matches!(e.envelope, Envelope::PartyRegistration(_)) {
                    e.outcome = Outcome::Rejected(Reject::Malformed).to_u8();
                }
            }
        }
    }));
    assert_control("S1", "S1-E1", rules);
}

#[test]
fn negative_s1_e2() {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if let Envelope::Submission(s) = &mut e.envelope {
                    for a in s.authorizations.iter_mut() {
                        a.sig.push(0);
                    }
                }
            }
        }
    }));
    assert_control("S1", "S1-E2", rules);
}

#[test]
fn negative_s1_e3() {
    let mut rules = Rules::default();
    rules.health.push(Box::new(|who, h| {
        if who == Who::C {
            h.state_digest[0] ^= 1;
        }
    }));
    assert_control("S1", "S1-E3", rules);
}

#[test]
fn negative_s1_e4() {
    let mut rules = Rules::default();
    rules
        .lanes
        .push(Box::new(|_, listing| listing.root_signatures += 1));
    assert_control("S1", "S1-E4", rules);
}

fn code(r: Reject) -> u8 {
    Outcome::Rejected(r).to_u8()
}

/// Report every entry sequenced with `from` as accepted.
fn accept_all_with(from: Reject) -> Rules {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(move |batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if e.outcome == code(from) {
                    e.outcome = Outcome::Accepted.to_u8();
                }
            }
        }
    }));
    rules
}

#[test]
fn negative_s2_e1() {
    // Report the byte-for-byte resubmission as accepted: any submission envelope
    // that was already in an earlier entry.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if matches!(e.envelope, Envelope::Submission(_)) {
                    let bytes = hw_types::canon::to_bytes(&e.envelope);
                    if seen.contains(&bytes) {
                        e.outcome = Outcome::Accepted.to_u8();
                    }
                    seen.push(bytes);
                }
            }
        }
    }));
    assert_control("S2", "S2-E1", rules);
}

#[test]
fn negative_s2_e2() {
    let mut rules = Rules::default();
    rules.lanes.push(Box::new(|_, listing| {
        for lane in listing.lanes.iter_mut() {
            lane.uses += 1;
        }
    }));
    assert_control("S2", "S2-E2", rules);
}

#[test]
fn negative_s3_e1() {
    assert_control("S3", "S3-E1", accept_all_with(Reject::Expired));
}

#[test]
fn negative_s3_e2() {
    let mut rules = Rules::default();
    rules.lanes.push(Box::new(|_, listing| {
        for lane in listing.lanes.iter_mut() {
            lane.uses = lane.uses.saturating_sub(1);
        }
    }));
    assert_control("S3", "S3-E2", rules);
}

#[test]
fn negative_s3_e3() {
    assert_control("S3", "S3-E3", accept_all_with(Reject::NotYetValid));
}

#[test]
fn negative_s4_e1() {
    // Only the first revoked submission is the one on L1.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        let mut done = false;
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if !done
                    && matches!(e.envelope, Envelope::Submission(_))
                    && e.outcome == code(Reject::Revoked)
                {
                    e.outcome = Outcome::Accepted.to_u8();
                    done = true;
                }
            }
        }
    }));
    assert_control("S4", "S4-E1", rules);
}

#[test]
fn negative_s4_e2() {
    // Report L3's accepted submission as revoked: the only accepted submission.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if matches!(e.envelope, Envelope::Submission(_)) && e.outcome == 0 {
                    e.outcome = code(Reject::Revoked);
                }
            }
        }
    }));
    assert_control("S4", "S4-E2", rules);
}

#[test]
fn negative_s5_e1() {
    // The first fetch of the bundle comes back with one attestation bit flipped.
    let mut rules = Rules::default();
    let mut calls = 0;
    rules.evidence.push(Box::new(move |_, ev| {
        calls += 1;
        if calls == 1
            && let Some(bundle) = ev
            && let Some(b) = bundle.attestation.first_mut()
        {
            *b ^= 1;
        }
    }));
    assert_control("S5", "S5-E1", rules);
}

#[test]
fn negative_s5_e2() {
    // From the moment the bundle was fetched, the feed returns the bundle's own batch
    // in place of every other, so "another batch's header" is the same header.
    let height: Rc<Cell<Option<u64>>> = Rc::new(Cell::new(None));
    let mut rules = Rules::default();
    let seen = height.clone();
    rules.evidence.push(Box::new(move |_, ev| {
        if let Some(bundle) = ev {
            seen.set(Some(bundle.header.height));
        }
    }));
    rules.batches.push(Box::new(move |batches| {
        let Some(h) = height.get() else { return };
        let Some(own) = batches.iter().find(|b| b.header.height == h).cloned() else {
            return;
        };
        for b in batches.iter_mut() {
            *b = own.clone();
        }
    }));
    assert_control("S5", "S5-E2", rules);
}

#[test]
fn negative_s6_e1() {
    // Report C's transfer, the first submission rejected for authorization, as accepted.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        let mut done = false;
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if !done
                    && matches!(e.envelope, Envelope::Submission(_))
                    && e.outcome == code(Reject::Authorization)
                {
                    e.outcome = Outcome::Accepted.to_u8();
                    done = true;
                }
            }
        }
    }));
    assert_control("S6", "S6-E1", rules);
}

#[test]
fn negative_s6_e2() {
    // C's view of the new Iou names a different signatory.
    let mut rules = Rules::default();
    rules.contracts.push(Box::new(|who, list| {
        if who == Who::C {
            for c in list.iter_mut() {
                c.signatories = vec![PartyId([0xBB; 32])];
            }
        }
    }));
    assert_control("S6", "S6-E2", rules);
}

#[test]
fn negative_s6_e3() {
    // A's contract list returns one contract whose args end with a registered root key.
    let root_pk: Rc<RefCell<Option<Vec<u8>>>> = Rc::new(RefCell::new(None));
    let mut rules = Rules::default();
    let learn = root_pk.clone();
    rules.batches.push(Box::new(move |batches| {
        for b in batches.iter() {
            for e in b.entries.iter() {
                if let Envelope::PartyRegistration(r) = &e.envelope
                    && learn.borrow().is_none()
                {
                    *learn.borrow_mut() = Some(r.root_pk.clone());
                }
            }
        }
    }));
    rules.contracts.push(Box::new(move |who, list| {
        if who == Who::A
            && let Some(pk) = root_pk.borrow().as_ref()
            && let Some(last) = list.last_mut()
        {
            last.args.extend_from_slice(pk);
        }
    }));
    assert_control("S6", "S6-E3", rules);
}

#[test]
fn negative_s7_e1() {
    // The participant's first reported submission outcome, a create, is a rejection.
    let mut rules = Rules::default();
    let mut calls = 0;
    rules.submission.push(Box::new(move |_, view| {
        calls += 1;
        if calls == 1
            && let hw_cli::client::SubmissionView::Done { outcome, .. } = view
        {
            *outcome = Outcome::Rejected(Reject::Malformed);
        }
    }));
    assert_control("S7", "S7-E1", rules);
}

#[test]
fn negative_s7_e2() {
    // One submission that was a commitment mismatch is reported accepted.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        let mut done = false;
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if !done
                    && matches!(e.envelope, Envelope::Submission(_))
                    && e.outcome == code(Reject::CommitmentMismatch)
                {
                    e.outcome = Outcome::Accepted.to_u8();
                    done = true;
                }
            }
        }
    }));
    assert_control("S7", "S7-E2", rules);
}

#[test]
fn negative_s7_e3() {
    // The delegation that supersedes the failed lane is reported rejected.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if let Envelope::Delegation(d) = &e.envelope
                    && d.supersedes.is_some()
                {
                    e.outcome = code(Reject::Malformed);
                }
            }
        }
    }));
    assert_control("S7", "S7-E3", rules);
}

#[test]
fn negative_s7_e4() {
    // The late delivery of the dropped submission is reported accepted.
    assert_control("S7", "S7-E4", accept_all_with(Reject::Revoked));
}

#[test]
fn negative_s7_e5() {
    // A's second contract listing, the final count, is one contract short.
    let mut rules = Rules::default();
    let mut calls = 0;
    rules.contracts.push(Box::new(move |who, list| {
        if who == Who::A {
            calls += 1;
            if calls == 2 {
                list.pop();
            }
        }
    }));
    assert_control("S7", "S7-E5", rules);
}

fn is_exercise(e: &hw_types::batch::Entry) -> bool {
    matches!(
        &e.envelope,
        Envelope::Submission(s) if matches!(s.command, hw_types::records::Command::Exercise { .. })
    )
}

/// A rule that reports the `n`-th (0-based) call of `schedule_quantum_day` with `to`.
fn quantum_day_call(n: usize, to: Outcome) -> Rules {
    let mut rules = Rules::default();
    let mut calls = 0;
    rules.quantum_day.push(Box::new(move |outcome| {
        if calls == n {
            *outcome = to;
        }
        calls += 1;
    }));
    rules
}

#[test]
fn negative_s8_e1() {
    assert_control("S8", "S8-E1", quantum_day_call(0, Outcome::Accepted));
}

#[test]
fn negative_s8_e2() {
    // The chain transfer before the effective time, the first accepted exercise, is
    // reported rejected.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        let mut done = false;
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if !done && is_exercise(e) && e.outcome == 0 {
                    e.outcome = code(Reject::Malformed);
                    done = true;
                }
            }
        }
    }));
    assert_control("S8", "S8-E2", rules);
}

#[test]
fn negative_s8_e3() {
    // B's submission after the effective time is reported accepted.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if matches!(e.envelope, Envelope::Submission(_))
                    && e.outcome == code(Reject::QuantumDay)
                {
                    e.outcome = Outcome::Accepted.to_u8();
                }
            }
        }
    }));
    assert_control("S8", "S8-E3", rules);
}

#[test]
fn negative_s8_e4() {
    // One bit of the state digest in every batch that holds a quantum-day rejection.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            if b.entries
                .iter()
                .any(|e| e.outcome == code(Reject::QuantumDay))
            {
                b.header.state_digest[0] ^= 1;
            }
        }
    }));
    assert_control("S8", "S8-E4", rules);
}

#[test]
fn negative_s8_e5() {
    // The post-cutover transfer is reported rejected.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        // The second accepted exercise: the first is the chain transfer.
        let second = batches
            .iter_mut()
            .flat_map(|b| b.entries.iter_mut())
            .filter(|e| is_exercise(e) && e.outcome == 0)
            .nth(1);
        if let Some(e) = second {
            e.outcome = code(Reject::Malformed);
        }
    }));
    assert_control("S8", "S8-E5", rules);
}

#[test]
fn negative_s8_e6() {
    // The signature of the post-cutover authorization is emptied in the feed.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        let second = batches
            .iter_mut()
            .flat_map(|b| b.entries.iter_mut())
            .filter(|e| is_exercise(e) && e.outcome == 0)
            .nth(1);
        if let Some(e) = second
            && let Envelope::Submission(s) = &mut e.envelope
        {
            for a in s.authorizations.iter_mut() {
                a.sig.clear();
            }
        }
    }));
    assert_control("S8", "S8-E6", rules);
}

#[test]
fn negative_s9_e1() {
    // The second record, at T', is reported rejected.
    assert_control(
        "S9",
        "S9-E1",
        quantum_day_call(1, Outcome::Rejected(Reject::Malformed)),
    );
}

#[test]
fn negative_s9_e2() {
    // The later record after T' is reported accepted.
    assert_control("S9", "S9-E2", quantum_day_call(2, Outcome::Accepted));
}

fn is_exercise_of(e: &hw_types::batch::Entry, name: &str) -> bool {
    matches!(
        &e.envelope,
        Envelope::Submission(s)
            if matches!(&s.command, hw_types::records::Command::Exercise { choice, .. } if choice == name)
    )
}

#[test]
fn negative_s10_e1() {
    // The first lane listing from participant a is T's: report its uses as 0.
    let mut rules = Rules::default();
    let mut calls = 0;
    rules.lanes.push(Box::new(move |who, listing| {
        if who == Who::A {
            calls += 1;
            if calls == 1 {
                for l in listing.lanes.iter_mut() {
                    l.uses = 0;
                }
            }
        }
    }));
    assert_control("S10", "S10-E1", rules);
}

#[test]
fn negative_s10_e2() {
    // The first rejected choice, Execute with one approval, is reported accepted.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        let mut done = false;
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if !done && e.outcome == code(Reject::ChoiceFailed) {
                    e.outcome = Outcome::Accepted.to_u8();
                    done = true;
                }
            }
        }
    }));
    assert_control("S10", "S10-E2", rules);
}

#[test]
fn negative_s10_e3() {
    // C's contract list hides every Iou, so the issued Iou does not exist.
    let mut rules = Rules::default();
    rules.contracts.push(Box::new(|who, list| {
        if who == Who::C {
            list.retain(|c| c.template != "Iou");
        }
    }));
    assert_control("S10", "S10-E3", rules);
}

#[test]
fn negative_s10_e4() {
    // From participant a's third lane listing on, which is T's second read, report 2 uses.
    let mut rules = Rules::default();
    let mut calls = 0;
    rules.lanes.push(Box::new(move |who, listing| {
        if who == Who::A {
            calls += 1;
            if calls >= 3 {
                for l in listing.lanes.iter_mut() {
                    l.uses = 2;
                }
            }
        }
    }));
    assert_control("S10", "S10-E4", rules);
}

#[test]
fn negative_s10_e5() {
    // Expire is reported rejected.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if is_exercise_of(e, "Expire") && e.outcome == 0 {
                    e.outcome = code(Reject::Malformed);
                }
            }
        }
    }));
    assert_control("S10", "S10-E5", rules);
}

#[test]
fn negative_s10_e6() {
    // On later reads the Treasury is reported under another contract id.
    let mut rules = Rules::default();
    let mut reads = 0;
    rules.contracts.push(Box::new(move |who, list| {
        if who == Who::A && list.iter().any(|c| c.template == "Treasury") {
            reads += 1;
            if reads >= 2 {
                for c in list.iter_mut().filter(|c| c.template == "Treasury") {
                    c.id = hw_types::ids::ContractId([0xEE; 32]);
                }
            }
        }
    }));
    assert_control("S10", "S10-E6", rules);
}

#[test]
fn negative_s10_e7() {
    // A banned threshold-signature crate appears in the dependency list.
    let mut rules = Rules::default();
    rules
        .dependencies
        .push(Box::new(|names| names.push("frost-core".to_string())));
    assert_control("S10", "S10-E7", rules);
}

/// Report the `n`-th (0-based) submission entry with outcome `from` as `to`.
fn flip_nth_submission(n: usize, from: Reject, to: Outcome) -> Rules {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(move |batches| {
        let hit = batches
            .iter_mut()
            .flat_map(|b| b.entries.iter_mut())
            .filter(|e| matches!(e.envelope, Envelope::Submission(_)) && e.outcome == code(from))
            .nth(n);
        if let Some(e) = hit {
            e.outcome = to.to_u8();
        }
    }));
    rules
}

#[test]
fn negative_s11_e1() {
    // The first forgery, the first commitment mismatch, is reported accepted.
    assert_control(
        "S11",
        "S11-E1",
        flip_nth_submission(0, Reject::CommitmentMismatch, Outcome::Accepted),
    );
}

#[test]
fn negative_s11_e2() {
    // The second forgery, the backdated one, is reported accepted.
    assert_control(
        "S11",
        "S11-E2",
        flip_nth_submission(1, Reject::CommitmentMismatch, Outcome::Accepted),
    );
}

#[test]
fn negative_s11_e3() {
    // The forged delegation is reported accepted.
    assert_control("S11", "S11-E3", accept_all_with(Reject::BadRootSignature));
}

#[test]
fn negative_s11_e4() {
    // The adversary hands back the genuine bundle, which the participant fetched, as
    // its forgery.
    let genuine: Rc<RefCell<Option<hw_types::batch::Evidence>>> = Rc::new(RefCell::new(None));
    let mut rules = Rules::default();
    let seen = genuine.clone();
    rules.evidence.push(Box::new(move |_, ev| {
        if let Some(bundle) = ev {
            *seen.borrow_mut() = Some(bundle.clone());
        }
    }));
    rules.adversary_evidence.push(Box::new(move |reply| {
        if let Some(bundle) = genuine.borrow().as_ref() {
            *reply = Ok(bundle.clone());
        }
    }));
    assert_control("S11", "S11-E4", rules);
}

/// The adversary's `n`-th (0-based) `observed()` reply shows `early` keys seen early.
fn observed_call(n: usize, early: u64) -> Rules {
    let mut rules = Rules::default();
    let mut calls = 0;
    rules.adversary_observed.push(Box::new(move |reply| {
        if calls == n
            && let Ok(view) = reply
        {
            view.keys_seen_early = early;
        }
        calls += 1;
    }));
    rules
}

#[test]
fn negative_s11_e5() {
    // The first read, with sealed submissions, shows one key seen early.
    assert_control("S11", "S11-E5", observed_call(0, 1));
}

#[test]
fn negative_s11_e6() {
    // The second read, with unsealed submissions, shows none seen early.
    assert_control("S11", "S11-E6", observed_call(1, 0));
}

#[test]
fn negative_s12_e1() {
    // The first forged submission, the one inserted ahead of the honest one, is
    // reported rejected.
    let forged: Rc<RefCell<Option<Vec<u8>>>> = Rc::new(RefCell::new(None));
    let mut rules = Rules::default();
    let first = forged.clone();
    rules.adversary_front_run.push(Box::new(move |reply| {
        if let Ok(view) = reply
            && first.borrow().is_none()
        {
            *first.borrow_mut() = Some(view.envelope.clone());
        }
    }));
    rules.batches.push(Box::new(move |batches| {
        let Some(bytes) = forged.borrow().clone() else {
            return;
        };
        for e in batches.iter_mut().flat_map(|b| b.entries.iter_mut()) {
            if hw_types::canon::to_bytes(&e.envelope) == bytes {
                e.outcome = code(Reject::Malformed);
            }
        }
    }));
    assert_control("S12", "S12-E1", rules);
}

#[test]
fn negative_s12_e2() {
    // The honest submission of the second race is reported rejected.
    let honest: Rc<RefCell<Option<hw_types::ids::SubmissionId>>> = Rc::new(RefCell::new(None));
    let mut rules = Rules::default();
    let mut calls = 0;
    let second = honest.clone();
    rules.adversary_front_run.push(Box::new(move |reply| {
        calls += 1;
        if calls == 2
            && let Ok(view) = reply
        {
            *second.borrow_mut() = Some(view.honest_submission_id);
        }
    }));
    rules.batches.push(Box::new(move |batches| {
        let Some(id) = *honest.borrow() else { return };
        for e in batches.iter_mut().flat_map(|b| b.entries.iter_mut()) {
            if matches!(&e.envelope, Envelope::Submission(s) if s.submission_id == id) {
                e.outcome = code(Reject::Malformed);
            }
        }
    }));
    assert_control("S12", "S12-E2", rules);
}

// ---- S20 ------------------------------------------------------------------------------

/// Report the `n`-th (from 0) `E_CHOICE_FAILED` entry of the feed as accepted.
fn accept_the_nth_choice_failure(n: usize) -> Rules {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(move |batches| {
        let entry = batches
            .iter_mut()
            .flat_map(|b| b.entries.iter_mut())
            .filter(|e| e.outcome == code(Reject::ChoiceFailed))
            .nth(n);
        if let Some(e) = entry {
            e.outcome = Outcome::Accepted.to_u8();
        }
    }));
    rules
}

#[test]
fn negative_s20_e1() {
    // Participant c, the observer of the proposal's id, shows the first id twice.
    let mut rules = Rules::default();
    let mut first = None;
    let mut reads = 0;
    rules.contracts.push(Box::new(move |who, list| {
        if who != Who::C {
            return;
        }
        let Some(p) = list.iter_mut().find(|c| c.template == "Proposal") else {
            return;
        };
        reads += 1;
        match first {
            None => first = Some(p.id),
            // The two reads of the second step.
            Some(id) if reads == 3 || reads == 4 => p.id = id,
            Some(_) => {}
        }
    }));
    assert_control("S20", "S20-E1", rules);
}

#[test]
fn negative_s20_e2() {
    let mut rules = Rules::default();
    rules.evidence.push(Box::new(|who, evidence| {
        if who == Who::B
            && let Some(e) = evidence
        {
            e.attestation[0] ^= 1;
        }
    }));
    assert_control("S20", "S20-E2", rules);
}

#[test]
fn negative_s20_e3() {
    assert_control("S20", "S20-E3", accept_the_nth_choice_failure(0));
}

#[test]
fn negative_s20_e4() {
    assert_control("S20", "S20-E4", accept_the_nth_choice_failure(1));
}

#[test]
fn negative_s20_e5() {
    assert_control("S20", "S20-E5", accept_the_nth_choice_failure(2));
}

#[test]
fn negative_s20_e6() {
    // The Iou the executed proposal issued is not there.
    let mut rules = Rules::default();
    rules.contracts.push(Box::new(|who, list| {
        if who == Who::C {
            list.retain(|c| c.template != "Iou");
        }
    }));
    assert_control("S20", "S20-E6", rules);
}

#[test]
fn negative_s20_e7() {
    // The last submission of the feed is shown with two authorizations.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        let last = batches
            .iter_mut()
            .flat_map(|b| b.entries.iter_mut())
            .filter_map(|e| match &mut e.envelope {
                Envelope::Submission(s) => Some(s),
                _ => None,
            })
            .last();
        if let Some(s) = last
            && s.authorizations.len() == 1
        {
            let again = s.authorizations[0].clone();
            s.authorizations.push(again);
        }
    }));
    assert_control("S20", "S20-E7", rules);
}

#[test]
fn negative_s22_e1() {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if matches!(e.envelope, Envelope::PartyRegistration(_)) {
                    e.outcome = Outcome::Rejected(Reject::Malformed).to_u8();
                }
            }
        }
    }));
    assert_control("S22", "S22-E1", rules);
}

#[test]
fn negative_s22_e2() {
    // One byte more in a revealed signature.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if let Envelope::Submission(s) = &mut e.envelope {
                    for a in s.authorizations.iter_mut() {
                        a.sig.push(0);
                    }
                }
            }
        }
    }));
    assert_control("S22", "S22-E2", rules);
}

#[test]
fn negative_s22_e3() {
    // A flipped byte in every batch attestation.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            if let Some(first) = b.attestation.first_mut() {
                *first ^= 1;
            }
        }
    }));
    assert_control("S22", "S22-E3", rules);
}

#[test]
fn negative_s22_e4() {
    let mut rules = Rules::default();
    rules.health.push(Box::new(|who, h| {
        if who == Who::C {
            h.state_digest[0] ^= 1;
        }
    }));
    assert_control("S22", "S22-E4", rules);
}

#[test]
fn negative_s22_e5() {
    assert_control("S22", "S22-E5", accept_all_with(Reject::CommitmentMismatch));
}

#[test]
fn negative_s22_e6() {
    // The bundle the participant hands out carries a damaged attestation to begin with.
    let mut rules = Rules::default();
    rules.evidence.push(Box::new(|_, ev| {
        if let Some(ev) = ev
            && let Some(last) = ev.attestation.last_mut()
        {
            *last ^= 1;
        }
    }));
    assert_control("S22", "S22-E6", rules);
}

/// Report the entries of `kind` that were refused with `E_ALGORITHM` as accepted.
fn accept_algorithm_refusals(registrations: bool) -> Rules {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(move |batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                let wanted = if registrations {
                    matches!(e.envelope, Envelope::PartyRegistration(_))
                } else {
                    matches!(e.envelope, Envelope::Delegation(_))
                };
                if wanted && e.outcome == code(Reject::Algorithm) {
                    e.outcome = Outcome::Accepted.to_u8();
                }
            }
        }
    }));
    rules
}

#[test]
fn negative_s23_e1() {
    assert_control("S23", "S23-E1", accept_algorithm_refusals(true));
}

#[test]
fn negative_s23_e2() {
    assert_control("S23", "S23-E2", accept_algorithm_refusals(false));
}

#[test]
fn negative_s23_e3() {
    // The ordering service says nothing against the version-1 form.
    let mut rules = Rules::default();
    rules.sealed.push(Box::new(|reply| *reply = Ok(())));
    assert_control("S23", "S23-E3", rules);
}

#[test]
fn negative_s23_e4() {
    let mut rules = Rules::default();
    rules
        .quantum_day
        .push(Box::new(|outcome| *outcome = Outcome::Accepted));
    assert_control("S23", "S23-E4", rules);
}

#[test]
fn negative_s24_e1() {
    assert_control("S24", "S24-E1", accept_all_with(Reject::QuantumDay));
}

#[test]
fn negative_s24_e2() {
    // The batches that hold the quantum-day rejections report another contract-store digest.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            if b.entries
                .iter()
                .any(|e| e.outcome == code(Reject::QuantumDay))
            {
                b.header.state_digest[0] ^= 1;
            }
        }
    }));
    assert_control("S24", "S24-E2", rules);
}

#[test]
fn negative_s24_e3() {
    // The transfer from the post-quantum lane is the one accepted exercise.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if let Envelope::Submission(s) = &e.envelope
                    && matches!(s.command, hw_types::records::Command::Exercise { .. })
                    && e.outcome == Outcome::Accepted.to_u8()
                {
                    e.outcome = Outcome::Rejected(Reject::Malformed).to_u8();
                }
            }
        }
    }));
    assert_control("S24", "S24-E3", rules);
}

#[test]
fn negative_s25_e1() {
    // The status shows one retirement more than was scheduled.
    let mut rules = Rules::default();
    rules.algorithms.push(Box::new(|_, view| {
        if let Some(v) = view
            && !v.quantum_day_effective
        {
            v.retirements.push(("extra".into(), 0, false));
        }
    }));
    assert_control("S25", "S25-E1", rules);
}

#[test]
fn negative_s25_e2() {
    // The refusal of the delegation of the retired algorithm is reported as accepted.
    assert_control(
        "S25",
        "S25-E2",
        accept_quantum_day_refusals_of_delegations(),
    );
}

fn accept_quantum_day_refusals_of_delegations() -> Rules {
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            for e in b.entries.iter_mut() {
                if matches!(e.envelope, Envelope::Delegation(_))
                    && e.outcome == code(Reject::QuantumDay)
                {
                    e.outcome = Outcome::Accepted.to_u8();
                }
            }
        }
    }));
    rules
}

#[test]
fn negative_s25_e3() {
    // The batches that hold a refused submission report another contract-store digest.
    let mut rules = Rules::default();
    rules.batches.push(Box::new(|batches| {
        for b in batches.iter_mut() {
            if b.entries
                .iter()
                .any(|e| e.outcome == code(Reject::QuantumDay))
            {
                b.header.state_digest[0] ^= 1;
            }
        }
    }));
    assert_control("S25", "S25-E3", rules);
}

#[test]
fn negative_s25_e4() {
    // The fourth record of the scenario, the repeat, is reported accepted.
    let calls = Rc::new(Cell::new(0u32));
    let mut rules = Rules::default();
    rules.quantum_day.push(Box::new(move |outcome| {
        calls.set(calls.get() + 1);
        if calls.get() == 4 {
            *outcome = Outcome::Accepted;
        }
    }));
    assert_control("S25", "S25-E4", rules);
}

#[test]
fn negative_s25_e5() {
    // The status denies that the quantum day is effective.
    let mut rules = Rules::default();
    rules.algorithms.push(Box::new(|_, view| {
        if let Some(v) = view {
            v.quantum_day_effective = false;
        }
    }));
    assert_control("S25", "S25-E5", rules);
}
