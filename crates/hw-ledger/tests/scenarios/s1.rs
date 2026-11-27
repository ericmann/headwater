// SPDX-License-Identifier: Apache-2.0

use crate::harness::{CountingRoot, Harness, iou_args};
use crate::transcript::Transcript;
use hw_crypto::registry::root_scheme;
use hw_crypto::traits::{KeyPair, RootScheme};
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_registration,
    new_submission, party_of,
};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::ids::{DelegationId, PartyId, SubmissionId};
use hw_types::records::{Authorization, Command, DelegationKind, Envelope, Scope};
use hw_types::reject::Outcome;

/// Everything S2 and later scenarios need from a finished S1.
pub struct World {
    pub a: PartyId,
    pub b: PartyId,
    pub root: CountingRoot,
    pub root_keys: KeyPair,
    pub lane: DelegationId,
    pub signer: ChainSigner,
    pub create: Envelope,
    pub create_auth: Authorization,
}

pub const LANE_ALG: AlgId = AlgId::P256;
pub const LANE_SEED: [u8; 32] = [21; 32];

pub fn root_alg() -> AlgId {
    AlgId::from_name(&Config::default().algs.root).expect("default root algorithm")
}

pub fn lane_params(
    a: &PartyId,
    h: &Harness,
    not_before: u64,
    not_after: u64,
    nonce: u8,
    seed: [u8; 32],
) -> DelegationParams {
    DelegationParams {
        party: *a,
        domain: h.ordering.domain,
        kind: DelegationKind::Chain {
            alg: LANE_ALG.to_u8(),
            c1: first_commitment(LANE_ALG, &seed),
        },
        scope: Scope {
            templates: vec![],
            max_amount: None,
        },
        not_before,
        not_after,
        max_uses: 100,
        supersedes: None,
        nonce: [nonce; 16],
    }
}

/// Register A, delegate one `Chain` lane, create `Iou { A, B, 100 }`.
pub fn setup(h: &mut Harness, tx: &Transcript) -> World {
    let root = CountingRoot::new(root_scheme(root_alg()).expect("root scheme"));
    let root_keys = root
        .keygen(&vec![1; root.seed_len()])
        .expect("root keypair");
    let a = party_of(&root, &root_keys);

    // B is registered with a root of its own; its signatures are not counted.
    let b_scheme = root_scheme(AlgId::MlDsa65).expect("ml-dsa-65");
    let b_keys = b_scheme
        .keygen(&vec![2; b_scheme.seed_len()])
        .expect("b keypair");
    let b = party_of(b_scheme, &b_keys);

    let reg = new_registration(&root, &root_keys, "A");
    tx.submit(h.now, "PartyRegistration party=A");
    let s = h.run_one(Envelope::PartyRegistration(reg));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(s.outcome == Outcome::Accepted, "registration accepted");

    let reg_b = new_registration(b_scheme, &b_keys, "B");
    let s = h.run_one(Envelope::PartyRegistration(reg_b));
    assert_eq!(s.outcome, Outcome::Accepted);

    let d = new_delegation(
        &root,
        &root_keys,
        lane_params(&a, h, 0, u64::MAX, 1, LANE_SEED),
    );
    let lane = id_of(&d);
    tx.submit(h.now, "Delegation party=A kind=Chain");
    let s = h.run_one(Envelope::Delegation(d));
    tx.outcome(s.record_time, s.outcome, s.batch);
    tx.expect(s.outcome == Outcome::Accepted, "delegation accepted");

    let mut signer = ChainSigner::new(LANE_ALG, LANE_SEED, a, lane);
    let command = Command::Create {
        template: "Iou".into(),
        args: iou_args(&a, &b, 100),
    };
    let sid = SubmissionId([1; 16]);
    let max_seq = h.now + 10_000_000;
    let auth = signer.authorize(&h.ordering.domain, &sid, max_seq, &command);
    let create = Envelope::Submission(new_submission(
        h.ordering.domain,
        sid,
        max_seq,
        command,
        vec![auth.clone()],
    ));
    tx.submit(h.now, "Iou.Create party=A lane=1 index=1");
    let create_result = h.run_one(create.clone());
    tx.outcome(
        create_result.record_time,
        create_result.outcome,
        create_result.batch,
    );
    tx.expect(
        create_result.outcome == Outcome::Accepted,
        "create accepted",
    );

    World {
        a,
        b,
        root,
        root_keys,
        lane,
        signer,
        create,
        create_auth: auth,
    }
}

#[test]
fn scenario_s1_register_delegate_transact() {
    let tx = Transcript::new("S1");
    let mut h = Harness::new();
    let w = setup(&mut h, &tx);

    let revealed = w.create_auth.pk.len() + w.create_auth.sig.len() + w.create_auth.c_next.len();
    tx.measured(
        "revealed_key_signature_next_commitment_bytes",
        format!(
            "{} ({} + {} + {})",
            revealed,
            w.create_auth.pk.len(),
            w.create_auth.sig.len(),
            w.create_auth.c_next.len()
        ),
    );
    tx.measured(
        "canonical_authorization_bytes",
        to_bytes(&w.create_auth).len(),
    );
    tx.expect(
        revealed == 129,
        "revealed key, signature and commitment total 129 bytes",
    );

    let d = h.digests();
    tx.measured("state_digest_a", hw_types::hexfmt::encode(&d[0]));
    tx.measured("state_digest_b", hw_types::hexfmt::encode(&d[1]));
    tx.measured("state_digest_c", hw_types::hexfmt::encode(&d[2]));
    tx.expect(
        d[0] == d[1] && d[1] == d[2],
        "participants a, b and c report the same state_digest",
    );

    tx.measured("root_signatures", w.root.signatures());
    tx.expect(
        w.root.signatures() == 2,
        "the root key signed exactly twice",
    );
    tx.expect(
        root_alg() == AlgId::SlhDsaSha2_128s,
        "the root algorithm is the default",
    );
}
