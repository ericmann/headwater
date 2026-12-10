// SPDX-License-Identifier: Apache-2.0

//! The benchmark report: `docs/bench/RESULTS.md`, rendered from `results.json`. Every
//! number in it is read from the results; none is typed here. A measurement missing
//! from the file is stated as not measured, never omitted and never invented.

use crate::domain_scaling::SHARED_CORES;
use crate::median::Median;
use crate::model::Results;
use crate::model::{Driver, E2eRow, PROFILE_CNSA, ReassignSizeRow, ThroughputRow};
use hw_cli::benchkeys::lookup;
use serde_json::Value;

const NOT_MEASURED: &str = "Status: not measured in this run.";

fn line(out: &mut String, text: &str) {
    out.push_str(text);
    out.push('\n');
}

fn row(out: &mut String, cells: &[String]) {
    out.push_str("| ");
    out.push_str(&cells.join(" | "));
    out.push_str(" |\n");
}

fn header(out: &mut String, columns: &[&str]) {
    row(
        out,
        &columns.iter().map(|c| (*c).to_string()).collect::<Vec<_>>(),
    );
    row(
        out,
        &columns
            .iter()
            .map(|_| "---".to_string())
            .collect::<Vec<_>>(),
    );
}

/// One section: a heading, the machine and commit it was measured on, and either the
/// table or the statement that it was not measured.
fn section<T>(
    out: &mut String,
    results: &Results,
    heading: &str,
    note: Option<&str>,
    rows: Option<&[T]>,
    table: impl FnOnce(&mut String, &[T]),
) {
    out.push('\n');
    line(out, &format!("## {heading}"));
    out.push('\n');
    let m = &results.machine;
    line(
        out,
        &format!(
            "*Machine: {}; {} cores; commit {}.*",
            m.cpu_model, m.cores, m.commit
        ),
    );
    out.push('\n');
    if let Some(note) = note {
        line(out, note);
        out.push('\n');
    }
    match rows {
        Some(rows) if !rows.is_empty() => table(out, rows),
        _ => line(out, NOT_MEASURED),
    }
}

/// The reassignment size table, as the report prints it for a profile.
fn reassign_size_table(out: &mut String, rows: &[ReassignSizeRow]) {
    header(
        out,
        &[
            "lane",
            "domain link",
            "unassign",
            "evidence, 1",
            "evidence, 16",
            "evidence, 256",
            "assign",
            "reclaim",
            "attestation share (ppm)",
        ],
    );
    for r in rows {
        row(
            out,
            &[
                r.lane.clone(),
                r.domain_link_bytes.to_string(),
                r.unassign_bytes.to_string(),
                r.evidence_1_bytes.to_string(),
                r.evidence_16_bytes.to_string(),
                r.evidence_256_bytes.to_string(),
                r.assign_bytes.to_string(),
                r.reclaim_bytes.to_string(),
                r.assign_attestation_share_ppm.to_string(),
            ],
        );
    }
}

/// The in-process throughput table.
fn inprocess_table(out: &mut String, rows: &[ThroughputRow]) {
    header(
        out,
        &[
            "mode",
            "transactions",
            "accepted",
            "apply calls per second",
            "note",
        ],
    );
    for r in rows {
        row(
            out,
            &[
                r.mode.clone(),
                r.transactions.to_string(),
                r.accepted.to_string(),
                r.apply_per_second.to_string(),
                if r.not_wired_into_ledger {
                    "signature check only, not wired into the ledger".to_string()
                } else {
                    String::new()
                },
            ],
        );
    }
}

/// The end-to-end table, for the default profile and for a `cnsa` domain alike.
fn e2e_table(out: &mut String, rows: &[E2eRow]) {
    header(
        out,
        &[
            "mode",
            "parties",
            "duration secs",
            "accepted",
            "transactions per second",
            "p50 ms",
            "p99 ms",
            "driver",
        ],
    );
    for r in rows {
        row(
            out,
            &[
                r.mode.clone(),
                r.parties.to_string(),
                r.duration_secs.to_string(),
                r.accepted.to_string(),
                r.tps.to_string(),
                r.p50_ms.to_string(),
                r.p99_ms.to_string(),
                r.driver
                    .as_ref()
                    .map_or_else(|| "not recorded".to_string(), Driver::summary),
            ],
        );
    }
}

/// Render the whole report. Pure: the same results always give the same text.
pub fn render(results: &Results) -> String {
    let mut out = String::new();
    line(&mut out, "# Headwater benchmark results");
    out.push('\n');
    line(
        &mut out,
        "Generated from `out/bench/results.json` by `hw-bench report`. Every number below is read from that file.",
    );
    out.push('\n');
    line(&mut out, "## Machine and run");
    out.push('\n');
    let m = &results.machine;
    header(&mut out, &["field", "value"]);
    for (k, v) in [
        ("CPU model", m.cpu_model.clone()),
        ("cores", m.cores.to_string()),
        ("memory (bytes)", m.memory_bytes.to_string()),
        ("kernel", m.kernel.clone()),
        ("container CPU limit", m.container_cpu_limit.clone()),
        ("container memory limit", m.container_memory_limit.clone()),
        ("commit", m.commit.clone()),
        ("Docker server version", m.docker_server_version.clone()),
        (
            "counts",
            if results.quick { "quick" } else { "full" }.to_string(),
        ),
    ] {
        row(&mut out, &[k.to_string(), v]);
    }
    out.push('\n');
    line(&mut out, "### Configuration");
    out.push('\n');
    header(&mut out, &["key", "value"]);
    for (k, v) in &results.config {
        row(&mut out, &[k.clone(), v.clone()]);
    }

    section(
        &mut out,
        results,
        "Measurement 1: bytes per transaction",
        Some(
            "Bytes on the wire and in the batch log for one `Iou` transfer, per mode. The Falcon-512 row is measured for size only and is not wired into the ledger.",
        ),
        results.sizes.as_deref(),
        |out, rows| {
            header(
                out,
                &[
                    "mode",
                    "authorization bytes",
                    "key, signature and next commitment bytes",
                    "envelope bytes",
                    "note",
                ],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.mode.clone(),
                        r.authorization_bytes.to_string(),
                        r.core_bytes.to_string(),
                        r.envelope_bytes.to_string(),
                        if r.not_wired_into_ledger {
                            "not wired into the ledger".to_string()
                        } else {
                            String::new()
                        },
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Reassignment record sizes",
        Some(
            "Canonical bytes of the records that link domains and move a contract between them, per lane algorithm. Evidence is of an unassign in a batch of 1, 16 and 256 entries; the assign and the reclaim carry bundles from one-entry batches. The last column is the share of the assign that is the source's ML-DSA-65 attestation.",
        ),
        results.reassign_sizes.as_deref(),
        reassign_size_table,
    );

    section(
        &mut out,
        results,
        "Sizes in a `cnsa` domain",
        Some(
            "Bytes of one `Iou` transfer on the lanes of a `cnsa` domain, and of the `Static` lanes that stand in after the quantum day in the other profiles. The key and signature column is what the authorization reveals: a `Static` lane reveals no key.",
        ),
        results.cnsa_sizes.as_deref(),
        |out, rows| {
            header(
                out,
                &[
                    "mode",
                    "authorization bytes",
                    "key, signature and next commitment bytes",
                    "envelope bytes",
                ],
            );
            for r in rows {
                row(
                    out,
                    &[
                        format!("{} ({})", r.mode, r.profile),
                        r.authorization_bytes.to_string(),
                        r.core_bytes.to_string(),
                        r.envelope_bytes.to_string(),
                    ],
                );
            }
            for r in results.static_lane_sizes.as_deref().unwrap_or_default() {
                row(
                    out,
                    &[
                        r.mode.clone(),
                        r.authorization_bytes.to_string(),
                        r.core_bytes.to_string(),
                        r.envelope_bytes.to_string(),
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Records of a `cnsa` domain",
        Some(
            "The ordering key's attestation, what sealing adds to an envelope, one evidence bundle and the genesis, in bytes.",
        ),
        results.cnsa_totals.as_deref(),
        |out, rows| {
            header(
                out,
                &[
                    "profile",
                    "attestation",
                    "sealing overhead",
                    "evidence, 1",
                    "genesis",
                ],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.profile.clone(),
                        r.attestation_bytes.to_string(),
                        r.sealed2_overhead_bytes.to_string(),
                        r.evidence_bytes.to_string(),
                        r.genesis2_bytes.to_string(),
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Reassignment record sizes in a `cnsa` domain",
        Some(
            "The records of a reassignment between two `cnsa` domains, per lane algorithm; the columns are those of the table above, and the last is the share of the assign that is the source's attestation.",
        ),
        results.cnsa_reassign_sizes.as_deref(),
        reassign_size_table,
    );

    let cores = results.machine.cores;
    section(
        &mut out,
        results,
        "Domain scaling",
        Some(&format!(
            "Accepted transactions per second added over independent domains, each with its own sequencer and participants under the end-to-end workload of measurement 4, all on one host of {cores} cores. {SHARED_CORES}"
        )),
        results.domains.as_deref(),
        |out, rows| {
            header(
                out,
                &[
                    "domains",
                    "mode",
                    "cores of the host",
                    "accepted",
                    "transactions per second",
                    "driver of each domain",
                ],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.domains.to_string(),
                        r.mode.clone(),
                        cores.to_string(),
                        r.accepted.to_string(),
                        r.tps.to_string(),
                        r.driver.summary(),
                    ],
                );
            }
        },
    );
    section(
        &mut out,
        results,
        "Reassignment round trips",
        Some(
            "Moves of one contract from `coop` to `main` through compose, at the batch interval shown. Latency is from the request that submits the unassign until the assign is seen accepted, read from the benchmark's wall clock.",
        ),
        results.reassign.as_deref(),
        |out, rows| {
            header(
                out,
                &[
                    "route",
                    "contracts",
                    "in flight",
                    "batch interval (ms)",
                    "round trips per second",
                    "p50 (ms)",
                    "p99 (ms)",
                ],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.route.clone(),
                        r.count.to_string(),
                        r.in_flight.to_string(),
                        r.batch_interval_ms.to_string(),
                        r.round_trips_per_second.to_string(),
                        r.p50_ms.to_string(),
                        r.p99_ms.to_string(),
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Accumulating authorization",
        Some(
            "One complete k-of-n round against an existing `Treasury`: `Propose`, k `Approve`s and `Execute`, one authorization each on a `p256` lane, signed and applied in process. The create is not part of a round.",
        ),
        results.accumulating.as_deref(),
        |out, rows| {
            header(
                out,
                &[
                    "round",
                    "submissions",
                    "envelope bytes of a round",
                    "wall time of a round (ms)",
                    "envelope bytes of the create",
                ],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.round.clone(),
                        r.submissions.to_string(),
                        r.envelope_bytes.to_string(),
                        r.wall_ms.to_string(),
                        r.create_bytes.to_string(),
                    ],
                );
            }
        },
    );

    out.push('\n');
    line(&mut out, "### Key and signature sizes per scheme");
    out.push('\n');
    match results.schemes.as_deref() {
        Some(rows) if !rows.is_empty() => {
            header(&mut out, &["scheme", "public key bytes", "signature bytes"]);
            for r in rows {
                row(
                    &mut out,
                    &[
                        r.scheme.clone(),
                        r.pk_bytes.to_string(),
                        r.sig_bytes.to_string(),
                    ],
                );
            }
        }
        _ => line(&mut out, "Scheme sizes were not taken in this run."),
    }

    section(
        &mut out,
        results,
        "Measurement 2: sign and verify time per scheme",
        Some("Single thread, nanoseconds per operation."),
        results.primitives.as_deref(),
        |out, rows| {
            header(
                out,
                &["scheme", "operation", "operations", "median ns", "p99 ns"],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.scheme.clone(),
                        r.operation.clone(),
                        r.count.to_string(),
                        r.median_ns.to_string(),
                        r.p99_ns.to_string(),
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Measurement 3: in-process throughput",
        Some(
            "`apply` calls per second through `build_batch`, single thread, submissions pre-signed. The Falcon-512 row is a signature check without the ledger, which has no such lane.",
        ),
        results.inprocess.as_deref(),
        inprocess_table,
    );

    section(
        &mut out,
        results,
        "In-process throughput in a `cnsa` domain",
        Some(
            "The same measurement in a domain of the `cnsa` profile: P-384 `Chain` lanes and ML-DSA-87 `Static` lanes, batches attested with ML-DSA-87.",
        ),
        results.cnsa_inprocess.as_deref(),
        inprocess_table,
    );

    section(
        &mut out,
        results,
        "Sealing sets",
        Some(
            "Microseconds for one seal and one open of a small plaintext under each sealing set: the classical exchange, the KEM and the AEAD together. Single thread, median.",
        ),
        results.kem.as_deref(),
        |out, rows| {
            header(
                out,
                &["set", "operations", "seal median us", "open median us"],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.scheme.clone(),
                        r.count.to_string(),
                        r.encapsulate_us.to_string(),
                        r.decapsulate_us.to_string(),
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Measurement 4: end-to-end throughput and latency",
        Some(
            "Accepted transactions per second through compose, and submit-to-batch latency percentiles.",
        ),
        results.e2e.as_deref(),
        e2e_table,
    );

    section(
        &mut out,
        results,
        "End-to-end throughput and latency in a `cnsa` domain",
        Some(
            "The same driver against a domain of the `cnsa` profile, started empty for each mode: P-384 `Chain` lanes and ML-DSA-87 `Static` lanes. The duration column says how long each mode was measured; when it is shorter than the default profile's, the run halved it for these steps and the throughput is still per second.",
        ),
        results.cnsa_e2e.as_deref(),
        e2e_table,
    );

    section(
        &mut out,
        results,
        "Measurement 5: lane sweep",
        Some(
            "End-to-end throughput per party against the number of lanes, with the re-anchors observed during it.",
        ),
        results.lane_sweep.as_deref(),
        |out, rows| {
            header(
                out,
                &[
                    "mode",
                    "lanes",
                    "transactions per second per party",
                    "re-anchors",
                ],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.mode.clone(),
                        r.lanes.to_string(),
                        r.tps_per_party.to_string(),
                        r.reanchors.to_string(),
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Measurement 6: single-use key derivation",
        Some("Keys derived per second, per lane algorithm."),
        results.derivation.as_deref(),
        |out, rows| {
            header(out, &["algorithm", "keys derived", "keys per second"]);
            for r in rows {
                row(
                    out,
                    &[
                        r.alg.clone(),
                        r.count.to_string(),
                        r.keys_per_second.to_string(),
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Measurement 7: delegation cost",
        Some(
            "Bytes and verify time of one delegation, per root algorithm. The re-anchors observed during the lane sweep are in the last column of its table.",
        ),
        results.delegations.as_deref(),
        |out, rows| {
            header(
                out,
                &[
                    "root algorithm",
                    "delegation bytes",
                    "verifications",
                    "verify median ns",
                    "verify p99 ns",
                ],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.root_alg.clone(),
                        r.delegation_bytes.to_string(),
                        r.verify_count.to_string(),
                        r.verify_median_ns.to_string(),
                        r.verify_p99_ns.to_string(),
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Measurement 8: storage arithmetic",
        Some(
            "Bytes per day at the target rate, computed from measurement 1; arithmetic, not measured.",
        ),
        results.storage.as_deref(),
        |out, rows| {
            header(
                out,
                &[
                    "mode",
                    "envelope bytes",
                    "target transactions per second",
                    "bytes per day",
                    "kind",
                ],
            );
            for r in rows {
                row(
                    out,
                    &[
                        r.mode.clone(),
                        r.envelope_bytes.to_string(),
                        r.target_tps.to_string(),
                        r.bytes_per_day.to_string(),
                        r.kind.clone(),
                    ],
                );
            }
        },
    );

    section(
        &mut out,
        results,
        "Measurement 9: Merkle-variant arithmetic",
        Some(
            "Extra bytes per delegation for a Merkle variant, one hash per level of the tree; arithmetic, the variant is not built.",
        ),
        results.merkle.as_deref(),
        |out, rows| {
            header(out, &["log2 of N", "N", "extra bytes", "kind"]);
            for r in rows {
                row(
                    out,
                    &[
                        r.log2_n.to_string(),
                        r.n.to_string(),
                        r.extra_bytes.to_string(),
                        r.kind.clone(),
                    ],
                );
            }
        },
    );

    out.push('\n');
    line(&mut out, "## What this report is");
    out.push('\n');
    line(
        &mut out,
        "This is one machine, one ordering node and Rust reference implementations. The numbers show how the design behaves on that machine; they are not a claim about other hardware, a replicated ordering service or optimised implementations.",
    );
    out
}

/// The measurement sections of the side-by-side report: heading, note and the key prefixes
/// (as `hw_cli::benchkeys` names them) whose values belong in it.
const SIDE_SECTIONS: [(&str, &str, &[&str]); 13] = [
    (
        "Measurement 1: bytes per transaction",
        "Bytes on the wire and in the batch log for one `Iou` transfer, per mode, and the key and signature bytes of each scheme.",
        &["sizes.", "schemes."],
    ),
    (
        "Reassignment record sizes",
        "Canonical bytes of the records that link domains and move a contract between them, per lane algorithm, and the share of the assign that is the source's attestation in parts per million.",
        &["reassign_sizes."],
    ),
    (
        "Accumulating authorization",
        "Envelope bytes and wall time of one complete k-of-n round, and the bytes of the create that precedes the rounds.",
        &["accumulating."],
    ),
    (
        "Domain scaling",
        "Accepted transactions per second added over independent domains on one host. Domains on one host share its cores, so the number is a floor on what separate hosts would give, not a prediction.",
        &["domains."],
    ),
    (
        "Reassignment round trips",
        "Moves from `coop` to `main` per second, and the wall-clock latency from unassign submitted to assign accepted.",
        &["reassign."],
    ),
    (
        "Measurement 2: sign and verify time per scheme",
        "Single thread, nanoseconds per operation.",
        &["primitives."],
    ),
    (
        "Measurement 3: in-process throughput",
        "`apply` calls per second through `build_batch`, single thread, submissions pre-signed.",
        &["inprocess."],
    ),
    (
        "Measurement 4: end-to-end throughput and latency",
        "Accepted transactions per second through compose, and submit-to-batch latency percentiles.",
        &["e2e."],
    ),
    (
        "Measurement 5: lane sweep",
        "End-to-end throughput per party against the number of lanes, with the re-anchors observed during it.",
        &["lane_sweep."],
    ),
    (
        "Measurement 6: single-use key derivation",
        "Keys derived per second, per lane algorithm.",
        &["derivation."],
    ),
    (
        "Measurement 7: delegation cost",
        "Bytes and verify time of one delegation, per root algorithm.",
        &["delegations."],
    ),
    (
        "Measurement 8: storage arithmetic",
        "Bytes per day at the target rate, computed from measurement 1; arithmetic, not measured.",
        &["storage."],
    ),
    (
        "Measurement 9: Merkle-variant arithmetic",
        "Extra bytes per delegation for a Merkle variant, one hash per level of the tree; arithmetic, the variant is not built.",
        &["merkle."],
    ),
];

/// What drove the mode an `e2e.<mode>.<value>` or `e2e.cnsa.<mode>.<value>` key belongs to,
/// from the first run.
fn driver_of(runs: &[Results], key: &str) -> String {
    let mut parts = key.split('.').skip(1);
    let first = parts.next();
    let (rows, mode) = if first == Some(PROFILE_CNSA) {
        (runs.first().and_then(|r| r.cnsa_e2e.as_ref()), parts.next())
    } else {
        (runs.first().and_then(|r| r.e2e.as_ref()), first)
    };
    rows.and_then(|rows| rows.iter().find(|r| Some(r.mode.as_str()) == mode))
        .and_then(|r| r.driver.as_ref())
        .map_or_else(|| "not recorded".to_string(), Driver::summary)
}

/// One row of the profile comparison table: where each of its cells is read from.
struct ComparisonRow {
    label: &'static str,
    envelope: &'static str,
    in_process: &'static str,
    sign: &'static str,
    verify: &'static str,
}

/// The six rows of the comparison table, `default` first: every other row is relative to it.
const COMPARISON_ROWS: [ComparisonRow; 6] = [
    ComparisonRow {
        label: "default (P-256)",
        envelope: "sizes.headwater-p256.envelope_bytes",
        in_process: "inprocess.headwater-p256.apply_per_second",
        sign: "primitives.p256.sign.median_ns",
        verify: "primitives.p256.verify.median_ns",
    },
    ComparisonRow {
        label: "default with Ed25519 lanes",
        envelope: "sizes.headwater-ed25519.envelope_bytes",
        in_process: "inprocess.headwater-ed25519.apply_per_second",
        sign: "primitives.ed25519.sign.median_ns",
        verify: "primitives.ed25519.verify.median_ns",
    },
    ComparisonRow {
        label: "cnsa (P-384)",
        envelope: "sizes.cnsa.headwater-p384.envelope_bytes",
        in_process: "inprocess.cnsa.headwater-p384.apply_per_second",
        sign: "primitives.p384.sign.median_ns",
        verify: "primitives.p384.verify.median_ns",
    },
    ComparisonRow {
        label: "direct ML-DSA-44",
        envelope: "sizes.direct-mldsa44.envelope_bytes",
        in_process: "inprocess.direct-mldsa44.apply_per_second",
        sign: "primitives.ml-dsa-44.sign.median_ns",
        verify: "primitives.ml-dsa-44.verify.median_ns",
    },
    ComparisonRow {
        label: "direct ML-DSA-87",
        envelope: "sizes.cnsa.headwater-static-ml-dsa-87.envelope_bytes",
        in_process: "inprocess.direct-mldsa87.apply_per_second",
        sign: "primitives.ml-dsa-87.sign.median_ns",
        verify: "primitives.ml-dsa-87.verify.median_ns",
    },
    ComparisonRow {
        label: "direct Falcon-512",
        envelope: "sizes.direct-falcon512.envelope_bytes",
        in_process: "inprocess.direct-falcon512.apply_per_second",
        sign: "primitives.falcon-512.sign.median_ns",
        verify: "primitives.falcon-512.verify.median_ns",
    },
];

/// The rows of the after-quantum-day table: the label and the mode of each `Static` lane.
const AFTER_QUANTUM_DAY_ROWS: [(&str, &str); 3] = [
    ("ml-dsa-44", "sizes.headwater-static-ml-dsa-44"),
    ("ml-dsa-65", "sizes.headwater-static-ml-dsa-65"),
    ("ml-dsa-87", "sizes.cnsa.headwater-static-ml-dsa-87"),
];

/// The two tables of SPEC 6.5, as Markdown and as CSV, from a median only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileTables {
    pub comparison_md: String,
    pub comparison_csv: String,
    pub after_quantum_day_md: String,
    pub after_quantum_day_csv: String,
}

/// What a table says under it: the machine, the commit, what a cell is, and the halving of
/// the `cnsa` end-to-end steps when it applied.
fn table_notes(median: &Median, runs: &[Results]) -> Vec<String> {
    let m = &median.machine;
    let mut notes = vec![
        format!(
            "Machine: {}; {} cores; commit {}.",
            m.cpu_model, m.cores, median.commit
        ),
        format!(
            "Each cell is a median of {} runs.",
            if median.runs == 3 {
                "three".to_string()
            } else {
                median.runs.to_string()
            }
        ),
    ];
    let measured =
        |rows: Option<&Vec<E2eRow>>| rows.and_then(|r| r.first()).map(|r| r.duration_secs);
    if let (Some(plain), Some(cnsa)) = (
        measured(runs.first().and_then(|r| r.e2e.as_ref())),
        measured(runs.first().and_then(|r| r.cnsa_e2e.as_ref())),
    ) && cnsa < plain
    {
        notes.push(format!(
            "The cnsa end-to-end steps ran for {cnsa} seconds each against {plain} for the default profile."
        ));
    }
    notes
}

fn number_text(median: &Median, key: &str) -> Option<String> {
    median.values.get(key).map(|s| s.median.to_string())
}

fn number_f64(median: &Median, key: &str) -> Option<f64> {
    median.values.get(key).and_then(|s| s.median.as_f64())
}

/// Both tables, from the median of the runs and the runs themselves (for the notes).
pub fn profile_tables(median: &Median, runs: &[Results]) -> ProfileTables {
    use crate::sweeps::{COMPARISON_SECONDS_PER_DAY, COMPARISON_TPS};
    const NONE: &str = "not measured";
    let notes = table_notes(median, runs);
    let default_envelope = number_f64(median, COMPARISON_ROWS[0].envelope);

    let columns = [
        "profile and lane",
        "envelope bytes",
        "envelope relative to default",
        "storage per day (bytes) at the comparison rate",
        "in-process validations per second",
        "lane sign (median ns)",
        "lane verify (median ns)",
    ];
    let mut md = String::new();
    let mut csv = String::new();
    header(&mut md, &columns);
    csv.push_str(&columns.join(","));
    csv.push('\n');
    for r in &COMPARISON_ROWS {
        let envelope = number_f64(median, r.envelope);
        let cells = [
            number_text(median, r.envelope),
            envelope
                .zip(default_envelope)
                .map(|(e, d)| format!("{:.3}", e / d)),
            envelope.map(|e| {
                // Arithmetic: the median envelope at the rate, for a day.
                format!(
                    "{}",
                    (e as u128)
                        * u128::from(COMPARISON_TPS)
                        * u128::from(COMPARISON_SECONDS_PER_DAY)
                )
            }),
            number_text(median, r.in_process),
            number_text(median, r.sign),
            number_text(median, r.verify),
        ];
        let mut shown = vec![r.label.to_string()];
        shown.extend(
            cells
                .iter()
                .map(|c| c.clone().unwrap_or_else(|| NONE.to_string())),
        );
        row(&mut md, &shown);
        let mut raw = vec![r.label.to_string()];
        raw.extend(cells.iter().map(|c| c.clone().unwrap_or_default()));
        csv.push_str(&raw.join(","));
        csv.push('\n');
    }
    md.push('\n');
    line(
        &mut md,
        &format!(
            "Storage per day is arithmetic: the envelope bytes times {COMPARISON_TPS} transactions per second times {COMPARISON_SECONDS_PER_DAY} seconds. The Falcon-512 in-process figure is a signature check outside the ledger, which has no such lane. The direct ML-DSA-87 envelope is that of the `ml-dsa-87` `Static` lane of a `cnsa` domain."
        ),
    );
    for n in &notes {
        md.push('\n');
        line(&mut md, n);
    }

    let columns = ["lane", "authorization bytes", "envelope bytes"];
    let mut after_md = String::new();
    let mut after_csv = String::new();
    header(&mut after_md, &columns);
    after_csv.push_str(&columns.join(","));
    after_csv.push('\n');
    for (label, base) in AFTER_QUANTUM_DAY_ROWS {
        let cells = [
            number_text(median, &format!("{base}.authorization_bytes")),
            number_text(median, &format!("{base}.envelope_bytes")),
        ];
        let mut shown = vec![label.to_string()];
        shown.extend(
            cells
                .iter()
                .map(|c| c.clone().unwrap_or_else(|| NONE.to_string())),
        );
        row(&mut after_md, &shown);
        let mut raw = vec![label.to_string()];
        raw.extend(cells.iter().map(|c| c.clone().unwrap_or_default()));
        after_csv.push_str(&raw.join(","));
        after_csv.push('\n');
    }
    for n in &notes {
        after_md.push('\n');
        line(&mut after_md, n);
    }
    ProfileTables {
        comparison_md: md,
        comparison_csv: csv,
        after_quantum_day_md: after_md,
        after_quantum_day_csv: after_csv,
    }
}

/// Render the runs side by side: one column per run, then the median, the lowest, the
/// highest, and a mark where the runs disagree by more than the spread limit. Pure.
pub fn render_side_by_side(median: &Median, runs: &[Results]) -> String {
    let docs: Vec<Value> = runs
        .iter()
        .map(|r| serde_json::to_value(r).unwrap_or(Value::Null))
        .collect();
    let mut out = String::new();
    line(
        &mut out,
        &format!(
            "# Headwater benchmark results, {} runs side by side",
            median.runs
        ),
    );
    out.push('\n');
    line(
        &mut out,
        "Generated from the results files of the runs and `median.json` by `hw-bench report`. Every number below is read from them.",
    );
    out.push('\n');
    line(&mut out, "## Machine and run");
    out.push('\n');
    let m = &median.machine;
    header(&mut out, &["field", "value"]);
    for (k, v) in [
        ("CPU model", m.cpu_model.clone()),
        ("cores", m.cores.to_string()),
        ("memory (bytes)", m.memory_bytes.to_string()),
        ("kernel", m.kernel.clone()),
        ("container CPU limit", m.container_cpu_limit.clone()),
        ("container memory limit", m.container_memory_limit.clone()),
        ("commit", median.commit.clone()),
        ("Docker server version", m.docker_server_version.clone()),
        ("runs", median.runs.to_string()),
        (
            "counts",
            if median.quick { "quick" } else { "full" }.to_string(),
        ),
    ] {
        row(&mut out, &[k.to_string(), v]);
    }

    for (heading, note, prefixes) in SIDE_SECTIONS {
        out.push('\n');
        line(&mut out, &format!("## {heading}"));
        out.push('\n');
        line(
            &mut out,
            &format!(
                "*Machine: {}; {} cores; commit {}.*",
                m.cpu_model, m.cores, median.commit
            ),
        );
        out.push('\n');
        line(&mut out, note);
        out.push('\n');
        let keys: Vec<(&String, &crate::median::Stat)> = median
            .values
            .iter()
            .filter(|(k, _)| prefixes.iter().any(|p| k.starts_with(p)))
            .collect();
        if keys.is_empty() {
            line(&mut out, NOT_MEASURED);
            continue;
        }
        let mut columns: Vec<String> = vec!["key".to_string()];
        columns.extend((1..=docs.len()).map(|i| format!("run {i}")));
        columns.extend(
            ["median", "lowest", "highest", "runs disagree"]
                .iter()
                .map(|c| (*c).to_string()),
        );
        // An end-to-end row also says what drove it.
        let with_driver = prefixes.contains(&"e2e.");
        if with_driver {
            columns.insert(1, "driver".to_string());
        }
        let columns_ref: Vec<&str> = columns.iter().map(String::as_str).collect();
        header(&mut out, &columns_ref);
        for (key, stat) in keys {
            let mut cells = vec![(*key).clone()];
            for doc in &docs {
                cells.push(lookup(doc, key).map(|v| v.to_string()).unwrap_or_default());
            }
            cells.push(stat.median.to_string());
            cells.push(stat.min.to_string());
            cells.push(stat.max.to_string());
            cells.push(if stat.spread_flag { "yes" } else { "" }.to_string());
            if with_driver {
                cells.insert(1, driver_of(runs, key));
            }
            row(&mut out, &cells);
        }
    }

    let tables = profile_tables(median, runs);
    out.push('\n');
    line(&mut out, "## Profile comparison");
    out.push('\n');
    out.push_str(&tables.comparison_md);
    out.push('\n');
    line(&mut out, "## After the quantum day");
    out.push('\n');
    out.push_str(&tables.after_quantum_day_md);
    out.push('\n');
    line(&mut out, "## What this report is");
    out.push('\n');
    line(
        &mut out,
        "This is one machine, one ordering node and Rust reference implementations. The numbers show how the design behaves on that machine; they are not a claim about other hardware, a replicated ordering service or optimised implementations.",
    );
    out
}
