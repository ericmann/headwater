// SPDX-License-Identifier: Apache-2.0

use clap::Parser;
use hw_cli::client::{LocalParticipant, ParticipantApi, SubmissionView};
use hw_cli::commands::{Cli, Cmd, TreasuryCmd, Waiting, lane_create, party_create};
use hw_cli::multiparty::{
    TreasuryTerms, proposal_choice, submit_multi_party, treasury_create, treasury_propose,
};
use hw_contracts::iou::IouArgs;
use hw_contracts::proposal::Action;
use hw_contracts::treasury::TreasuryArgs;
use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_participant::{InMemoryLink, LaneKind, Participant};
use hw_sequencer::{Clock, Sequencer, TestClock, make_genesis};
use hw_types::config::Config;
use hw_types::ids::{ContractId, PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::{Outcome, Reject};
use std::sync::{Arc, Mutex};

const START: u64 = 6_000_000_000;

struct Rig {
    seq: Arc<Mutex<Sequencer>>,
    clock: Arc<TestClock>,
    config: Config,
    nodes: Vec<Arc<Mutex<Participant>>>,
}

fn entropy(seed: u64) -> hw_participant::Entropy {
    let mut state = seed;
    Box::new(move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *b = ((z ^ (z >> 31)) >> 24) as u8;
        }
    })
}

fn rig(participants: u64) -> Rig {
    let mut config = Config::default();
    config.algs.root = "ml-dsa-65".into();
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(&config, &attestor.public_key(), &seal_keys, vec![], START);
    let clock = Arc::new(TestClock::new(START));
    let seq = Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        clock.clone(),
    )));
    let nodes = (1..=participants)
        .map(|i| {
            Arc::new(Mutex::new(
                Participant::new(
                    Box::new(InMemoryLink::new(seq.clone())),
                    config.clone(),
                    None,
                    clock.clone(),
                    entropy(i),
                )
                .unwrap(),
            ))
        })
        .collect();
    Rig {
        seq,
        clock,
        config,
        nodes,
    }
}

impl Rig {
    fn api(&self, i: usize) -> LocalParticipant {
        LocalParticipant::new(self.nodes[i].clone())
    }

    fn settle(&self) {
        self.seq.lock().unwrap().tick();
        for n in &self.nodes {
            n.lock().unwrap().sync(0).unwrap();
        }
    }
}

/// T, A, B and C, each on its own participant with one Chain lane.
struct Four {
    rig: Rig,
    t: LocalParticipant,
    a: LocalParticipant,
    b: LocalParticipant,
    c: LocalParticipant,
    ids: [PartyId; 4],
}

fn four() -> Four {
    let rig = rig(4);
    let mut apis: Vec<LocalParticipant> = (0..4).map(|i| rig.api(i)).collect();
    let mut out = Vec::new();
    let mut ids = Vec::new();
    for (api, label) in apis.iter_mut().zip(["T", "A", "B", "C"]) {
        let id = party_create(api, label, &mut out).unwrap();
        lane_create(api, id, LaneKind::Chain, 1, &mut out).unwrap();
        ids.push(id);
    }
    rig.settle();
    let mut it = apis.into_iter();
    let (t, a, b, c) = (
        it.next().unwrap(),
        it.next().unwrap(),
        it.next().unwrap(),
        it.next().unwrap(),
    );
    Four {
        rig,
        t,
        a,
        b,
        c,
        ids: [ids[0], ids[1], ids[2], ids[3]],
    }
}

fn uses(api: &mut LocalParticipant, p: PartyId) -> u64 {
    api.lanes(p).unwrap().lanes.iter().map(|l| l.uses).sum()
}

fn done(api: &mut LocalParticipant, sid: SubmissionId) -> Outcome {
    match api.submission(sid).unwrap() {
        SubmissionView::Done { outcome, .. } => outcome,
        SubmissionView::Pending { .. } => panic!("not sequenced"),
    }
}

fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    let mut v = vec!["hw"];
    v.extend_from_slice(args);
    Cli::try_parse_from(v)
}

#[test]
fn parses_every_treasury_subcommand() {
    let p = "http://localhost:7100";
    let id = "ab".repeat(32);
    let member = format!("{id}@{p}");
    let iou = format!("{id}:50");
    let forms: Vec<Vec<&str>> = vec![
        vec![
            "treasury",
            "create",
            "--participant",
            p,
            "--treasury-party",
            &id,
            "--member",
            &member,
            &member,
            "--threshold",
            "2",
            "--label",
            "ops",
        ],
        vec![
            "treasury",
            "create",
            "--participant",
            p,
            "--treasury-party",
            &id,
            "--member",
            &member,
            "--member",
            &member,
            "--threshold",
            "1",
            "--label",
            "ops",
        ],
        vec![
            "treasury",
            "propose",
            "--participant",
            p,
            "--treasury",
            &id,
            "--member",
            &id,
            "--issue-iou",
            &iou,
            "--expires-at",
            "+60000",
        ],
        vec![
            "treasury",
            "approve",
            "--participant",
            p,
            "--proposal",
            &id,
            "--member",
            &id,
        ],
        vec![
            "treasury",
            "execute",
            "--participant",
            p,
            "--proposal",
            &id,
            "--member",
            &id,
        ],
        vec![
            "treasury",
            "expire",
            "--participant",
            p,
            "--proposal",
            &id,
            "--member",
            &id,
        ],
    ];
    for f in &forms {
        let cli = parse(f).unwrap_or_else(|e| panic!("{f:?}: {e}"));
        assert!(matches!(cli.command, Cmd::Treasury { .. }));
    }
    match parse(&forms[0]).unwrap().command {
        Cmd::Treasury {
            cmd: TreasuryCmd::Create { member, .. },
        } => assert_eq!(member.len(), 2),
        other => panic!("{other:?}"),
    }
    assert!(parse(&["treasury", "approve", "--participant", p]).is_err());
}

/// Create a 2-of-3 treasury from T and the members; returns the treasury contract id.
fn create_treasury(f: &mut Four) -> ContractId {
    let mut out = Vec::new();
    let rig = &f.rig;
    let mut pause = || rig.settle();
    let mut waiting = Waiting {
        pause: &mut pause,
        polls: 10,
    };
    let [t, a, b, c] = f.ids;
    let mut co: Vec<(&mut dyn ParticipantApi, PartyId)> =
        vec![(&mut f.a, a), (&mut f.b, b), (&mut f.c, c)];
    treasury_create(
        (&mut f.t, t),
        &mut co,
        &TreasuryTerms {
            threshold: 2,
            label: "ops",
        },
        &f.rig.config,
        f.rig.clock.now_micros(),
        &mut waiting,
        &mut out,
    )
    .unwrap();
    let line = String::from_utf8(out).unwrap();
    assert!(line.starts_with(&Outcome::Accepted.to_string()), "{line}");
    f.t.contracts(Some("Treasury"), None).unwrap()[0].id
}

#[test]
fn four_party_create_consumes_one_link_per_party() {
    let mut f = four();
    create_treasury(&mut f);
    let [t, a, b, c] = f.ids;
    assert_eq!(uses(&mut f.t, t), 1);
    assert_eq!(uses(&mut f.a, a), 1);
    assert_eq!(uses(&mut f.b, b), 1);
    assert_eq!(uses(&mut f.c, c), 1);
    let views = f.c.contracts(Some("Treasury"), Some(c)).unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].signatories.len(), 4);
}

#[test]
fn create_missing_a_member_authorization_is_rejected() {
    let mut f = four();
    let [t, a, b, c] = f.ids;
    let command = Command::Create {
        template: "Treasury".into(),
        args: TreasuryArgs {
            treasury_party: t,
            members: vec![a, b, c],
            threshold: 2,
            label: "ops".into(),
        }
        .to_bytes(),
    };
    let mut co: Vec<(&mut dyn ParticipantApi, PartyId)> = vec![(&mut f.a, a), (&mut f.b, b)];
    let sid = submit_multi_party(
        (&mut f.t, t),
        &mut co,
        &command,
        &f.rig.config,
        f.rig.clock.now_micros(),
        SubmissionId([9; 16]),
    )
    .unwrap();
    f.rig.settle();
    assert_eq!(
        done(&mut f.t, sid),
        Outcome::Rejected(Reject::Authorization)
    );
    assert!(f.t.contracts(Some("Treasury"), None).unwrap().is_empty());
}

/// Propose, two approvals and an execute; returns once the Iou exists.
fn run_proposal(f: &mut Four, treasury: ContractId) {
    let [_, a, b, c] = f.ids;
    let mut out = Vec::new();
    let rig = &f.rig;
    let mut pause = || rig.settle();
    let mut waiting = Waiting {
        pause: &mut pause,
        polls: 10,
    };
    let expires = f.rig.clock.now_micros() + 3_600_000_000;
    treasury_propose(
        &mut f.a,
        a,
        treasury,
        Action::IssueIou {
            owner: c,
            amount: 50,
        },
        expires,
        &mut waiting,
        &mut out,
    )
    .unwrap();
    let proposal =
        |api: &mut LocalParticipant| api.contracts(Some("Proposal"), None).unwrap()[0].id;
    let p = proposal(&mut f.a);
    proposal_choice(&mut f.a, a, p, "Approve", &mut waiting, &mut out).unwrap();
    let p = proposal(&mut f.b);
    proposal_choice(&mut f.b, b, p, "Approve", &mut waiting, &mut out).unwrap();
    let p = proposal(&mut f.b);
    proposal_choice(&mut f.b, b, p, "Execute", &mut waiting, &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.matches(&Outcome::Accepted.to_string()).count(), 4);
}

#[test]
fn propose_approve_approve_execute_issues_iou() {
    let mut f = four();
    let treasury = create_treasury(&mut f);
    run_proposal(&mut f, treasury);
    let [t, _, _, c] = f.ids;
    let want = IouArgs {
        issuer: t,
        owner: c,
        amount: 50,
    }
    .to_bytes();
    let ious = f.c.contracts(Some("Iou"), Some(c)).unwrap();
    assert_eq!(ious.len(), 1);
    assert_eq!(ious[0].args, want);
    assert!(f.a.contracts(Some("Proposal"), None).unwrap().is_empty());
}

#[test]
fn treasury_party_lane_uses_stays_at_one() {
    let mut f = four();
    let treasury = create_treasury(&mut f);
    run_proposal(&mut f, treasury);
    let t = f.ids[0];
    assert_eq!(uses(&mut f.t, t), 1, "T signed only the creation");
}

#[test]
fn co_authorizations_share_submission_id_and_time() {
    let mut f = four();
    let [t, a, b, c] = f.ids;
    let command = Command::Create {
        template: "Treasury".into(),
        args: TreasuryArgs {
            treasury_party: t,
            members: vec![a, b, c],
            threshold: 2,
            label: "ops".into(),
        }
        .to_bytes(),
    };
    let now = f.rig.clock.now_micros();
    let want = SubmissionId([4; 16]);
    let mut co: Vec<(&mut dyn ParticipantApi, PartyId)> =
        vec![(&mut f.a, a), (&mut f.b, b), (&mut f.c, c)];
    let sid =
        submit_multi_party((&mut f.t, t), &mut co, &command, &f.rig.config, now, want).unwrap();
    assert_eq!(sid, want);
    f.rig.settle();
    let batches = f.rig.seq.lock().unwrap().batches_from(1);
    let submission = batches
        .iter()
        .flat_map(|b| b.entries.iter())
        .find_map(|e| match &e.envelope {
            Envelope::Submission(s) if s.submission_id == want => Some(s.clone()),
            _ => None,
        })
        .expect("the submission was sequenced");
    assert_eq!(submission.authorizations.len(), 4);
    assert_eq!(
        submission.max_sequencing_time,
        now + f.rig.config.submit.max_sequencing_ms * 1000
    );
    assert_eq!(done(&mut f.t, want), Outcome::Accepted);
}
