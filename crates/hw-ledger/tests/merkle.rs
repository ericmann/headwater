// SPDX-License-Identifier: Apache-2.0

use hw_ledger::hashes::node_hash;
use hw_ledger::merkle::{merkle_path, merkle_root, root_from_path};
use proptest::prelude::*;

fn leaf(i: u8) -> [u8; 32] {
    [i; 32]
}

#[test]
fn single_leaf_root_is_the_leaf() {
    assert_eq!(merkle_root(&[leaf(1)]), Some(leaf(1)));
    assert_eq!(merkle_path(&[leaf(1)], 0), Some(vec![]));
}

#[test]
fn two_and_three_leaf_roots_match_hand_computation() {
    let (a, b, c) = (leaf(1), leaf(2), leaf(3));
    assert_eq!(merkle_root(&[a, b]), Some(node_hash(&a, &b)));
    assert_eq!(
        merkle_root(&[a, b, c]),
        Some(node_hash(&node_hash(&a, &b), &c))
    );
}

#[test]
fn odd_node_is_promoted_unchanged() {
    let l: Vec<_> = (1..=3).map(leaf).collect();
    // leaf 2 is promoted: its path has only the left subtree
    let p = merkle_path(&l, 2).unwrap();
    assert_eq!(p, vec![node_hash(&l[0], &l[1])]);
    assert_eq!(root_from_path(l[2], 2, 3, &p), merkle_root(&l));
}

#[test]
fn empty_tree_has_no_root() {
    assert_eq!(merkle_root(&[]), None);
    assert_eq!(merkle_path(&[], 0), None);
}

fn leaves(n: usize, seed: u8) -> Vec<[u8; 32]> {
    (0..n)
        .map(|i| {
            [
                seed.wrapping_add(i as u8),
                i as u8,
                seed,
                7,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ]
        })
        .collect()
}

proptest! {
    #[test]
    fn every_path_reproduces_the_root(n in 1usize..=200, seed in any::<u8>()) {
        let l = leaves(n, seed);
        let root = merkle_root(&l).unwrap();
        for i in 0..n {
            let p = merkle_path(&l, i).unwrap();
            prop_assert_eq!(root_from_path(l[i], i as u32, n as u32, &p), Some(root));
        }
    }

    #[test]
    fn path_for_wrong_leaf_or_index_does_not_reproduce_root(n in 2usize..=100, seed in any::<u8>(), i in 0usize..100) {
        let l = leaves(n, seed);
        let i = i % n;
        let root = merkle_root(&l).unwrap();
        let p = merkle_path(&l, i).unwrap();
        let mut bad = l[i];
        bad[31] ^= 1;
        prop_assert_ne!(root_from_path(bad, i as u32, n as u32, &p), Some(root));
        let j = (i + 1) % n;
        prop_assert_ne!(root_from_path(l[i], j as u32, n as u32, &p), Some(root));
    }

    #[test]
    fn wrong_length_path_is_rejected(n in 2usize..=100, seed in any::<u8>(), i in 0usize..100) {
        let l = leaves(n, seed);
        let i = i % n;
        let mut p = merkle_path(&l, i).unwrap();
        let mut longer = p.clone();
        longer.push([0; 32]);
        prop_assert_eq!(root_from_path(l[i], i as u32, n as u32, &longer), None);
        p.pop();
        prop_assert_eq!(root_from_path(l[i], i as u32, n as u32, &p), None);
    }
}
