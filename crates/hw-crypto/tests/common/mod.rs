// SPDX-License-Identifier: Apache-2.0

use hw_types::hexfmt;
use std::collections::BTreeMap;

/// Blank-line-separated blocks of `name = hex` lines; `#` comments are ignored.
pub fn parse_vectors(text: &str) -> Vec<BTreeMap<String, Vec<u8>>> {
    let mut out = Vec::new();
    let mut cur = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        if line.is_empty() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        let (k, v) = line.split_once('=').expect("vector line is name = hex");
        cur.insert(
            k.trim().to_string(),
            hexfmt::decode(v.trim()).expect("vector value is hex"),
        );
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}
