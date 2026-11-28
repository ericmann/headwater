// SPDX-License-Identifier: Apache-2.0

use hw_types::batch::decode_batches;
use hw_types::canon::{CanonError, Decode, ListItem, Reader, Writer, from_bytes, to_bytes};
use proptest::prelude::*;
use std::collections::BTreeSet;

const LIMIT: u32 = 1 << 16;

#[test]
fn integers_are_big_endian() {
    assert_eq!(to_bytes(&0x01u8), vec![1]);
    assert_eq!(to_bytes(&0x0102_0304u32), vec![1, 2, 3, 4]);
    assert_eq!(
        to_bytes(&0x0102_0304_0506_0708u64),
        vec![1, 2, 3, 4, 5, 6, 7, 8]
    );
    assert_eq!(to_bytes(&[9u8, 8, 7]), vec![9, 8, 7]);
}

#[test]
fn bytes_and_strings_are_length_prefixed() {
    assert_eq!(to_bytes(&vec![0xaau8, 0xbb]), vec![0, 0, 0, 2, 0xaa, 0xbb]);
    assert_eq!(to_bytes(&"hi".to_string()), vec![0, 0, 0, 2, b'h', b'i']);
    assert_eq!(to_bytes(&Vec::<u8>::new()), vec![0, 0, 0, 0]);
    let s: String = from_bytes(&[0, 0, 0, 2, b'h', b'i'], LIMIT).unwrap();
    assert_eq!(s, "hi");
}

#[test]
fn option_and_list_encoding() {
    assert_eq!(to_bytes(&None::<u8>), vec![0]);
    assert_eq!(to_bytes(&Some(5u32)), vec![1, 0, 0, 0, 5]);
    assert_eq!(
        to_bytes(&vec![1u32, 2]),
        vec![0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 2]
    );
    let set: BTreeSet<u32> = [3, 1, 2].into_iter().collect();
    assert_eq!(
        to_bytes(&set),
        vec![0, 0, 0, 3, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3]
    );
    let mut w = Writer::new();
    w.variant(2).u8(7);
    assert_eq!(w.finish(), vec![2, 7]);
}

#[test]
fn rejects_trailing_bytes() {
    assert_eq!(
        from_bytes::<u8>(&[1, 2], LIMIT),
        Err(CanonError::TrailingBytes)
    );
    assert_eq!(
        from_bytes::<u32>(&[0, 0, 0], LIMIT),
        Err(CanonError::Overrun)
    );
}

#[test]
fn rejects_length_past_input() {
    assert_eq!(
        from_bytes::<Vec<u8>>(&[0, 0, 0, 5, 1, 2], LIMIT),
        Err(CanonError::Overrun)
    );
    assert_eq!(
        from_bytes::<Vec<u32>>(&[0, 0, 0, 9, 0, 0, 0, 1], LIMIT),
        Err(CanonError::Overrun)
    );
}

#[test]
fn rejects_length_above_max() {
    let mut b = vec![0, 0, 0, 10];
    b.extend_from_slice(&[0u8; 10]);
    assert_eq!(from_bytes::<Vec<u8>>(&b, 9), Err(CanonError::TooLong));
    // The total input is bounded as well.
    assert_eq!(from_bytes::<Vec<u8>>(&b, 13), Err(CanonError::TooLong));
    assert!(from_bytes::<Vec<u8>>(&b, 14).is_ok());
    // A huge claimed length is rejected before any allocation.
    assert_eq!(
        from_bytes::<Vec<u8>>(&[0xff, 0xff, 0xff, 0xff], LIMIT),
        Err(CanonError::TooLong)
    );
}

#[test]
fn rejects_bad_option_tag() {
    assert_eq!(
        from_bytes::<Option<u8>>(&[2, 0], LIMIT),
        Err(CanonError::BadOption)
    );
    assert_eq!(from_bytes::<Option<u8>>(&[1, 4], LIMIT), Ok(Some(4)));
}

#[test]
fn rejects_invalid_utf8() {
    assert_eq!(
        from_bytes::<String>(&[0, 0, 0, 2, 0xff, 0xfe], LIMIT),
        Err(CanonError::BadUtf8)
    );
}

#[test]
fn rejects_unknown_variant() {
    let mut r = hw_types::canon::Reader::new(&[3], LIMIT);
    assert_eq!(r.variant(3), Err(CanonError::UnknownVariant));
    let mut r = hw_types::canon::Reader::new(&[2], LIMIT);
    assert_eq!(r.variant(3), Ok(2));
}

proptest! {
    #[test]
    fn roundtrip_primitives(
        a in any::<u8>(), b in any::<u32>(), c in any::<u64>(),
        d in proptest::collection::vec(any::<u8>(), 0..64),
        e in ".{0,16}",
        f in proptest::option::of(any::<u64>()),
        g in proptest::collection::vec(any::<u32>(), 0..16),
        h in proptest::collection::btree_set(any::<u32>(), 0..16),
        i in any::<[u8; 8]>(),
    ) {
        prop_assert_eq!(from_bytes::<u8>(&to_bytes(&a), LIMIT), Ok(a));
        prop_assert_eq!(from_bytes::<u32>(&to_bytes(&b), LIMIT), Ok(b));
        prop_assert_eq!(from_bytes::<u64>(&to_bytes(&c), LIMIT), Ok(c));
        prop_assert_eq!(from_bytes::<Vec<u8>>(&to_bytes(&d), LIMIT), Ok(d));
        prop_assert_eq!(from_bytes::<String>(&to_bytes(&e), LIMIT), Ok(e));
        prop_assert_eq!(from_bytes::<Option<u64>>(&to_bytes(&f), LIMIT), Ok(f));
        prop_assert_eq!(from_bytes::<Vec<u32>>(&to_bytes(&g), LIMIT), Ok(g));
        prop_assert_eq!(from_bytes::<BTreeSet<u32>>(&to_bytes(&h), LIMIT), Ok(h));
        prop_assert_eq!(from_bytes::<[u8; 8]>(&to_bytes(&i), LIMIT), Ok(i));
    }

    #[test]
    fn decode_arbitrary_bytes_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..256), max in 0u32..300) {
        let _ = from_bytes::<u8>(&bytes, max);
        let _ = from_bytes::<u64>(&bytes, max);
        let _ = from_bytes::<Vec<u8>>(&bytes, max);
        let _ = from_bytes::<String>(&bytes, max);
        let _ = from_bytes::<Option<Vec<u8>>>(&bytes, max);
        let _ = from_bytes::<Vec<Vec<u8>>>(&bytes, max);
        let _ = from_bytes::<Vec<Option<u32>>>(&bytes, max);
        let _ = from_bytes::<BTreeSet<u64>>(&bytes, max);
    }
}

#[test]
fn length_prefix_above_max_is_too_long_even_when_input_fits() {
    // Total input is 14 bytes (within max_len 14); the prefix says 20.
    let mut input = vec![0, 0, 0, 20];
    input.extend([0u8; 10]);
    assert_eq!(input.len(), 14);
    assert_eq!(from_bytes::<Vec<u8>>(&input, 14), Err(CanonError::TooLong));

    // A frame prefix above max_len inside a buffer longer than max_len.
    let mut framed = vec![0, 0, 0, 20];
    framed.extend([0u8; 20]);
    assert_eq!(decode_batches(&framed, 14).err(), Some(CanonError::TooLong));
}

struct ZeroWidth;

impl Decode for ZeroWidth {
    fn decode(_r: &mut Reader) -> Result<Self, CanonError> {
        Ok(ZeroWidth)
    }
}

impl ListItem for ZeroWidth {}

#[test]
fn list_count_above_remaining_input_is_overrun() {
    let r = from_bytes::<Vec<ZeroWidth>>(&[0, 0, 0, 5], LIMIT);
    assert_eq!(r.err(), Some(CanonError::Overrun));
}

#[test]
fn canon_error_display_names_each_failure() {
    for (error, text) in [
        (CanonError::TrailingBytes, "trailing bytes"),
        (CanonError::UnknownVariant, "unknown variant index"),
        (CanonError::Overrun, "length runs past the input"),
        (CanonError::TooLong, "length above the limit"),
        (CanonError::BadUtf8, "invalid utf-8"),
        (CanonError::BadOption, "option tag is neither 0 nor 1"),
    ] {
        assert_eq!(error.to_string(), text);
    }
}

#[test]
fn writer_raw_appends_unprefixed_bytes() {
    let mut w = Writer::new();
    w.raw(&[1, 2, 3]);
    assert_eq!(w.as_slice(), &[1, 2, 3]);
    // A chain keeps writing to the same writer.
    w.raw(&[4]).raw(&[5, 6]).u8(7);
    assert_eq!(w.finish(), vec![1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn writer_is_empty_tracks_its_content() {
    let mut w = Writer::new();
    assert!(w.is_empty());
    w.u8(0);
    assert!(!w.is_empty());
}

#[test]
fn writer_as_slice_is_what_was_written_so_far() {
    let mut w = Writer::new();
    assert_eq!(w.as_slice(), &[] as &[u8]);
    w.u32(0x0a0b_0c0d).u8(9);
    assert_eq!(w.as_slice(), &[0x0a, 0x0b, 0x0c, 0x0d, 9]);
    assert_eq!(w.finish(), vec![0x0a, 0x0b, 0x0c, 0x0d, 9]);
}

#[test]
fn reader_reports_the_limit_it_was_given() {
    assert_eq!(Reader::new(&[], 7).max_len(), 7);
    assert_eq!(Reader::new(&[1, 2], 4096).max_len(), 4096);
}

#[test]
fn length_prefix_equal_to_max_is_allowed() {
    // The limit is inclusive: a prefix of exactly max_len passes, one more does not.
    assert_eq!(Reader::new(&[0, 0, 0, 3], 3).count(), Ok(3));
    assert_eq!(
        Reader::new(&[0, 0, 0, 4], 3).count(),
        Err(CanonError::TooLong)
    );
    let mut r = Reader::new(&[0, 0, 0, 2, 0xaa, 0xbb], 2);
    assert_eq!(r.bytes(), Ok(&[0xaa, 0xbb][..]));
    assert_eq!(
        from_bytes::<Vec<u8>>(&[0, 0, 0, 2, 1, 2], 6),
        Ok(vec![1, 2])
    );
}

#[test]
fn a_borrowed_str_encodes_like_a_string() {
    assert_eq!(to_bytes("hi"), vec![0, 0, 0, 2, b'h', b'i']);
    assert_eq!(to_bytes("hi"), to_bytes(&"hi".to_string()));
    assert_eq!(to_bytes(""), vec![0, 0, 0, 0]);
}
