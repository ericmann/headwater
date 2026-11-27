// SPDX-License-Identifier: Apache-2.0

#[test]
fn notice_is_copied_unchanged() {
    assert_eq!(
        include_str!("../../../NOTICE"),
        include_str!("../../../docs/NOTICE.txt")
    );
}

#[test]
fn license_is_apache_2() {
    let l = include_str!("../../../LICENSE");
    assert!(l.contains("Apache License"));
    assert!(l.contains("Version 2.0, January 2004"));
}
