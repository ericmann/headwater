// SPDX-License-Identifier: Apache-2.0

//! Accumulating authorization (SPEC 6.4 and 6.7): the bytes and the time of one complete
//! k-of-n round against an existing `Treasury`. A round is `Propose`, k `Approve`s and
//! `Execute`, each signed by one member on a `p256` lane and applied by the ledger. The
//! `Treasury`'s create, which every signatory authorizes at once, is reported apart.

use crate::model::AccumulatingRow;
use crate::sweeps::ACCUMULATING_ROUNDS;
use hw_contracts::proposal::{Action, MemberArg};
use hw_contracts::treasury::{ProposeArgs, TreasuryArgs};
use hw_crypto::registry::root_scheme;
use hw_ledger::build::{
    ChainSigner, DelegationParams, first_commitment, id_of, new_delegation, new_registration,
    new_submission, party_of,
};
use hw_ledger::state::genesis_state;
use hw_ledger::{State, apply};
use hw_types::alg::AlgId;
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::ids::{ContractId, DelegationId, PartyId, SubmissionId};
use hw_types::records::{Command, DelegationKind, Envelope, Scope};
use std::time::{Duration, Instant};

/// The rounds measured: threshold and number of members.
pub const ROUNDS: [(u32, u32); 2] = [(2, 3), (5, 7)];

/// The amount the executed proposal issues.
const AMOUNT: u64 = 50;

/// The ledger, and a signer per party: the treasury first, then the members.
struct Round {
    state: State,
    signers: Vec<ChainSigner>,
    time: u64,
    submissions: u64,
}

impl Round {
    fn apply(&mut self, envelope: &Envelope) -> Result<(), String> {
        self.time += 1;
        let outcome = apply(&mut self.state, self.time, envelope);
        if outcome.is_accepted() {
            Ok(())
        } else {
            Err(format!("a record of the round was rejected: {outcome}"))
        }
    }

    /// Sign `command` as the parties at `who`, apply it and return the envelope's bytes.
    fn submit(&mut self, who: &[usize], command: Command) -> Result<u64, String> {
        self.submissions += 1;
        let mut sid = [0u8; 16];
        sid[..8].copy_from_slice(&self.submissions.to_be_bytes());
        let sid = SubmissionId(sid);
        let domain = self.state.domain;
        let authorizations = who
            .iter()
            .map(|i| self.signers[*i].authorize(&domain, &sid, u64::MAX, &command))
            .collect();
        let envelope = Envelope::Submission(new_submission(
            domain,
            sid,
            u64::MAX,
            command,
            authorizations,
        ));
        self.apply(&envelope)?;
        Ok(to_bytes(&envelope).len() as u64)
    }

    fn only(&self, template: &str) -> Result<ContractId, String> {
        self.state
            .contracts
            .values()
            .find(|c| c.template == template)
            .map(|c| c.id)
            .ok_or_else(|| format!("no active {template}"))
    }
}

fn genesis() -> Genesis {
    Genesis {
        domain_label: "bench".into(),
        ordering_alg: AlgId::OrderingMlDsa65.to_u8(),
        ordering_pk: vec![1],
        seal_classical_pk: [4; 32],
        seal_kem_pk: vec![5],
        governance: vec![vec![7]],
        threshold: 1,
        created_at: 0,
    }
}

/// A treasury party and `members` members, registered with `ml-dsa-65` roots, each with
/// one `p256` lane.
fn setup(config: &Config, members: u32) -> Result<(Round, Vec<PartyId>), String> {
    let mut round = Round {
        state: genesis_state(&genesis(), config),
        signers: Vec::new(),
        time: 0,
        submissions: 0,
    };
    let root = root_scheme(AlgId::MlDsa65).ok_or("no ml-dsa-65 root scheme")?;
    let mut parties = Vec::new();
    for n in 0..=members {
        let seed = u8::try_from(n).map_err(|e| e.to_string())?;
        let keys = root
            .keygen(&vec![40 + seed; root.seed_len()])
            .ok_or("root key generation failed")?;
        let party = party_of(root, &keys);
        round.apply(&Envelope::PartyRegistration(new_registration(
            root, &keys, "bench",
        )))?;
        let lane_seed = [80 + seed; 32];
        let delegation = new_delegation(
            root,
            &keys,
            DelegationParams {
                party,
                domain: round.state.domain,
                kind: DelegationKind::Chain {
                    alg: AlgId::P256.to_u8(),
                    c1: first_commitment(AlgId::P256, &lane_seed),
                },
                scope: Scope {
                    templates: Vec::new(),
                    max_amount: None,
                },
                not_before: 0,
                not_after: u64::MAX,
                max_uses: u64::MAX,
                supersedes: None,
                nonce: [seed; 16],
            },
        );
        let lane: DelegationId = id_of(&delegation);
        round.apply(&Envelope::Delegation(delegation))?;
        round
            .signers
            .push(ChainSigner::new(AlgId::P256, lane_seed, party, lane));
        parties.push(party);
    }
    Ok((round, parties))
}

fn exercise(contract_id: ContractId, choice: &str, args: Vec<u8>) -> Command {
    Command::Exercise {
        contract_id,
        choice: choice.into(),
        args,
    }
}

/// One `threshold`-of-`members` treasury: the create, then `ACCUMULATING_ROUNDS` rounds.
/// The bytes are those of one round; the time is the median round, signing included.
fn measure_round(config: &Config, threshold: u32, members: u32) -> Result<AccumulatingRow, String> {
    let (mut round, parties) = setup(config, members)?;
    let (treasury_party, member_ids) = parties.split_first().ok_or("no parties")?;
    let everyone: Vec<usize> = (0..parties.len()).collect();
    let create_bytes = round.submit(
        &everyone,
        Command::Create {
            template: "Treasury".into(),
            args: TreasuryArgs {
                treasury_party: *treasury_party,
                members: member_ids.to_vec(),
                threshold,
                label: "bench".into(),
            }
            .to_bytes(),
        },
    )?;
    let treasury = round.only("Treasury")?;
    let mut bytes = Vec::new();
    let mut times = Vec::new();
    for _ in 0..ACCUMULATING_ROUNDS {
        let started = Instant::now();
        // Member `m` is the signer at `m + 1`, after the treasury party.
        let mut total = round.submit(
            &[1],
            exercise(
                treasury,
                "Propose",
                ProposeArgs {
                    member: member_ids[0],
                    action: Action::IssueIou {
                        owner: member_ids[0],
                        amount: AMOUNT,
                    },
                    expires_at: u64::MAX,
                }
                .to_bytes(),
            ),
        )?;
        for (m, member) in member_ids.iter().take(threshold as usize).enumerate() {
            let proposal = round.only("Proposal")?;
            let approve = MemberArg { member: *member };
            total += round.submit(&[m + 1], exercise(proposal, "Approve", approve.to_bytes()))?;
        }
        let proposal = round.only("Proposal")?;
        let execute = MemberArg {
            member: member_ids[0],
        };
        total += round.submit(&[1], exercise(proposal, "Execute", execute.to_bytes()))?;
        times.push(started.elapsed());
        bytes.push(total);
    }
    times.sort();
    let envelope_bytes = bytes.first().copied().ok_or("no round was run")?;
    if bytes.iter().any(|b| *b != envelope_bytes) {
        return Err(format!("rounds differ in size: {bytes:?}"));
    }
    let median: Duration = times[times.len() / 2];
    Ok(AccumulatingRow {
        round: format!("{threshold}-of-{members}"),
        submissions: u64::from(threshold) + 2,
        create_bytes,
        envelope_bytes,
        wall_ms: median.as_secs_f64() * 1000.0,
    })
}

/// One row per measured round.
pub fn measure(config: &Config) -> Result<Vec<AccumulatingRow>, String> {
    ROUNDS
        .iter()
        .map(|(k, n)| measure_round(config, *k, *n))
        .collect()
}
