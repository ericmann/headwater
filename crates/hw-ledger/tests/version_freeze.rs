// SPDX-License-Identifier: Apache-2.0

//! Version 1 is frozen (SPEC 3, principle 29): the bytes a 0.3 build committed for a
//! genesis, a `DomainLink` and a `Sealed` still encode, hash, open and seal the same
//! way. Never edited.

use hw_crypto::registry::seal;
use hw_ledger::hashes::{domain_id, domain_link_hash};
use hw_types::canon::{from_bytes, to_bytes};
use hw_types::genesis::{Genesis, Sealed};
use hw_types::hexfmt;
use hw_types::records::{DomainLink, Envelope};

const GENESIS: &[u8] = include_bytes!("fixtures/genesis-v1-0.3.bin");
const LINK: &[u8] = include_bytes!("fixtures/domain-link-0.3.bin");
const LINK_TXT: &str = include_str!("fixtures/domain-link-0.3.txt");
const SEALED: &[u8] = include_bytes!("fixtures/sealed-0.3.bin");
const SEALED_TXT: &str = include_str!("fixtures/sealed-0.3.txt");
const DIGESTS: &str = include_str!("fixtures/batches-0.3.digests");

/// The value of `name = <hex>` in a fixture text file.
fn field(text: &str, name: &str) -> Vec<u8> {
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{name} = ")))
        .unwrap_or_else(|| panic!("no {name}"));
    hexfmt::decode(line.trim()).unwrap()
}

fn array<const N: usize>(v: Vec<u8>) -> [u8; N] {
    v.try_into().unwrap()
}

#[test]
fn v1_genesis_keeps_its_bytes_and_domain_id() {
    let genesis: Genesis = from_bytes(GENESIS, u32::MAX).unwrap();
    assert_eq!(to_bytes(&genesis), GENESIS);
    // The first section of the log is the one-domain run S1.
    let first = DIGESTS.lines().next().unwrap();
    let id = first.split(' ').nth(2).unwrap();
    assert_eq!(hexfmt::encode(&domain_id(&genesis).0), id);
}

#[test]
fn domain_link_keeps_its_bytes_hash_and_peer_id() {
    let link: DomainLink = from_bytes(LINK, u32::MAX).unwrap();
    assert_eq!(to_bytes(&link), LINK);
    assert_eq!(
        hexfmt::encode(&domain_link_hash(&link)),
        hexfmt::encode(&field(LINK_TXT, "domain_link_hash"))
    );
    assert_eq!(
        domain_id(&link.peer_genesis).0.to_vec(),
        field(LINK_TXT, "peer_id")
    );
    // The same record as an envelope round-trips too.
    let env = Envelope::DomainLink(link);
    let bytes = to_bytes(&env);
    let back: Envelope = from_bytes(&bytes, u32::MAX).unwrap();
    assert_eq!(back, env);
}

#[test]
fn sealed_keeps_its_bytes_and_opens_to_its_envelope() {
    let sealed: Sealed = from_bytes(SEALED, u32::MAX).unwrap();
    assert_eq!(to_bytes(&sealed), SEALED);
    let seed: [u8; 96] = array(field(SEALED_TXT, "seed"));
    let eph: [u8; 32] = array(field(SEALED_TXT, "eph_sk"));
    let kem: [u8; 32] = array(field(SEALED_TXT, "kem_rnd"));
    let nonce: [u8; 12] = array(field(SEALED_TXT, "nonce"));
    let plaintext = field(SEALED_TXT, "plaintext");
    let keys = seal().keygen(&seed);
    assert_eq!(seal().open(&keys, &sealed).unwrap(), plaintext);
    // The plaintext is a canonical envelope (S1's registration).
    let envelope: Envelope = from_bytes(&plaintext, u32::MAX).unwrap();
    assert_eq!(to_bytes(&envelope), plaintext);
    assert!(matches!(envelope, Envelope::PartyRegistration(_)));
    let again = seal()
        .seal(
            &keys.x25519_pk,
            &keys.mlkem_pk,
            &plaintext,
            &eph,
            &kem,
            &nonce,
        )
        .unwrap();
    assert_eq!(to_bytes(&again), SEALED);
}
