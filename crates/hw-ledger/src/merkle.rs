// SPDX-License-Identifier: Apache-2.0

//! Batch entry Merkle tree (PROTO section 8). An odd node at any level is
//! promoted unchanged; a promoted level contributes no path element.

use crate::hashes::node_hash;

fn next_level(level: &[[u8; 32]]) -> Vec<[u8; 32]> {
    level
        .chunks(2)
        .map(|c| {
            if c.len() == 2 {
                node_hash(&c[0], &c[1])
            } else {
                c[0]
            }
        })
        .collect()
}

/// Root of the tree over `leaves`; `None` when there are no leaves.
pub fn merkle_root(leaves: &[[u8; 32]]) -> Option<[u8; 32]> {
    if leaves.is_empty() {
        return None;
    }
    let mut level = leaves.to_vec();
    while level.len() > 1 {
        level = next_level(&level);
    }
    Some(level[0])
}

/// Inclusion path for the leaf at `index`; `None` when out of range.
pub fn merkle_path(leaves: &[[u8; 32]], index: usize) -> Option<Vec<[u8; 32]>> {
    if index >= leaves.len() {
        return None;
    }
    let mut level = leaves.to_vec();
    let mut idx = index;
    let mut path = Vec::new();
    while level.len() > 1 {
        let sib = idx ^ 1;
        if sib < level.len() {
            path.push(level[sib]);
        }
        level = next_level(&level);
        idx /= 2;
    }
    Some(path)
}

/// Recompute the root from a leaf, its index, the leaf count and a path.
/// `None` if the index is out of range or the path length is wrong.
pub fn root_from_path(
    leaf: [u8; 32],
    index: u32,
    count: u32,
    path: &[[u8; 32]],
) -> Option<[u8; 32]> {
    if index >= count {
        return None;
    }
    let mut idx = u64::from(index);
    let mut n = u64::from(count);
    let mut acc = leaf;
    let mut used = 0usize;
    while n > 1 {
        let sib = idx ^ 1;
        if sib < n {
            let s = path.get(used)?;
            used += 1;
            acc = if idx & 1 == 0 {
                node_hash(&acc, s)
            } else {
                node_hash(s, &acc)
            };
        }
        idx /= 2;
        n = n.div_ceil(2);
    }
    if used == path.len() { Some(acc) } else { None }
}
