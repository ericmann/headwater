// SPDX-License-Identifier: Apache-2.0

//! The twenty evidence slots of SPEC 6.12, in the order SPEC gives them. A slot is either
//! the machine description, the values of a measurement (benchmark keys selected by prefix
//! and suffix) or the lines of some assertions of a scenario's transcript.

/// Where a slot's content comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// `machine.json`.
    Machine,
    /// The medians of the benchmark keys that start with a prefix and, when a suffix is
    /// given, end with it. `arithmetic` rows are computed, not measured.
    Measurement {
        number: u8,
        select: &'static [(&'static str, Option<&'static str>)],
        arithmetic: bool,
    },
    /// The lines of these assertions of one scenario, whole and verbatim.
    Transcript {
        scenario: &'static str,
        assertions: &'static [&'static str],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    /// A stable identifier, used in `slots.json` and in error messages.
    pub id: &'static str,
    pub title: &'static str,
    pub source: Source,
}

/// The slots, in SPEC 6.12's order.
pub const SLOTS: [Slot; 20] = [
    Slot {
        id: "machine",
        title: "Machine description",
        source: Source::Machine,
    },
    Slot {
        id: "m1",
        title: "Bytes per transaction per mode, authorization and whole envelope",
        source: Source::Measurement {
            number: 1,
            select: &[("sizes.", None)],
            arithmetic: false,
        },
    },
    Slot {
        id: "m2",
        title: "Sign and verify time per scheme, median and p99, including SLH-DSA",
        source: Source::Measurement {
            number: 2,
            select: &[("primitives.", None)],
            arithmetic: false,
        },
    },
    Slot {
        id: "m3",
        title: "In-process throughput per mode",
        source: Source::Measurement {
            number: 3,
            select: &[("inprocess.", None)],
            arithmetic: false,
        },
    },
    Slot {
        id: "m4",
        title: "End-to-end throughput, p50 and p99 latency per mode",
        source: Source::Measurement {
            number: 4,
            select: &[("e2e.", None)],
            arithmetic: false,
        },
    },
    Slot {
        id: "m5",
        title: "Throughput per party at each lane count",
        source: Source::Measurement {
            number: 5,
            select: &[("lane_sweep.", Some(".tps_per_party"))],
            arithmetic: false,
        },
    },
    Slot {
        id: "m6",
        title: "Single-use key derivation rate, both curves",
        source: Source::Measurement {
            number: 6,
            select: &[("derivation.", None)],
            arithmetic: false,
        },
    },
    Slot {
        id: "m7",
        title: "Delegation bytes and verify time per root algorithm; re-anchor count during the sweep",
        source: Source::Measurement {
            number: 7,
            select: &[("delegations.", None), ("lane_sweep.", Some(".reanchors"))],
            arithmetic: false,
        },
    },
    Slot {
        id: "m8",
        title: "Storage per day per mode, labelled arithmetic",
        source: Source::Measurement {
            number: 8,
            select: &[("storage.", None)],
            arithmetic: true,
        },
    },
    Slot {
        id: "m9",
        title: "Merkle-variant extra bytes, labelled arithmetic",
        source: Source::Measurement {
            number: 9,
            select: &[("merkle.", None)],
            arithmetic: true,
        },
    },
    Slot {
        id: "s5",
        title: "An evidence bundle verifying offline, and failing after a one-bit change",
        source: Source::Transcript {
            scenario: "S5",
            assertions: &["S5-E1", "S5-E2"],
        },
    },
    Slot {
        id: "s6",
        title: "The unauthorized transfer and forged create rejected, then the real transfer with the issuer as signatory",
        source: Source::Transcript {
            scenario: "S6",
            assertions: &["S6-E1", "S6-E2"],
        },
    },
    Slot {
        id: "s7",
        title: "The dropped submission, the mismatches, the re-anchor, the measured gap, the late delivery rejected",
        source: Source::Transcript {
            scenario: "S7",
            assertions: &["S7-E2", "S7-E3", "S7-E4"],
        },
    },
    Slot {
        id: "s8-sequence",
        title: "One member rejected, two accepted, classical transfers until the effective time, the first rejection, the Static lane, the transfer on a pre-cutover contract",
        source: Source::Transcript {
            scenario: "S8",
            assertions: &["S8-E1", "S8-E2", "S8-E3", "S8-E5"],
        },
    },
    Slot {
        id: "s8-digests",
        title: "The two state digests, equal",
        source: Source::Transcript {
            scenario: "S8",
            assertions: &["S8-E4"],
        },
    },
    Slot {
        id: "s8-authorization",
        title: "Authorization bytes before and after the cutover",
        source: Source::Transcript {
            scenario: "S8",
            assertions: &["S8-E6"],
        },
    },
    Slot {
        id: "s10-before",
        title: "Treasury created, execute refused at one approval, double approval refused, execute at two, the resulting Iou, the expired proposal",
        source: Source::Transcript {
            scenario: "S10",
            assertions: &["S10-E1", "S10-E2", "S10-E3", "S10-E5"],
        },
    },
    Slot {
        id: "s10-after",
        title: "The same sequence after quantum day on the same treasury contract id",
        source: Source::Transcript {
            scenario: "S10",
            assertions: &["S10-E6"],
        },
    },
    Slot {
        id: "s11",
        title: "Keys seen early by the tap with sealing on and with sealing off",
        source: Source::Transcript {
            scenario: "S11",
            assertions: &["S11-E5", "S11-E6"],
        },
    },
    Slot {
        id: "s12",
        title: "Both runs of the race with both intervals",
        source: Source::Transcript {
            scenario: "S12",
            assertions: &["S12-E1", "S12-E2"],
        },
    },
];

/// The unit of a benchmark value, from the field its key ends with.
pub fn unit_of(key: &str) -> &'static str {
    let field = key.rsplit('.').next().unwrap_or(key);
    match field {
        "bytes_per_day" => "bytes per day",
        "tps" | "tps_per_party" => "transactions per second",
        "apply_per_second" => "apply calls per second",
        "keys_per_second" => "keys per second",
        "p50_ms" | "p99_ms" => "milliseconds",
        "reanchors" => "re-anchors",
        f if f.ends_with("_ns") => "nanoseconds",
        f if f.ends_with("_bytes") => "bytes",
        _ => "",
    }
}

/// Whether `key` belongs to the measurement slot `select`.
pub fn selects(select: &[(&str, Option<&str>)], key: &str) -> bool {
    select
        .iter()
        .any(|(prefix, suffix)| key.starts_with(prefix) && suffix.is_none_or(|s| key.ends_with(s)))
}
