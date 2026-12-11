// SPDX-License-Identifier: Apache-2.0

//! The one encoder for hashed or signed bytes (PROTO section 2).
//!
//! Integers are big-endian, byte strings and strings are `u32(len) || bytes`,
//! lists are `u32(count) || items`, enums are `u8(index) || fields`, options are
//! `u8(0)` or `u8(1) || value`. Decoding rejects trailing bytes, unknown variants,
//! lengths running past the input, lengths above the caller's `max_len` and records
//! nested deeper than any record of the protocol nests.

use std::collections::BTreeSet;

/// Guard against a decoder that recurses without end on input that nests evidence
/// bundles inside one another; not a protocol rule. The deepest record the protocol
/// defines is a `Reclaim`, which nests two (PROTO 15.3).
const MAX_NESTING: u8 = 4;

/// Why a decode failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanonError {
    TrailingBytes,
    UnknownVariant,
    Overrun,
    TooLong,
    BadUtf8,
    BadOption,
    BadBool,
    TooDeep,
    /// A list that must be in strictly ascending order is not.
    Unsorted,
}

impl std::fmt::Display for CanonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            CanonError::TrailingBytes => "trailing bytes",
            CanonError::UnknownVariant => "unknown variant index",
            CanonError::Overrun => "length runs past the input",
            CanonError::TooLong => "length above the limit",
            CanonError::BadUtf8 => "invalid utf-8",
            CanonError::BadOption => "option tag is neither 0 nor 1",
            CanonError::BadBool => "boolean byte is neither 0 nor 1",
            CanonError::TooDeep => "records nested too deeply",
            CanonError::Unsorted => "list is not in strictly ascending order",
        };
        f.write_str(s)
    }
}

impl std::error::Error for CanonError {}

/// Append-only encoder.
#[derive(Clone, Debug, Default)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.buf.push(v);
        self
    }

    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    /// A fixed-size array, written raw with no length prefix.
    pub fn array<const N: usize>(&mut self, v: &[u8; N]) -> &mut Self {
        self.buf.extend_from_slice(v);
        self
    }

    /// Raw bytes with no prefix (the caller owns the framing).
    pub fn raw(&mut self, v: &[u8]) -> &mut Self {
        self.buf.extend_from_slice(v);
        self
    }

    /// `u32(len) || bytes`.
    pub fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.count(v.len());
        self.buf.extend_from_slice(v);
        self
    }

    /// `u32(len) || utf-8`.
    pub fn str(&mut self, v: &str) -> &mut Self {
        self.bytes(v.as_bytes())
    }

    /// A list count or length prefix. Saturates at `u32::MAX` (no record is that large).
    pub fn count(&mut self, n: usize) -> &mut Self {
        self.u32(u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// An enum variant index.
    pub fn variant(&mut self, index: u8) -> &mut Self {
        self.u8(index)
    }

    /// An optional value: `u8(0)` or `u8(1) || value`.
    pub fn option<T: Encode>(&mut self, v: &Option<T>) -> &mut Self {
        match v {
            None => self.u8(0),
            Some(x) => {
                self.u8(1);
                x.encode(self);
                self
            }
        }
    }

    /// Any encodable value.
    pub fn put<T: Encode + ?Sized>(&mut self, v: &T) -> &mut Self {
        v.encode(self);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn finish(self) -> Vec<u8> {
        self.buf
    }
}

/// Bounds-checked decoder over a byte slice.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    max_len: u32,
    depth: u8,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8], max_len: u32) -> Self {
        Self {
            data,
            pos: 0,
            max_len,
            depth: 0,
        }
    }

    pub fn max_len(&self) -> u32 {
        self.max_len
    }

    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    /// Take `n` raw bytes.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], CanonError> {
        if n > self.remaining() {
            return Err(CanonError::Overrun);
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    pub fn u8(&mut self) -> Result<u8, CanonError> {
        Ok(self.take(1)?[0])
    }

    pub fn u32(&mut self) -> Result<u32, CanonError> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn u64(&mut self) -> Result<u64, CanonError> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_be_bytes(a))
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], CanonError> {
        let b = self.take(N)?;
        let mut a = [0u8; N];
        a.copy_from_slice(b);
        Ok(a)
    }

    /// A length prefix, checked against `max_len`.
    pub fn count(&mut self) -> Result<usize, CanonError> {
        let n = self.u32()?;
        if n > self.max_len {
            return Err(CanonError::TooLong);
        }
        Ok(n as usize)
    }

    /// `u32(len) || bytes`, borrowed.
    pub fn bytes(&mut self) -> Result<&'a [u8], CanonError> {
        let n = self.count()?;
        self.take(n)
    }

    pub fn str(&mut self) -> Result<&'a str, CanonError> {
        std::str::from_utf8(self.bytes()?).map_err(|_| CanonError::BadUtf8)
    }

    /// An enum variant index below `count`.
    pub fn variant(&mut self, count: u8) -> Result<u8, CanonError> {
        let v = self.u8()?;
        if v >= count {
            return Err(CanonError::UnknownVariant);
        }
        Ok(v)
    }

    pub fn option<T: Decode>(&mut self) -> Result<Option<T>, CanonError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(T::decode(self)?)),
            _ => Err(CanonError::BadOption),
        }
    }

    pub fn get<T: Decode>(&mut self) -> Result<T, CanonError> {
        T::decode(self)
    }

    /// Decode a value that may contain a value of its own kind, one level deeper.
    pub fn nested<T: Decode>(&mut self) -> Result<T, CanonError> {
        if self.depth >= MAX_NESTING {
            return Err(CanonError::TooDeep);
        }
        self.depth += 1;
        let v = T::decode(self);
        self.depth -= 1;
        v
    }

    /// A `list<u8>` whose items must be strictly ascending (no duplicate): the wire form
    /// of an algorithm list (PROTO section 12).
    pub fn ascending_u8_list(&mut self) -> Result<Vec<u8>, CanonError> {
        let n = self.count()?;
        let items = self.take(n)?;
        if items.windows(2).any(|w| w[0] >= w[1]) {
            return Err(CanonError::Unsorted);
        }
        Ok(items.to_vec())
    }

    pub fn finish(&self) -> Result<(), CanonError> {
        if self.remaining() == 0 {
            Ok(())
        } else {
            Err(CanonError::TrailingBytes)
        }
    }
}

pub trait Encode {
    fn encode(&self, w: &mut Writer);
}

pub trait Decode: Sized {
    fn decode(r: &mut Reader) -> Result<Self, CanonError>;
}

pub fn to_bytes<T: Encode + ?Sized>(v: &T) -> Vec<u8> {
    let mut w = Writer::new();
    v.encode(&mut w);
    w.finish()
}

/// Decode one value from the whole of `bytes`. `max_len` is `limits.max_record_bytes`
/// and bounds both the total input and every length prefix.
pub fn from_bytes<T: Decode>(bytes: &[u8], max_len: u32) -> Result<T, CanonError> {
    if bytes.len() > max_len as usize {
        return Err(CanonError::TooLong);
    }
    let mut r = Reader::new(bytes, max_len);
    let v = T::decode(&mut r)?;
    r.finish()?;
    Ok(v)
}

impl Encode for u8 {
    fn encode(&self, w: &mut Writer) {
        w.u8(*self);
    }
}
impl Decode for u8 {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        r.u8()
    }
}
impl Encode for bool {
    fn encode(&self, w: &mut Writer) {
        w.u8(u8::from(*self));
    }
}
impl Decode for bool {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        match r.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(CanonError::BadBool),
        }
    }
}
impl Encode for u32 {
    fn encode(&self, w: &mut Writer) {
        w.u32(*self);
    }
}
impl Decode for u32 {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        r.u32()
    }
}
impl Encode for u64 {
    fn encode(&self, w: &mut Writer) {
        w.u64(*self);
    }
}
impl Decode for u64 {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        r.u64()
    }
}
impl<const N: usize> Encode for [u8; N] {
    fn encode(&self, w: &mut Writer) {
        w.array(self);
    }
}
impl<const N: usize> Decode for [u8; N] {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        r.array()
    }
}
impl Encode for String {
    fn encode(&self, w: &mut Writer) {
        w.str(self);
    }
}
impl Decode for String {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(r.str()?.to_owned())
    }
}
impl Encode for str {
    fn encode(&self, w: &mut Writer) {
        w.str(self);
    }
}
impl Encode for Vec<u8> {
    fn encode(&self, w: &mut Writer) {
        w.bytes(self);
    }
}
impl Decode for Vec<u8> {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(r.bytes()?.to_vec())
    }
}
impl<T: Encode> Encode for Option<T> {
    fn encode(&self, w: &mut Writer) {
        w.option(self);
    }
}
impl<T: Decode> Decode for Option<T> {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        r.option()
    }
}
impl<T: Encode> Encode for BTreeSet<T> {
    fn encode(&self, w: &mut Writer) {
        w.count(self.len());
        for x in self {
            x.encode(w);
        }
    }
}

/// Decode `count` items; every item occupies at least one byte, so a count above
/// the remaining input is an overrun and nothing is allocated from it.
fn decode_items<T: Decode>(r: &mut Reader) -> Result<Vec<T>, CanonError> {
    let n = r.count()?;
    if n > r.remaining() {
        return Err(CanonError::Overrun);
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(T::decode(r)?);
    }
    Ok(out)
}

impl<T: Decode + Ord> Decode for BTreeSet<T> {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        Ok(decode_items::<T>(r)?.into_iter().collect())
    }
}

/// Lists of non-byte items. (`Vec<u8>` is a byte string and has its own impl; the
/// two impls are kept apart by the `ListItem` marker.)
pub trait ListItem {}

impl<T: Encode + ListItem> Encode for Vec<T> {
    fn encode(&self, w: &mut Writer) {
        w.count(self.len());
        for x in self {
            x.encode(w);
        }
    }
}
impl<T: Decode + ListItem> Decode for Vec<T> {
    fn decode(r: &mut Reader) -> Result<Self, CanonError> {
        decode_items(r)
    }
}

impl ListItem for u32 {}
impl ListItem for u64 {}
impl ListItem for String {}
impl<const N: usize> ListItem for [u8; N] {}
impl<T> ListItem for Option<T> {}
impl<T> ListItem for Vec<T> {}
