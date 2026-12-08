// SPDX-License-Identifier: Apache-2.0

use hw_ledger::Canonical;
use hw_ledger::hashes::domain_id;
use hw_sequencer::log::read_batches;
use hw_sim::world::{START_MICROS, YEAR_MICROS};
use hw_sim::{SimRng, World};
use hw_types::canon::to_bytes;
use hw_types::config::Config;
use std::sync::Arc;

fn world(seed: u64, parties: usize, dir: &std::path::Path) -> World {
    World::new(seed, Config::default(), parties, Arc::new(Canonical), dir).unwrap()
}

#[test]
fn rng_is_deterministic_and_streams_differ() {
    let mut a = SimRng::new(7, 0);
    let mut b = SimRng::new(7, 0);
    let first: Vec<u64> = (0..16).map(|_| a.next_u64()).collect();
    let again: Vec<u64> = (0..16).map(|_| b.next_u64()).collect();
    assert_eq!(first, again);
    // The values move, and a different stream or seed gives different values.
    assert!(first.windows(2).all(|w| w[0] != w[1]));
    let other_stream: Vec<u64> = {
        let mut r = SimRng::new(7, 1);
        (0..16).map(|_| r.next_u64()).collect()
    };
    let other_seed: Vec<u64> = {
        let mut r = SimRng::new(8, 0);
        (0..16).map(|_| r.next_u64()).collect()
    };
    assert_ne!(first, other_stream);
    assert_ne!(first, other_seed);
    assert_ne!(other_stream, other_seed);

    // fill takes successive values, big-endian, and handles a short tail.
    let mut r = SimRng::new(7, 0);
    let mut buf = [0u8; 20];
    r.fill(&mut buf);
    assert_eq!(&buf[..8], &first[0].to_be_bytes());
    assert_eq!(&buf[8..16], &first[1].to_be_bytes());
    assert_eq!(&buf[16..], &first[2].to_be_bytes()[..4]);

    // below stays in range, and a bound of zero or one gives zero.
    let mut r = SimRng::new(1, 1);
    for n in [1u64, 2, 3, 10, 1000] {
        for _ in 0..200 {
            assert!(r.below(n) < n);
        }
    }
    assert_eq!(r.below(0), 0);
    let seen: std::collections::BTreeSet<u64> = (0..400).map(|_| r.below(5)).collect();
    assert_eq!(seen.len(), 5);
}

#[test]
fn rng_chance_ppm_is_never_true_at_zero_and_always_at_a_million() {
    let mut r = SimRng::new(3, 3);
    for _ in 0..1000 {
        assert!(!r.chance_ppm(0));
        assert!(r.chance_ppm(1_000_000));
        assert!(r.chance_ppm(u32::MAX));
    }
    // In between it is true about as often as asked.
    let hits = (0..20_000).filter(|_| r.chance_ppm(250_000)).count();
    assert!((4_000..6_000).contains(&hits), "{hits}");
}

#[test]
fn same_seed_gives_the_same_genesis_and_first_batch() {
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut a = world(11, 2, d1.path());
    let mut b = world(11, 2, d2.path());
    assert_eq!(to_bytes(a.genesis()), to_bytes(b.genesis()));
    for w in [&mut a, &mut b] {
        w.node(0).create_party("A").unwrap();
        w.node(1).create_party("B").unwrap();
        w.tick().unwrap().unwrap();
        w.sync_all().unwrap();
    }
    assert_eq!(a.batches(), b.batches());
    assert_eq!(a.batches().len(), 1);
    assert_eq!(a.batches()[0].entries.len(), 2);
}

#[test]
fn different_seeds_give_different_domains() {
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let a = world(1, 1, d1.path());
    let b = world(2, 1, d2.path());
    assert_ne!(domain_id(a.genesis()), domain_id(b.genesis()));
    assert_ne!(to_bytes(a.genesis()), to_bytes(b.genesis()));
    // The ordering key differs too.
    assert_ne!(a.genesis().ordering_pk, b.genesis().ordering_pk);
}

#[test]
fn participants_follow_the_sequencer_to_the_same_digest() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = world(5, 3, dir.path());
    assert_eq!(w.parties(), 3);
    for i in 0..3 {
        w.node(i).create_party(&format!("p{i}")).unwrap();
    }
    w.tick().unwrap().unwrap();
    w.advance_ms(10);
    w.sync_all().unwrap();
    let health: Vec<_> = (0..3).map(|i| w.node(i).health()).collect();
    assert_eq!(health[0].0, 1);
    assert!(health.iter().all(|h| *h == health[0]));
    // The digest is the one in the sequencer's header.
    assert_eq!(w.batches()[0].header.state_digest, health[0].1);
}

#[test]
fn sequencer_log_holds_every_batch() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = world(9, 2, dir.path());
    assert!(
        w.tick().unwrap().is_none(),
        "nothing queued, nothing ordered"
    );
    w.node(0).create_party("A").unwrap();
    w.tick().unwrap().unwrap();
    w.advance_ms(5);
    w.node(1).create_party("B").unwrap();
    w.tick().unwrap().unwrap();
    let logged = read_batches(w.log_path()).unwrap();
    assert_eq!(logged.len(), 2);
    assert_eq!(logged, w.batches());
    assert!(w.log_path().starts_with(dir.path().join("sequencer")));
}

fn three(seed: u64, dir: &std::path::Path) -> World {
    World::with_domains(seed, Config::default(), 2, 3, Arc::new(Canonical), dir).unwrap()
}

#[test]
fn three_domains_have_distinct_ids_labels_and_clocks() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = three(11, dir.path());
    assert_eq!(w.domains(), 3);
    let ids: std::collections::BTreeSet<_> = (0..3).map(|d| domain_id(w.genesis_of(d))).collect();
    assert_eq!(ids.len(), 3);
    for d in 0..3 {
        assert_eq!(w.genesis_of(d).domain_label, format!("d{d}"));
        assert_eq!(
            w.node_in(0, d).now_micros(),
            START_MICROS + d as u64 * YEAR_MICROS
        );
    }
    // A one-domain world keeps the configured label.
    let one = tempfile::tempdir().unwrap();
    assert_eq!(world(11, 1, one.path()).genesis().domain_label, "headwater");
}

#[test]
fn nodes_share_one_keystore_across_domains() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = three(12, dir.path());
    let party = w.node_in(0, 1).create_party("A").unwrap();
    for d in 0..3 {
        assert!(w.node_in(0, d).keystore().root(&party).is_some(), "{d}");
        assert!(w.node_in(1, d).keystore().root(&party).is_none(), "{d}");
    }
    // The registration went to the domain it was made on.
    for d in 0..3 {
        w.tick_in(d).unwrap();
    }
    w.sync_all().unwrap();
    for d in 0..3 {
        assert_eq!(
            w.node_in(0, d).state().parties.contains_key(&party),
            d == 1,
            "{d}"
        );
    }
    // And a restarted node reads it back once for every domain.
    w.restart_participant(0).unwrap();
    for d in 0..3 {
        assert!(w.node_in(0, d).keystore().root(&party).is_some(), "{d}");
    }
}
