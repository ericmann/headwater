// SPDX-License-Identifier: Apache-2.0

//! A batch log written by 0.3 replays to the same digests, domain by domain
//! (SPEC 2 and 6.3). Never edited: it is the version freeze for logs.

use hw_ledger::batch::verify_and_replay;
use hw_ledger::digest::state_digest;
use hw_ledger::hashes::domain_id;
use hw_ledger::state::genesis_state;
use hw_types::batch::{Batch, decode_batches};
use hw_types::canon::from_bytes;
use hw_types::config::Config;
use hw_types::genesis::Genesis;
use hw_types::hexfmt;
use hw_types::records::{Command, Envelope};
use hw_types::reject::Outcome;

const LOG: &[u8] = include_bytes!("fixtures/batches-0.3.log");
const DIGESTS: &str = include_str!("fixtures/batches-0.3.digests");

struct Section {
    genesis: Genesis,
    batches: Vec<Batch>,
}

fn take<'a>(data: &mut &'a [u8]) -> &'a [u8] {
    let (len, rest) = data.split_at(4);
    let len = u32::from_be_bytes(len.try_into().unwrap()) as usize;
    let (body, rest) = rest.split_at(len);
    *data = rest;
    body
}

fn sections() -> Vec<Section> {
    let mut data = LOG;
    let mut out = Vec::new();
    while !data.is_empty() {
        let genesis = from_bytes(take(&mut data), u32::MAX).unwrap();
        let batches = decode_batches(take(&mut data), u32::MAX).unwrap();
        out.push(Section { genesis, batches });
    }
    out
}

#[test]
fn batches_0_3_log_replays_to_its_committed_digests() {
    let sections = sections();
    let lines: Vec<&str> = DIGESTS.lines().collect();
    assert_eq!(sections.len(), lines.len());
    assert!(sections.len() >= 7);
    for (i, (section, line)) in sections.iter().zip(lines).enumerate() {
        let parts: Vec<&str> = line.split(' ').collect();
        assert_eq!(parts.len(), 4, "{line}");
        assert_eq!(parts[0], (i + 1).to_string());
        assert_eq!(parts[2], hexfmt::encode(&domain_id(&section.genesis).0));
        let mut state = genesis_state(&section.genesis, &Config::default());
        assert!(!section.batches.is_empty());
        let mut prev = None;
        for batch in &section.batches {
            verify_and_replay(&mut state, prev, batch, &section.genesis.ordering_pk)
                .unwrap_or_else(|e| panic!("{}: height {}: {e:?}", parts[1], batch.header.height));
            prev = Some(&batch.header);
        }
        let digest = state_digest(&state);
        assert_eq!(hexfmt::encode(&digest), parts[3], "{}", parts[1]);
        assert_eq!(digest, section.batches.last().unwrap().header.state_digest);
    }
}

#[test]
fn batches_0_3_log_covers_every_0_3_envelope_kind() {
    let entries: Vec<_> = sections()
        .into_iter()
        .flat_map(|s| s.batches)
        .flat_map(|b| b.entries)
        .collect();
    let command = |f: fn(&Command) -> bool| {
        entries
            .iter()
            .any(|e| matches!(&e.envelope, Envelope::Submission(s) if f(&s.command)))
    };
    assert!(
        entries
            .iter()
            .any(|e| matches!(e.envelope, Envelope::DomainLink(_)))
    );
    assert!(
        entries
            .iter()
            .any(|e| matches!(e.envelope, Envelope::QuantumDay(_)))
    );
    assert!(command(|c| matches!(c, Command::Unassign { .. })));
    assert!(command(|c| matches!(c, Command::Assign { .. })));
    assert!(command(|c| matches!(c, Command::Reclaim { .. })));
    assert!(
        entries
            .iter()
            .any(|e| matches!(e.outcome(), Some(Outcome::Rejected(_)))),
        "no rejected entry"
    );
}
