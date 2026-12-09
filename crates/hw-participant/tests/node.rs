// SPDX-License-Identifier: Apache-2.0

use hw_crypto::mldsa::MlDsa65Attestor;
use hw_crypto::registry::seal;
use hw_crypto::traits::Attestor;
use hw_ledger::Applier;
use hw_ledger::State;
use hw_ledger::build::{new_registration, new_submission};
use hw_ledger::evidence::verify_evidence;
use hw_participant::{InMemoryLink, NodeError, Participant, SequencerLink, SubmissionStatus};
use hw_sequencer::{Sequencer, TestClock, make_genesis};
use hw_types::batch::Batch;
use hw_types::config::Config;
use hw_types::ids::{PartyId, SubmissionId};
use hw_types::records::{Command, Envelope};
use hw_types::reject::Outcome;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

const START: u64 = 2_000_000;

fn config() -> Config {
    let mut c = Config::default();
    // ML-DSA-65 roots keep the tests fast; the algorithm is a configuration choice.
    c.algs.root = "ml-dsa-65".into();
    c
}

fn sequencer(config: &Config) -> Arc<Mutex<Sequencer>> {
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(config, &attestor.public_key(), &seal_keys, vec![], START);
    Arc::new(Mutex::new(Sequencer::new(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        Arc::new(TestClock::new(START)),
    )))
}

fn entropy(start: u8) -> hw_participant::Entropy {
    let mut n = start;
    Box::new(move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            n = n.wrapping_mul(31).wrapping_add(7);
            *b = n;
        }
    })
}

fn node_with(
    link: Box<dyn SequencerLink>,
    config: Config,
    dir: Option<std::path::PathBuf>,
    seed: u8,
) -> Participant {
    Participant::new(
        link,
        config,
        dir,
        Arc::new(TestClock::new(START)),
        entropy(seed),
    )
    .unwrap()
}

fn node(seq: &Arc<Mutex<Sequencer>>, seed: u8) -> Participant {
    node_with(
        Box::new(InMemoryLink::new(seq.clone())),
        config(),
        None,
        seed,
    )
}

fn tick(seq: &Arc<Mutex<Sequencer>>) {
    seq.lock().unwrap().tick().unwrap();
}

#[test]
fn create_party_registers_and_is_accepted_after_sync() {
    let seq = sequencer(&config());
    let mut a = node(&seq, 1);
    let id = a.create_party("A").unwrap();
    let before = a.party_status(&id);
    assert!(!before.registered);
    assert_eq!(before.outcome, None);
    tick(&seq);
    assert_eq!(a.sync(0).unwrap(), 1);
    let after = a.party_status(&id);
    assert!(after.registered);
    assert_eq!(after.outcome, Some(Outcome::Accepted));
    assert_eq!(a.height(), 1);
}

#[test]
fn root_signature_count_is_one_after_registration() {
    let seq = sequencer(&config());
    let mut a = node(&seq, 1);
    let id = a.create_party("A").unwrap();
    assert_eq!(a.root_signature_count(&id), 1);
    assert_eq!(a.party_status(&id).root_signatures, 1);
    assert_eq!(a.root_signature_count(&PartyId([0; 32])), 0);
}

#[test]
fn three_participants_reach_the_same_state_digest() {
    let seq = sequencer(&config());
    let mut nodes = [node(&seq, 1), node(&seq, 2), node(&seq, 3)];
    for (i, n) in nodes.iter_mut().enumerate() {
        n.create_party(&format!("p{i}")).unwrap();
    }
    tick(&seq);
    for n in &mut nodes {
        n.sync(0).unwrap();
    }
    let digests: Vec<_> = nodes.iter().map(|n| n.health()).collect();
    assert_eq!(digests[0], digests[1]);
    assert_eq!(digests[1], digests[2]);
    assert_eq!(digests[0].0, 1);
    assert_eq!(nodes[0].state().parties.len(), 3);
}

#[test]
fn sync_indexes_submissions_with_outcome_and_height() {
    let seq = sequencer(&config());
    let mut a = node(&seq, 1);
    let id = a.create_party("A").unwrap();
    tick(&seq);
    a.sync(0).unwrap();
    // A submission whose authorization names no lane: sequenced, then rejected.
    let sid = SubmissionId([9; 16]);
    let sub = new_submission(
        a.state().domain,
        sid,
        u64::MAX,
        Command::Create {
            template: "Iou".into(),
            args: vec![],
        },
        vec![hw_types::records::Authorization {
            party: id,
            delegation_id: hw_types::ids::DelegationId([1; 32]),
            index: 1,
            pk: vec![],
            c_next: [0; 32],
            sig: vec![],
        }],
    );
    assert_eq!(a.submission(&sid), SubmissionStatus::Pending);
    a.submit_envelope(&Envelope::Submission(sub)).unwrap();
    tick(&seq);
    a.sync(0).unwrap();
    match a.submission(&sid) {
        SubmissionStatus::Done {
            record_time,
            outcome,
            height,
        } => {
            assert!(record_time >= START);
            assert_eq!(
                outcome,
                Outcome::Rejected(hw_types::reject::Reject::UnknownDelegation)
            );
            assert_eq!(height, 2);
        }
        other => panic!("{other:?}"),
    }
}

/// Flips one bit in every batch it hands out.
struct TamperLink(InMemoryLink);

impl SequencerLink for TamperLink {
    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        self.0.genesis()
    }
    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        self.0.submit(body, sealed)
    }
    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<Batch>, String> {
        let mut bs = self.0.batches(from, wait_ms)?;
        for b in &mut bs {
            b.entries[0].outcome ^= 1;
        }
        Ok(bs)
    }
}

#[test]
fn tampered_batch_stops_the_participant_with_divergence() {
    let seq = sequencer(&config());
    let mut a = node_with(
        Box::new(TamperLink(InMemoryLink::new(seq.clone()))),
        config(),
        None,
        1,
    );
    a.create_party("A").unwrap();
    tick(&seq);
    let err = a.sync(0).unwrap_err();
    assert!(matches!(err, NodeError::Divergence(_)), "{err:?}");
    assert_eq!(a.height(), 0);
    // It refuses all further work.
    assert!(matches!(a.sync(0), Err(NodeError::Halted(_))));
    assert!(matches!(a.create_party("B"), Err(NodeError::Halted(_))));
}

#[test]
fn keystore_files_are_mode_0600() {
    let seq = sequencer(&config());
    let dir = tempfile::tempdir().unwrap();
    let mut a = node_with(
        Box::new(InMemoryLink::new(seq.clone())),
        config(),
        Some(dir.path().to_path_buf()),
        1,
    );
    let id = a.create_party("A").unwrap();
    let path = dir
        .path()
        .join("keystore")
        .join(format!("root-{}.key", id.to_hex()));
    let meta = std::fs::metadata(&path).unwrap();
    assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    // The file holds the algorithm byte and the seed, and reloads.
    assert_eq!(meta.len(), 1 + 32);
    let again = node_with(
        Box::new(InMemoryLink::new(seq.clone())),
        config(),
        Some(dir.path().to_path_buf()),
        2,
    );
    assert!(again.keystore().root(&id).is_some());
}

/// Records whether each submission was sealed.
struct RecordingLink {
    inner: InMemoryLink,
    flags: Arc<Mutex<Vec<bool>>>,
}

impl SequencerLink for RecordingLink {
    fn genesis(&mut self) -> Result<Vec<u8>, String> {
        self.inner.genesis()
    }
    fn submit(&mut self, body: &[u8], sealed: bool) -> Result<[u8; 16], String> {
        self.flags.lock().unwrap().push(sealed);
        self.inner.submit(body, sealed)
    }
    fn batches(&mut self, from: u64, wait_ms: u64) -> Result<Vec<Batch>, String> {
        self.inner.batches(from, wait_ms)
    }
}

fn recording(seq: &Arc<Mutex<Sequencer>>, sealed: bool) -> (Participant, Arc<Mutex<Vec<bool>>>) {
    let mut c = config();
    c.submit.sealed = sealed;
    let flags = Arc::new(Mutex::new(Vec::new()));
    let link = RecordingLink {
        inner: InMemoryLink::new(seq.clone()),
        flags: flags.clone(),
    };
    (node_with(Box::new(link), c, None, 1), flags)
}

#[test]
fn sealed_submission_is_accepted_when_submit_sealed_is_true() {
    let seq = sequencer(&config());
    let (mut a, flags) = recording(&seq, true);
    let id = a.create_party("A").unwrap();
    assert_eq!(*flags.lock().unwrap(), vec![true]);
    tick(&seq);
    a.sync(0).unwrap();
    assert!(a.party_status(&id).registered);
}

#[test]
fn unsealed_submission_is_sent_plain_when_false() {
    let seq = sequencer(&config());
    let (mut a, flags) = recording(&seq, false);
    let id = a.create_party("A").unwrap();
    assert_eq!(*flags.lock().unwrap(), vec![false]);
    tick(&seq);
    a.sync(0).unwrap();
    assert!(a.party_status(&id).registered);
}

#[test]
fn evidence_for_indexed_submission_verifies() {
    let seq = sequencer(&config());
    let mut a = node(&seq, 1);
    let id = a.create_party("A").unwrap();
    tick(&seq);
    a.sync(0).unwrap();
    let sid = SubmissionId([4; 16]);
    let sub = new_submission(
        a.state().domain,
        sid,
        u64::MAX,
        Command::Create {
            template: "Iou".into(),
            args: vec![],
        },
        vec![hw_types::records::Authorization {
            party: id,
            delegation_id: hw_types::ids::DelegationId([1; 32]),
            index: 1,
            pk: vec![],
            c_next: [0; 32],
            sig: vec![],
        }],
    );
    // Another envelope in the same batch, so the entry index is not zero.
    a.submit_envelope(&Envelope::PartyRegistration({
        let scheme = hw_crypto::registry::root_scheme(hw_types::alg::AlgId::MlDsa65).unwrap();
        let keys = scheme.keygen(&vec![9; scheme.seed_len()]).unwrap();
        new_registration(scheme, &keys, "other")
    }))
    .unwrap();
    a.submit_envelope(&Envelope::Submission(sub)).unwrap();
    tick(&seq);
    a.sync(0).unwrap();
    let ev = a.evidence(&sid).unwrap();
    assert_eq!(ev.index, 1);
    let pk = MlDsa65Attestor::from_seed(&[5; 32]).public_key();
    assert_eq!(
        verify_evidence(&ev, hw_types::alg::V1_ORDERING, &pk),
        Ok(())
    );
    assert!(a.evidence(&SubmissionId([0; 16])).is_none());
}

/// A root-keyed test party with one Chain lane, driven through the node.
struct Holder {
    id: PartyId,
    signer: hw_ledger::build::ChainSigner,
}

fn holder(a: &mut Participant, seed: u8) -> Holder {
    use hw_ledger::build::{
        ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, party_of,
    };
    use hw_types::alg::AlgId;
    let scheme = hw_crypto::registry::root_scheme(AlgId::MlDsa65).unwrap();
    let keys = scheme.keygen(&vec![seed; scheme.seed_len()]).unwrap();
    let id = party_of(scheme, &keys);
    a.submit_envelope(&Envelope::PartyRegistration(new_registration(
        scheme, &keys, "h",
    )))
    .unwrap();
    let lane_seed = [seed.wrapping_add(80); 32];
    let d = new_delegation(
        scheme,
        &keys,
        DelegationParams {
            party: id,
            domain: a.state().domain,
            kind: hw_types::records::DelegationKind::Chain {
                alg: AlgId::Ed25519.to_u8(),
                c1: first_commitment(AlgId::Ed25519, &lane_seed),
            },
            scope: hw_types::records::Scope {
                templates: vec![],
                max_amount: None,
            },
            not_before: 0,
            not_after: u64::MAX,
            max_uses: 10,
            supersedes: None,
            nonce: [seed; 16],
        },
    );
    let lane = id_of(&d);
    a.submit_envelope(&Envelope::Delegation(d)).unwrap();
    Holder {
        id,
        signer: ChainSigner::new(AlgId::Ed25519, lane_seed, id, lane),
    }
}

fn create_iou(a: &mut Participant, issuer: &mut Holder, owner: PartyId, tag: u8) {
    let args = hw_contracts::iou::IouArgs {
        issuer: issuer.id,
        owner,
        amount: 10,
    }
    .to_bytes();
    let command = Command::Create {
        template: "Iou".into(),
        args,
    };
    let sid = SubmissionId([tag; 16]);
    let auth = issuer
        .signer
        .authorize(&a.state().domain, &sid, u64::MAX, &command);
    let sub = new_submission(a.state().domain, sid, u64::MAX, command, vec![auth]);
    a.submit_envelope(&Envelope::Submission(sub)).unwrap();
}

#[test]
fn contracts_filter_by_template_and_party() {
    let seq = sequencer(&config());
    let mut a = node(&seq, 1);
    let mut h1 = holder(&mut a, 11);
    let mut h2 = holder(&mut a, 12);
    tick(&seq);
    a.sync(0).unwrap();
    let outsider = PartyId([0xEE; 32]);
    create_iou(&mut a, &mut h1, h2.id, 1); // issuer h1, owner h2
    create_iou(&mut a, &mut h2, outsider, 2); // issuer h2, owner outsider
    tick(&seq);
    a.sync(0).unwrap();
    assert_eq!(a.contracts(None, None).len(), 2);
    assert_eq!(a.contracts(Some("Iou"), None).len(), 2);
    assert!(a.contracts(Some("Treasury"), None).is_empty());
    // h2 is the owner of the first and the issuer of the second.
    assert_eq!(a.contracts(None, Some(h2.id)).len(), 2);
    let only_h1 = a.contracts(None, Some(h1.id));
    assert_eq!(only_h1.len(), 1);
    assert!(only_h1[0].signatories.contains(&h1.id));
    let only_out = a.contracts(Some("Iou"), Some(outsider));
    assert_eq!(only_out.len(), 1);
    assert!(only_out[0].signatories.contains(&h2.id));
    assert!(a.contracts(None, Some(PartyId([0xAB; 32]))).is_empty());
}

/// A ledger that accepts everything and keeps no state: its digest is a constant.
struct AcceptAll;

impl Applier for AcceptAll {
    fn apply(&self, _state: &mut State, _record_time: u64, _envelope: &Envelope) -> Outcome {
        Outcome::Accepted
    }

    fn state_digest(&self, _state: &State) -> [u8; 32] {
        [9; 32]
    }
}

/// A sequencer that runs `AcceptAll`, with one batch holding a registration no party
/// signed validly: the canonical ledger rejects it, the installed one accepts it.
fn sabotaged_sequencer(config: &Config) -> Arc<Mutex<Sequencer>> {
    let attestor = MlDsa65Attestor::from_seed(&[5; 32]);
    let seal_keys = seal().keygen(&[7; 96]);
    let genesis = make_genesis(config, &attestor.public_key(), &seal_keys, vec![], START);
    let seq = Arc::new(Mutex::new(Sequencer::with_applier(
        genesis,
        config.clone(),
        Box::new(MlDsa65Attestor::from_seed(&[5; 32])),
        seal_keys,
        Arc::new(TestClock::new(START)),
        Arc::new(AcceptAll),
    )));
    let forged = hw_types::records::PartyRegistration {
        root_alg: 1,
        root_pk: vec![1; 8],
        label: "forged".into(),
        self_sig: vec![2; 8],
    };
    seq.lock()
        .unwrap()
        .submit_bytes(
            &hw_types::canon::to_bytes(&Envelope::PartyRegistration(forged)),
            false,
        )
        .unwrap();
    tick(&seq);
    seq
}

fn node_applier(
    seq: &Arc<Mutex<Sequencer>>,
    dir: Option<std::path::PathBuf>,
    applier: Arc<dyn Applier>,
) -> Result<Participant, NodeError> {
    Participant::with_applier(
        Box::new(InMemoryLink::new(seq.clone())),
        config(),
        dir,
        Arc::new(TestClock::new(START)),
        entropy(1),
        applier,
    )
}

#[test]
fn participant_replays_with_the_installed_applier() {
    let seq = sabotaged_sequencer(&config());
    let dir = tempfile::tempdir().unwrap();
    let mut a = node_applier(&seq, Some(dir.path().to_path_buf()), Arc::new(AcceptAll)).unwrap();
    assert_eq!(a.sync(0).unwrap(), 1);
    assert_eq!(a.health(), (1, [9; 32]));
    // A restart replays batches.log through the same applier.
    drop(a);
    let again = node_applier(&seq, Some(dir.path().to_path_buf()), Arc::new(AcceptAll)).unwrap();
    assert_eq!(again.health(), (1, [9; 32]));
}

#[test]
fn participant_with_the_canonical_applier_rejects_a_sabotaged_batch() {
    let seq = sabotaged_sequencer(&config());
    let mut a = node(&seq, 1);
    let err = a.sync(0).unwrap_err();
    assert!(matches!(err, NodeError::Divergence(_)), "{err:?}");
    assert_eq!(a.height(), 0);
    // The stored log is judged the same way: a canonical participant cannot replay
    // what an AcceptAll one kept.
    let dir = tempfile::tempdir().unwrap();
    let mut b = node_applier(&seq, Some(dir.path().to_path_buf()), Arc::new(AcceptAll)).unwrap();
    b.sync(0).unwrap();
    drop(b);
    let canonical = Participant::new(
        Box::new(InMemoryLink::new(seq.clone())),
        config(),
        Some(dir.path().to_path_buf()),
        Arc::new(TestClock::new(START)),
        entropy(1),
    );
    assert!(
        matches!(canonical, Err(NodeError::Divergence(_))),
        "{:?}",
        canonical.err()
    );
}
