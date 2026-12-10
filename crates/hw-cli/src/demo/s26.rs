// SPDX-License-Identifier: Apache-2.0

//! S26: a tributary on one profile, a confluence on another (`docs/scenarios.md`, PROTO
//! 14.2 and 16). Each domain chooses its own algorithms, and a link carries what the other
//! needs to check evidence. A party's root does not travel to a domain that does not
//! accept its algorithm: this is a limitation, shown as one.

use super::env::{Located, Who};
use super::net_env::{
    Domain, NetEnv, evidence, id_of, issue, last_entry, on, send_bytes, submission_id,
    submit_and_read,
};
use super::transcript::{Transcript, known_root_limitation_title};
use super::{Run, Scenario, Topology};
use crate::client::CommandRequest;
use crate::governance::domain_link_record_any;
use hw_ledger::build::{assign_command, unassign_command};
use hw_ledger::evidence::verify_evidence;
use hw_ledger::hashes::party_id;
use hw_participant::{LaneKind, LaneRequest};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::ids::{DelegationId, PartyId};
use hw_types::records::{Command, Envelope, Inbound};
use hw_types::reject::{Outcome, Reject};

pub const ID: &str = "S26";
pub const TITLE: &str = known_root_limitation_title();
pub const SETTINGS: &str = "";
/// What each domain sets for itself, as `deploy/scenarios/S26.compose.yaml` does for its
/// sequencer; a domain not named here (`bank`) keeps the defaults, a version-1 genesis.
pub const DOMAIN_SETTINGS: &[(&str, &[&str])] = &[
    (
        "coop",
        &[
            "HW_GENESIS_VERSION=2",
            "HW_GENESIS_ROOT_ALGS=ml-dsa-87",
            "HW_GENESIS_CHAIN_ALGS=p256,p384",
            "HW_GENESIS_STATIC_ALGS=ml-dsa-44,ml-dsa-87",
        ],
    ),
    ("main", &["HW_ALGS_PROFILE=cnsa"]),
];
/// One assertion per `Expect:` line of scenarios.md S26, in order.
pub const ASSERTIONS: &[&str] = &["S26-E1", "S26-E2", "S26-E3", "S26-E4"];

/// scenarios.md S26: `Iou { issuer: CU, owner: M, amount: 100 }`.
const AMOUNT: u64 = 100;
/// The outcome the ledger gives an accepted record.
const ACCEPTED: Outcome = Outcome::Accepted;

pub fn scenario() -> Scenario {
    Scenario {
        id: ID,
        title: TITLE,
        settings: SETTINGS,
        assertions: ASSERTIONS,
        topology: Topology::Network,
        run: Run::Network(run),
    }
}

/// `from`'s governance links `to`, with the record `to`'s genesis version calls for.
fn link(
    env: &mut dyn NetEnv,
    from: Domain,
    to: Domain,
    nonce: u8,
    t: &mut Transcript,
    what: &str,
) -> Result<Outcome, String> {
    let own = id_of(env, from);
    let peer = env.domain_genesis(to);
    let keys = env.governance_keys(from);
    let signers: Vec<u32> = (0..env.config().governance.threshold).collect();
    let record =
        domain_link_record_any(own, peer, Inbound::Any, true, [nonce; 16], &keys, &signers)
            .map_err(|e| e.to_string())?;
    send_bytes(env, from, &to_bytes(&record), t, what)
}

/// A party with a root of `root`, made on `coop` by participant a and relayed to `main`.
fn member(env: &mut dyn NetEnv, label: &str, root: AlgId) -> Result<PartyId, String> {
    let api = on(env, Who::A, Domain::Coop)?;
    let party = api
        .create_party_with(label, Some(root.name()))
        .map_err(|e| e.to_string())?;
    let registration = api.registration(party).map_err(|e| e.to_string())?;
    env.settle();
    on(env, Who::A, Domain::Main)?
        .relay_registration(&registration)
        .map_err(|e| e.to_string())?;
    env.settle();
    Ok(party)
}

/// One `Chain` lane of `alg` for `party` on `domain`.
fn chain_lane(
    env: &mut dyn NetEnv,
    who: Who,
    party: PartyId,
    domain: Domain,
    alg: AlgId,
) -> Result<DelegationId, String> {
    let request = LaneRequest {
        count: 1,
        kind: Some(LaneKind::Chain),
        alg: Some(alg),
        ..LaneRequest::default()
    };
    let ids = on(env, who, domain)?
        .create_lanes(party, &request)
        .map_err(|e| e.to_string())?;
    env.settle();
    ids.first()
        .copied()
        .ok_or_else(|| "no lane was made".into())
}

/// The party ids `domain` accepted a registration labelled `label` under.
fn registered(env: &mut dyn NetEnv, domain: Domain, label: &str) -> Option<PartyId> {
    let found = last_entry(
        env,
        domain,
        |e| matches!(e, Envelope::PartyRegistration(r) if r.label == label),
    )?;
    match &found.entry.envelope {
        Envelope::PartyRegistration(r) if found.outcome() == ACCEPTED => {
            Some(party_id(r.root_alg, &r.root_pk))
        }
        _ => None,
    }
}

/// The ordering algorithm, by name, that `domain`'s participant a lists for `peer`.
fn listed_alg(env: &mut dyn NetEnv, domain: Domain, peer: Domain) -> Result<String, String> {
    let peer_id = id_of(env, peer);
    let links = on(env, Who::A, domain)?
        .links()
        .map_err(|e| e.to_string())?;
    links
        .into_iter()
        .find(|l| l.peer_id == peer_id && l.active)
        .map(|l| l.ordering_alg)
        .ok_or_else(|| format!("{} does not list {}", domain.label(), peer.label()))
}

/// Print where `domain` ordered an assignment and how large its envelope is.
fn print_assign(t: &mut Transcript, found: &Located) {
    t.measured_count(
        "assign_envelope_bytes",
        to_bytes(&found.entry.envelope).len() as u64,
    );
}

fn try_run(env: &mut dyn NetEnv, t: &mut Transcript) -> Result<(), String> {
    // E1: CU and M, with roots both domains accept, are the same parties on both.
    let cu = member(env, "CU", AlgId::MlDsa87)?;
    let m = member(env, "M", AlgId::MlDsa87)?;
    let on_coop = registered(env, Domain::Coop, "M");
    let on_main = registered(env, Domain::Main, "M");
    t.assert_that(
        "S26-E1",
        on_coop == Some(m) && on_main == Some(m),
        "M has one party id on coop and on main",
    );

    // E2: each links the other with a record that states its algorithms.
    let there = link(env, Domain::Coop, Domain::Main, 1, t, "coop links main")?;
    let back = link(env, Domain::Main, Domain::Coop, 2, t, "main links coop")?;
    let main_alg = env
        .domain_genesis(Domain::Main)
        .params()
        .map_err(|e| e.to_string())?
        .ordering_alg;
    let coop_params = env
        .domain_genesis(Domain::Coop)
        .params()
        .map_err(|e| e.to_string())?;
    let coop_lists = listed_alg(env, Domain::Coop, Domain::Main)?;
    let main_lists = listed_alg(env, Domain::Main, Domain::Coop)?;
    t.measured_text("coop_lists_main_ordering_alg", &coop_lists);
    t.measured_text("main_lists_coop_ordering_alg", &main_lists);
    t.assert_that(
        "S26-E2",
        there == ACCEPTED
            && back == ACCEPTED
            && coop_lists == main_alg.name()
            && main_lists == coop_params.ordering_alg.name(),
        "both link records are taken, and each domain lists the other's ordering algorithm",
    );

    // E3: the contract moves, each side signed by a curve its domain accepts.
    chain_lane(env, Who::A, cu, Domain::Coop, AlgId::P384)?;
    let m_coop = chain_lane(env, Who::A, m, Domain::Coop, AlgId::P256)?;
    let m_main = chain_lane(env, Who::A, m, Domain::Main, AlgId::P384)?;
    let iou = issue(
        env,
        Who::A,
        Domain::Coop,
        (cu, m, AMOUNT),
        t,
        "Iou.Create by CU for M on coop",
    )?;
    let main = id_of(env, Domain::Main);
    let mut unassign = CommandRequest::new(m, unassign_command(&iou, main));
    unassign.lane = Some(m_coop);
    let left = submit_and_read(
        env,
        Who::A,
        Domain::Coop,
        &unassign,
        t,
        "Unassign by M on coop, on its first curve, toward main",
    )?;
    let bundle = evidence(env, Who::A, Domain::Coop, submission_id(&left)?)?;
    let mut assign = CommandRequest::new(m, assign_command(iou.clone(), bundle));
    assign.lane = Some(m_main);
    let arrived = submit_and_read(
        env,
        Who::A,
        Domain::Main,
        &assign,
        t,
        "Assign by M on main, on its second curve",
    )?;
    // The bundle `main` ordered verifies under `coop`'s ordering key and algorithm.
    let carried = match &arrived.entry.envelope {
        Envelope::Submission(s) => match &s.command {
            Command::Assign { evidence, .. } => {
                verify_evidence(evidence, coop_params.ordering_alg, &coop_params.ordering_pk)
                    .is_ok()
            }
            _ => false,
        },
        _ => false,
    };
    t.measured_text("coop_ordering_alg", coop_params.ordering_alg.name());
    t.measured_text("main_ordering_alg", main_alg.name());
    print_assign(t, &arrived);
    t.assert_that(
        "S26-E3",
        left.outcome() == ACCEPTED && arrived.outcome() == ACCEPTED && carried,
        "both halves are taken, and main checked a bundle attested with coop's ordering key",
    );

    // E4: a root of the default profile, on a version-1 domain, cannot follow its party.
    link(env, Domain::Bank, Domain::Main, 3, t, "bank links main")?;
    link(env, Domain::Main, Domain::Bank, 4, t, "main links bank")?;
    let api = on(env, Who::B, Domain::Bank)?;
    let k = api.create_party("K").map_err(|e| e.to_string())?;
    let registration = api.registration(k).map_err(|e| e.to_string())?;
    env.settle();
    let k_lane = chain_lane(env, Who::B, k, Domain::Bank, AlgId::P256)?;
    let held = issue(
        env,
        Who::B,
        Domain::Bank,
        (k, k, AMOUNT),
        t,
        "Iou.Create by K for itself on bank",
    )?;
    let mut leave = CommandRequest::new(k, unassign_command(&held, main));
    leave.lane = Some(k_lane);
    let gone = submit_and_read(
        env,
        Who::B,
        Domain::Bank,
        &leave,
        t,
        "Unassign by K on bank, toward main",
    )?;
    let proof = evidence(env, Who::B, Domain::Bank, submission_id(&gone)?)?;
    // K is not a party on main, so M, who is, presents the assignment.
    let mut present = CommandRequest::new(m, assign_command(held, proof));
    present.lane = Some(m_main);
    let refused = submit_and_read(
        env,
        Who::A,
        Domain::Main,
        &present,
        t,
        "Assign on main of K's contract",
    )?;
    let relayed = send_bytes(
        env,
        Domain::Main,
        &registration,
        t,
        "K's registration relayed to main",
    )?;
    t.assert_that(
        "S26-E4",
        gone.outcome() == ACCEPTED
            && refused.outcome() == Outcome::Rejected(Reject::UnknownParty)
            && relayed == Outcome::Rejected(Reject::Algorithm),
        "the contract leaves bank, main does not know its owner and will not take its root",
    );
    Ok(())
}

pub fn run(env: &mut dyn NetEnv, t: &mut Transcript) {
    if let Err(e) = try_run(env, t) {
        t.expect(false, &e);
    }
}
