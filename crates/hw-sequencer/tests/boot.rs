// SPDX-License-Identifier: Apache-2.0

use hw_sequencer::boot::http_timeout;
use hw_types::config::Config;
use std::time::Duration;

#[test]
fn http_timeout_is_the_scenario_budget_in_seconds() {
    let mut c = Config::default();
    c.demo.max_scenario_secs = 37;
    assert_eq!(http_timeout(&c), Duration::from_secs(37));
    c.demo.max_scenario_secs = 5;
    assert_eq!(http_timeout(&c), Duration::from_secs(5));
}

#[test]
fn http_timeout_is_at_least_one_second() {
    let mut c = Config::default();
    c.demo.max_scenario_secs = 0;
    assert_eq!(http_timeout(&c), Duration::from_secs(1));
}
