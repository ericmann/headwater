// SPDX-License-Identifier: Apache-2.0

//! Transcript lines in the `docs/scenarios.md` format, printed to stdout.
//! Every expectation is also a hard assertion.

use hw_types::reject::Outcome;

pub struct Transcript {
    id: &'static str,
}

impl Transcript {
    pub fn new(id: &'static str) -> Self {
        Transcript { id }
    }

    pub fn submit(&self, t: u64, what: &str) {
        println!("[{}] t={} submit {}", self.id, t, what);
    }

    pub fn outcome(&self, t: u64, outcome: Outcome, batch: u64) {
        println!("[{}] t={} outcome={} batch={}", self.id, t, outcome, batch);
    }

    /// A measured value, printed as the ledger produced it.
    pub fn measured(&self, name: &str, value: impl std::fmt::Display) {
        println!("[{}] measured {}={}", self.id, name, value);
    }

    /// Print `PASS` or `FAIL` for one expectation and assert it.
    pub fn expect(&self, ok: bool, what: &str) {
        if ok {
            println!("[{}] PASS {}", self.id, what);
        } else {
            println!("[{}] FAIL {}", self.id, what);
        }
        assert!(ok, "[{}] expectation failed: {}", self.id, what);
    }
}
