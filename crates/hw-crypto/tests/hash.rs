// SPDX-License-Identifier: Apache-2.0

mod common;

use hw_crypto::hash::{Sha3Hasher, h, sha3_256};
use hw_types::hash::HashFn;
use hw_types::hexfmt;

#[test]
fn sha3_256_empty_matches_fips_202() {
    assert_eq!(
        hexfmt::encode(&sha3_256(b"")),
        "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a"
    );
}

#[test]
fn h_prefixes_tag_length_and_tag() {
    let mut buf = Vec::new();
    buf.extend_from_slice(&12u32.to_be_bytes());
    buf.extend_from_slice(b"hw/domain/v1");
    buf.extend_from_slice(b"payload");
    assert_eq!(h("hw/domain/v1", b"payload"), sha3_256(&buf));
}

#[test]
fn different_tags_give_different_digests() {
    assert_ne!(h("hw/leaf/v1", b"x"), h("hw/node/v1", b"x"));
    assert_ne!(h("hw/leaf/v1", b"x"), h("hw/leaf/v1", b"y"));
    // The length prefix stops a tag from borrowing bytes of the data.
    assert_ne!(h("ab", b"c"), h("a", b"bc"));
}

#[test]
fn hasher_trait_matches_free_function() {
    let hasher: &dyn HashFn = &Sha3Hasher;
    assert_eq!(hasher.h("hw/tx/v1", b"data"), h("hw/tx/v1", b"data"));
}

#[test]
fn parse_vectors_reads_blocks() {
    let text = "# comment\na = 0102\nb = ff\n\n\n# another\na = 00\n\nc =\n";
    let v = common::parse_vectors(text);
    assert_eq!(v.len(), 3);
    assert_eq!(v[0]["a"], vec![1, 2]);
    assert_eq!(v[0]["b"], vec![0xff]);
    assert_eq!(v[1]["a"], vec![0]);
    assert!(v[2]["c"].is_empty());
    assert!(common::parse_vectors("").is_empty());
}
