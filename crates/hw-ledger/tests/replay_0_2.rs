// SPDX-License-Identifier: Apache-2.0

//! A batch log written by 0.2 replays to the same digests (SPEC 2 and 6.1).

use hw_ledger::batch::verify_and_replay;
use hw_ledger::digest::state_digest;
use hw_ledger::state::{State, genesis_state};
use hw_types::batch::{Batch, decode_batches};
use hw_types::canon::from_bytes;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::hexfmt;
use hw_types::records::Envelope;
use hw_types::reject::Outcome;

const LOG: &[u8] = include_bytes!("fixtures/batches-0.2.log");
const GENESIS: &[u8] = include_bytes!("fixtures/genesis-0.2.bin");
const DIGEST: &str = include_str!("fixtures/batches-0.2.digest");

fn genesis() -> Genesis {
    from_bytes(GENESIS, u32::MAX).unwrap()
}

fn batches() -> Vec<Batch> {
    decode_batches(LOG, u32::MAX).unwrap()
}

#[test]
fn batches_0_2_log_replays_to_its_committed_digest() {
    let genesis = genesis();
    let mut state: State = genesis_state(&genesis, &Config::default());
    let batches = batches();
    assert!(!batches.is_empty());
    let mut prev = None;
    for batch in &batches {
        verify_and_replay(&mut state, prev, batch, &genesis.ordering_pk)
            .unwrap_or_else(|e| panic!("height {}: {e:?}", batch.header.height));
        prev = Some(&batch.header);
    }
    let digest = state_digest(&state);
    assert_eq!(hexfmt::encode(&digest), DIGEST.trim());
    assert_eq!(digest, batches.last().unwrap().header.state_digest);
}

#[test]
fn batches_0_2_log_covers_every_0_1_envelope_kind() {
    let entries: Vec<_> = batches().into_iter().flat_map(|b| b.entries).collect();
    let has = |f: fn(&Envelope) -> bool| entries.iter().any(|e| f(&e.envelope));
    assert!(has(|e| matches!(e, Envelope::PartyRegistration(_))));
    assert!(has(|e| matches!(e, Envelope::Delegation(_))));
    assert!(has(|e| matches!(e, Envelope::Submission(_))));
    assert!(has(|e| matches!(e, Envelope::QuantumDay(_))));
    assert!(
        entries
            .iter()
            .any(|e| matches!(e.outcome(), Some(Outcome::Rejected(_)))),
        "no rejected entry"
    );
}
