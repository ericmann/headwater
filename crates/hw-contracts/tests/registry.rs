// SPDX-License-Identifier: Apache-2.0

use hw_contracts::Registry;

#[test]
fn builtin_registry_has_the_four_templates() {
    let r = Registry::builtin();
    assert_eq!(r.names(), vec!["Iou", "Proposal", "Swap", "Treasury"]);
    assert!(r.get("Swap").is_some());
    assert!(r.get("Treasury").is_some());
    assert!(r.get("Proposal").is_some());
    assert!(r.get("Nope").is_none());
}
