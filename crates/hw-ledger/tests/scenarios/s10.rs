// SPDX-License-Identifier: Apache-2.0

use crate::harness::Harness;
use crate::s8::{Actor, actor, install_governance, notice_micros, quantum_day};
use crate::transcript::Transcript;
use hw_contracts::iou::IouArgs;
use hw_contracts::proposal::{Action, MemberArg};
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_crypto::registry::{lane_scheme, root_scheme};
use hw_ledger::build::{DelegationParams, StaticSigner, id_of, new_delegation, new_submission};
use hw_types::alg::AlgId;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, DelegationKind, Envelope, Scope};
use hw_types::reject::{Outcome, Reject};

fn find(h: &Harness, template: &str) -> ContractId {
    *h.ordering
        .contracts
        .iter()
        .find(|(_, c)| c.template == template)
        .map(|(id, _)| id)
        .expect("contract")
}

fn exercise(id: ContractId, choice: &str, args: Vec<u8>) -> Command {
    Command::Exercise {
        contract_id: id,
        choice: choice.into(),
        args,
    }
}

fn member(m: PartyId) -> Vec<u8> {
    MemberArg { member: m }.to_bytes()
}

/// A static lane on `ml-dsa-44` for the actor, as the only lane left after a quantum day.
fn static_lane(h: &mut Harness, who: &Actor, nonce: u8) -> StaticSigner {
    let alg = AlgId::MlDsa44;
    let sc = lane_scheme(alg).expect("ml-dsa-44 lane");
    let mut cand = [nonce; 32];
    let keys = loop {
        if let Some(k) = sc.keypair_from_bytes(&cand) {
            break k;
        }
        cand[0] = cand[0].wrapping_add(1);
    };
    let scheme = root_scheme(AlgId::MlDsa65).expect("ml-dsa-65");
    let d = new_delegation(
        scheme,
        &who.keys,
        DelegationParams {
            party: who.id,
            domain: h.ordering.domain,
            kind: DelegationKind::Static {
                alg: alg.to_u8(),
                pk: keys.pk.clone(),
            },
            scope: Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: 100,
            supersedes: None,
            nonce: [nonce; 16],
        },
    );
    let signer = StaticSigner {
        alg,
        keys,
        party: who.id,
        delegation_id: id_of(&d),
    };
    let s = h.run_one(Envelope::Delegation(d));
    assert_eq!(s.outcome, Outcome::Accepted);
    signer
}

/// Which lane an actor signs with.
enum Lane<'a> {
    Chain(&'a mut Actor),
    Static(&'a StaticSigner),
}

impl Lane<'_> {
    fn authorize(
        &mut self,
        h: &Harness,
        sid: &SubmissionId,
        max: u64,
        c: &Command,
    ) -> Authorization {
        match self {
            Lane::Chain(a) => a.signer.authorize(&h.ordering.domain, sid, max, c),
            Lane::Static(s) => s.authorize(&h.ordering.domain, sid, max, c),
        }
    }
}

fn send(
    h: &mut Harness,
    tx: &Transcript,
    tag: &mut u8,
    what: &str,
    command: Command,
    mut lanes: Vec<Lane<'_>>,
) -> Outcome {
    *tag += 1;
    let sid = SubmissionId([*tag; 16]);
    let max = h.now + 10_000_000;
    let auths: Vec<Authorization> = lanes
        .iter_mut()
        .map(|l| l.authorize(h, &sid, max, &command))
        .collect();
    tx.submit(h.now, &format!("{what} authorizations={}", auths.len()));
    let s = h.run_one(Envelope::Submission(new_submission(
        h.ordering.domain,
        sid,
        max,
        command,
        auths,
    )));
    tx.outcome(s.record_time, s.outcome, s.batch);
    s.outcome
}

fn lane_uses(h: &Harness, party: PartyId) -> u64 {
    h.ordering
        .lanes
        .values()
        .filter(|l| l.delegation.party == party)
        .map(|l| l.state.uses)
        .sum()
}

const ACCEPTED: Outcome = Outcome::Accepted;
const FAILED: Outcome = Outcome::Rejected(Reject::ChoiceFailed);

#[test]
fn scenario_s10_two_of_three_without_threshold_signatures() {
    let tx = Transcript::new("S10");
    let mut h = Harness::new();
    let gov = install_governance(&mut h);
    let mut t = actor(&mut h, &tx, "T", 1);
    let mut a = actor(&mut h, &tx, "A", 2);
    let mut b = actor(&mut h, &tx, "B", 3);
    let mut c = actor(&mut h, &tx, "C", 4);
    let mut tag = 0u8;

    let create = Command::Create {
        template: "Treasury".into(),
        args: TreasuryArgs {
            treasury_party: t.id,
            members: vec![a.id, b.id, c.id],
            threshold: 2,
            label: "ops".into(),
        }
        .to_bytes(),
    };
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Treasury.Create",
        create,
        vec![
            Lane::Chain(&mut t),
            Lane::Chain(&mut a),
            Lane::Chain(&mut b),
            Lane::Chain(&mut c),
        ],
    );
    tx.expect(o == ACCEPTED, "one submission creates the Treasury");
    let treasury = find(&h, "Treasury");
    for (n, p) in [("T", t.id), ("A", a.id), ("B", b.id), ("C", c.id)] {
        tx.expect(lane_uses(&h, p) == 1, &format!("one link consumed for {n}"));
    }

    // First proposal: two of three.
    h.advance(1_000_000);
    let propose = |h: &Harness, who: PartyId, owner: PartyId, expires: u64| {
        let _ = h;
        exercise(
            treasury,
            "Propose",
            ProposeArgs {
                member: who,
                action: Action::IssueIou { owner, amount: 50 },
                expires_at: expires,
            }
            .to_bytes(),
        )
    };
    let expires = h.now + 3_600_000_000;
    let cmd = propose(&h, a.id, c.id, expires);
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Treasury.Propose",
        cmd,
        vec![Lane::Chain(&mut a)],
    );
    tx.expect(o == ACCEPTED, "A proposes");
    let p = find(&h, "Proposal");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Approve A",
        exercise(p, "Approve", member(a.id)),
        vec![Lane::Chain(&mut a)],
    );
    tx.expect(o == ACCEPTED, "A approves");
    let p = find(&h, "Proposal");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Execute A",
        exercise(p, "Execute", member(a.id)),
        vec![Lane::Chain(&mut a)],
    );
    tx.expect(o == FAILED, "Execute with one approval is E_CHOICE_FAILED");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Approve A again",
        exercise(p, "Approve", member(a.id)),
        vec![Lane::Chain(&mut a)],
    );
    tx.expect(o == FAILED, "a second approval by A is E_CHOICE_FAILED");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Approve B",
        exercise(p, "Approve", member(b.id)),
        vec![Lane::Chain(&mut b)],
    );
    tx.expect(o == ACCEPTED, "B approves");
    let p = find(&h, "Proposal");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Execute B",
        exercise(p, "Execute", member(b.id)),
        vec![Lane::Chain(&mut b)],
    );
    tx.expect(o == ACCEPTED, "B executes");
    let want = IouArgs {
        issuer: t.id,
        owner: c.id,
        amount: 50,
    }
    .to_bytes();
    tx.expect(
        h.ordering
            .contracts
            .values()
            .any(|k| k.template == "Iou" && k.args == want),
        "Iou { issuer: T, owner: C, amount: 50 } is active",
    );
    tx.expect(
        lane_uses(&h, t.id) == 1,
        "T signed nothing after the Treasury",
    );
    tx.measured("T_lane_uses", lane_uses(&h, t.id));

    // Second proposal: expires.
    let expires = h.now + 5_000_000;
    let cmd = propose(&h, a.id, c.id, expires);
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Treasury.Propose #2",
        cmd,
        vec![Lane::Chain(&mut a)],
    );
    tx.expect(o == ACCEPTED, "A proposes again");
    let p = find(&h, "Proposal");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Approve A #2",
        exercise(p, "Approve", member(a.id)),
        vec![Lane::Chain(&mut a)],
    );
    tx.expect(o == ACCEPTED, "A approves the second proposal");
    h.advance(6_000_000);
    let p = find(&h, "Proposal");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Approve C #2",
        exercise(p, "Approve", member(c.id)),
        vec![Lane::Chain(&mut c)],
    );
    tx.expect(o == ACCEPTED, "Approve has no deadline");
    let p = find(&h, "Proposal");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Execute C #2",
        exercise(p, "Execute", member(c.id)),
        vec![Lane::Chain(&mut c)],
    );
    tx.expect(o == FAILED, "Execute past expires_at is E_CHOICE_FAILED");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Expire A #2",
        exercise(p, "Expire", member(a.id)),
        vec![Lane::Chain(&mut a)],
    );
    tx.expect(o == ACCEPTED, "Expire is accepted");
    tx.expect(
        !h.ordering
            .contracts
            .values()
            .any(|k| k.template == "Proposal"),
        "the expired Proposal is archived",
    );

    // A quantum day, then the same flow on Static lanes.
    h.advance(1_000_000);
    let effective = h.now + notice_micros(&h) + 1_000_000;
    let q = quantum_day(&h, &gov, &[0, 2], effective, 1);
    tx.submit(h.now, "QuantumDay approvals=2");
    let s = h.run_one(Envelope::QuantumDay(q));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(s.outcome == ACCEPTED, "the quantum day is scheduled");
    h.advance(effective - h.now + 1_000_000);
    let sa = static_lane(&mut h, &a, 61);
    let sb = static_lane(&mut h, &b, 62);

    let expires = h.now + 3_600_000_000;
    let cmd = propose(&h, a.id, c.id, expires);
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Treasury.Propose static",
        cmd,
        vec![Lane::Static(&sa)],
    );
    tx.expect(o == ACCEPTED, "A proposes on a Static lane");
    let p = find(&h, "Proposal");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Approve A static",
        exercise(p, "Approve", member(a.id)),
        vec![Lane::Static(&sa)],
    );
    tx.expect(o == ACCEPTED, "A approves on a Static lane");
    let p = find(&h, "Proposal");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Approve B static",
        exercise(p, "Approve", member(b.id)),
        vec![Lane::Static(&sb)],
    );
    tx.expect(o == ACCEPTED, "B approves on a Static lane");
    let p = find(&h, "Proposal");
    let o = send(
        &mut h,
        &tx,
        &mut tag,
        "Proposal.Execute B static",
        exercise(p, "Execute", member(b.id)),
        vec![Lane::Static(&sb)],
    );
    tx.expect(o == ACCEPTED, "B executes on a Static lane");
    tx.expect(
        find(&h, "Treasury") == treasury,
        "the Treasury keeps its contract id across the quantum day",
    );

    // No threshold, MPC or aggregate signature primitive is linked.
    let lock = include_str!("../../../../Cargo.lock");
    let banned = [
        "threshold_crypto",
        "frost-core",
        "frost-ed25519",
        "frost-secp256k1",
        "musig2",
        "blsttc",
        "bls12_381",
        "bls-signatures",
        "blst",
        "vsss-rs",
        "gennaro-dkg",
        "multi-party-ecdsa",
        "synedrion",
        "tss-esapi",
    ];
    let found: Vec<&str> = banned
        .iter()
        .copied()
        .filter(|n| lock.contains(&format!("name = \"{n}\"")))
        .collect();
    tx.measured("threshold_crates_linked", found.len());
    tx.expect(
        found.is_empty(),
        "no threshold, MPC or aggregate signature crate is linked",
    );
    tx.expect(
        h.digests()
            .iter()
            .all(|d| *d == hw_ledger::state_digest(&h.ordering)),
        "all replicas agree with the ordering service",
    );
}
