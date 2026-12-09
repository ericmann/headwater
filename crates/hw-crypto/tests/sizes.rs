// SPDX-License-Identifier: Apache-2.0

use hw_crypto::registry::{lane_scheme, root_scheme, seal};
use hw_types::alg::AlgId;

fn row(name: &str, pk: usize, sig: usize, want_pk: usize, want_sig: usize) {
    println!("{name:<22} pk={pk:>5} sig/ct={sig:>5}");
    assert_eq!(pk, want_pk, "{name} pk");
    assert_eq!(sig, want_sig, "{name} sig");
}

#[test]
fn sizes_match_protocol_table() {
    let msg = b"sizes";
    for (alg, wpk, wsig) in [
        (AlgId::SlhDsaSha2_128s, 32, 7856),
        (AlgId::MlDsa65, 1952, 3309),
    ] {
        let s = root_scheme(alg).unwrap();
        let kp = s.keygen(&vec![7u8; s.seed_len()]).unwrap();
        let sig = s.sign(&kp.sk, msg).unwrap();
        assert!(s.verify(&kp.pk, msg, &sig));
        row(alg.name(), kp.pk.len(), sig.len(), wpk, wsig);
    }
    for (alg, wpk, wsig) in [
        (AlgId::P256, 33, 64),
        (AlgId::Ed25519, 32, 64),
        (AlgId::MlDsa44, 1312, 2420),
    ] {
        let s = lane_scheme(alg).unwrap();
        let kp = s.keypair_from_bytes(&[9u8; 32]).unwrap();
        let sig = s.sign(&kp.sk, msg).unwrap();
        assert!(s.verify(&kp.pk, msg, &sig));
        row(alg.name(), kp.pk.len(), sig.len(), wpk, wsig);
    }
    let sl = seal();
    let keys = sl.keygen(&[5u8; 96]);
    let sealed = sl
        .seal(
            &keys.x25519_pk,
            &keys.mlkem_pk,
            msg,
            &[3u8; 32],
            &[4u8; 32],
            &[1u8; 12],
        )
        .unwrap();
    row(
        AlgId::HybridSeal.name(),
        keys.mlkem_pk.len(),
        sealed.mlkem_ct.len(),
        1184,
        1088,
    );
}

/// Rows of the PROTO section 3 table that carry sizes and have no registered scheme yet:
/// (role cell, identifier). Each task that wires one in removes its row.
const PENDING_ROWS: &[(&str, &str)] = &[
    ("Party root", "ml-dsa-87"),
    ("Chain lane", "p384"),
    ("Static lane", "ml-dsa-65"),
    ("Static lane", "ml-dsa-87"),
];

fn proto_section_3() -> String {
    let proto = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/protocol.md"),
    )
    .unwrap();
    proto
        .split("## 3. Algorithms")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap()
        .to_string()
}

fn is_pending(role: &str, name: &str) -> bool {
    PENDING_ROWS.iter().any(|(r, n)| *r == role && *n == name)
}

#[test]
fn pending_rows_are_rows_without_a_registered_scheme() {
    let section = proto_section_3();
    for (role, name) in PENDING_ROWS {
        let found = section.lines().filter(|l| l.starts_with('|')).any(|l| {
            let cols: Vec<&str> = l.split('|').map(str::trim).collect();
            cols.len() > 4
                && cols[1] == *role
                && cols[2]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_matches('`')
                    == *name
        });
        assert!(found, "{role} {name} is not in the PROTO section 3 table");
        let registered = match AlgId::from_name(name) {
            None => false,
            Some(alg) => {
                if *role == "Party root" {
                    root_scheme(alg).is_some()
                } else {
                    lane_scheme(alg).is_some()
                }
            }
        };
        assert!(
            !registered,
            "{role} {name} is registered; remove it from PENDING_ROWS"
        );
    }
}

#[test]
fn protocol_section_3_table_matches_hw_crypto() {
    let section = proto_section_3();
    let mut checked = 0;
    for line in section.lines().filter(|l| l.starts_with('|')) {
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        let (role, ident, notes) = (cols[1], cols[2], cols[4]);
        // Notes "<n> B [compressed|public] key, <n> B signature".
        let words: Vec<&str> = notes.split_whitespace().collect();
        if !notes.ends_with("signature") || !notes.contains("key") {
            continue;
        }
        let sizes: Vec<usize> = words
            .windows(2)
            .filter(|w| w[1] == "B")
            .map(|w| w[0].replace(',', "").parse().unwrap())
            .collect();
        assert_eq!(sizes.len(), 2, "{notes}");
        let name = ident.split_whitespace().next().unwrap().trim_matches('`');
        if is_pending(role, name) {
            continue;
        }
        let alg = AlgId::from_name(name).unwrap_or_else(|| panic!("unknown {name}"));
        let msg = b"table";
        if role == "Party root" {
            let s = root_scheme(alg).unwrap();
            assert_eq!((s.pk_len(), s.sig_len()), (sizes[0], sizes[1]), "{name}");
            let kp = s.keygen(&vec![7u8; s.seed_len()]).unwrap();
            let sig = s.sign(&kp.sk, msg).unwrap();
            assert_eq!((kp.pk.len(), sig.len()), (sizes[0], sizes[1]), "{name}");
        } else {
            let s = lane_scheme(alg).unwrap();
            assert_eq!((s.pk_len(), s.sig_len()), (sizes[0], sizes[1]), "{name}");
            let kp = s.keypair_from_bytes(&[9u8; 32]).unwrap();
            let sig = s.sign(&kp.sk, msg).unwrap();
            assert_eq!((kp.pk.len(), sig.len()), (sizes[0], sizes[1]), "{name}");
        }
        checked += 1;
    }
    assert!(checked >= 5, "checked {checked}");
}
