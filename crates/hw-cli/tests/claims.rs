// SPDX-License-Identifier: Apache-2.0

//! `docs/CLAIMS.md` against the source tree, the registered scenario assertions and
//! `docs/bench/thresholds.toml` (SPEC 6.5).

use hw_cli::demo::registered;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[derive(Clone, Debug)]
struct Claim {
    id: String,
    text: String,
    kind: String,
    value: String,
    evidence: String,
    companion: String,
}

fn parse_table(doc: &str) -> Vec<Claim> {
    let mut claims = Vec::new();
    for line in doc.lines().filter(|l| l.starts_with('|')) {
        let cells: Vec<String> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().trim_matches('`').to_string())
            .collect();
        assert_eq!(cells.len(), 6, "a claims row has six cells: {line}");
        if cells[0] == "id" || cells[0].starts_with("---") {
            continue;
        }
        claims.push(Claim {
            id: cells[0].clone(),
            text: cells[1].clone(),
            kind: cells[2].clone(),
            value: cells[3].clone(),
            evidence: cells[4].clone(),
            companion: cells[5].clone(),
        });
    }
    claims
}

/// The claim a retired row names as its replacement.
fn superseded_by(c: &Claim) -> Option<&str> {
    c.kind.strip_prefix("superseded by ")
}

fn claims() -> Vec<Claim> {
    parse_table(&read("docs/CLAIMS.md"))
}

/// The tables of `docs/bench/thresholds.toml`: table name to key to its raw value.
fn thresholds() -> BTreeMap<String, BTreeMap<String, String>> {
    let mut tables: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut current = String::new();
    for line in read("docs/bench/thresholds.toml").lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = name.to_string();
            tables.entry(current.clone()).or_default();
        } else if let Some((k, v)) = line.split_once(" = ") {
            tables.entry(current.clone()).or_default().insert(
                k.trim_matches('"').to_string(),
                v.trim_matches('"').to_string(),
            );
        }
    }
    tables
}

fn number_in(tables: &[&str], key: &str) -> Option<f64> {
    let all = thresholds();
    tables
        .iter()
        .find_map(|t| all.get(*t).and_then(|m| m.get(key)))
        .and_then(|v| v.parse().ok())
}

/// `bench: <key>` or `ratio: <a> / <b>` evidence, split into its keys.
fn keys_of(evidence: &str) -> Vec<String> {
    if let Some(k) = evidence.strip_prefix("bench: ") {
        vec![k.trim().to_string()]
    } else if let Some(r) = evidence.strip_prefix("ratio: ") {
        r.split(" / ").map(|k| k.trim().to_string()).collect()
    } else {
        Vec::new()
    }
}

/// Significant digits the claim's value is written with: leading zeros do not count, and
/// trailing zeros of a number without a decimal point do not either.
fn sig_digits(value: &str) -> usize {
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    let mut d = digits.trim_start_matches('0').to_string();
    if !value.contains('.') {
        d = d.trim_end_matches('0').to_string();
    }
    d.len().max(1)
}

fn round_sig(x: f64, digits: usize) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    let magnitude = x.abs().log10().floor() as i32;
    let scale = 10f64.powi(digits as i32 - 1 - magnitude);
    (x * scale).round() / scale
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn zero_claims_is_a_failure() {
    assert!(parse_table("").is_empty());
    assert!(
        parse_table("| id | claim | kind | value | evidence | companion |\n| --- | --- | --- | --- | --- | --- |\n").is_empty()
    );
    assert!(!claims().is_empty(), "docs/CLAIMS.md holds no claims");
}

#[test]
fn claims_table_parses_and_ids_have_no_gap() {
    let all = claims();
    for (i, c) in all.iter().enumerate() {
        assert_eq!(
            c.id,
            format!("C-{:02}", i + 1),
            "ids are C-01.. without gaps"
        );
        assert!(!c.text.is_empty(), "{}", c.id);
        assert!(
            ["property", "size", "measurement", "limitation"].contains(&c.kind.as_str())
                || superseded_by(c).is_some(),
            "{} has kind {}",
            c.id,
            c.kind
        );
        let numeric = c.kind == "size" || c.kind == "measurement";
        assert_eq!(!c.value.is_empty(), numeric, "{} value", c.id);
        if numeric {
            assert!(c.value.parse::<f64>().is_ok(), "{} value {}", c.id, c.value);
            // Sizes are exact; every other number is stated to at most three figures.
            if c.kind == "measurement" {
                assert!(
                    sig_digits(&c.value) <= 3,
                    "{} states more than 3 figures",
                    c.id
                );
            }
        }
        for prefix in ["test: ", "assertion: ", "bench: ", "ratio: "] {
            if c.evidence.starts_with(prefix) {
                break;
            }
            assert!(
                prefix != "ratio: ",
                "{} has unknown evidence {}",
                c.id,
                c.evidence
            );
        }
        if !c.companion.is_empty() {
            assert!(
                all.iter().any(|o| o.id == c.companion),
                "{} companion",
                c.id
            );
        }
    }
}

#[test]
fn every_test_evidence_exists_by_name_in_the_source_tree() {
    let mut seen = 0;
    for c in claims() {
        let Some(spec) = c.evidence.strip_prefix("test: ") else {
            continue;
        };
        seen += 1;
        let (path, name) = spec
            .split_once("::")
            .unwrap_or_else(|| panic!("{}: test evidence is <path>::<name>", c.id));
        let source = read(path);
        assert!(
            source.contains(&format!("fn {name}(")),
            "{}: {path} has no test {name}",
            c.id
        );
    }
    assert!(seen > 0);
}

#[test]
fn every_assertion_evidence_is_registered() {
    let registered: Vec<&str> = registered()
        .iter()
        .flat_map(|s| s.assertions.iter().copied())
        .collect();
    let mut seen = 0;
    for c in claims() {
        let Some(id) = c.evidence.strip_prefix("assertion: ") else {
            continue;
        };
        seen += 1;
        assert!(registered.contains(&id), "{}: {id} is not registered", c.id);
    }
    assert!(seen > 0);
}

#[test]
fn every_bench_key_is_in_the_thresholds() {
    let all = thresholds();
    let mut seen = 0;
    for c in claims() {
        for key in keys_of(&c.evidence) {
            seen += 1;
            assert!(
                all.iter()
                    .filter(|(t, _)| t.as_str() != "machine")
                    .any(|(_, m)| m.contains_key(&key)),
                "{}: {key} is in no table of docs/bench/thresholds.toml",
                c.id
            );
            // The key is in the grammar of `hw_cli::benchkeys`: its section is known.
            let head = key.split('.').next().unwrap();
            assert!(
                [
                    "sizes",
                    "schemes",
                    "primitives",
                    "inprocess",
                    "e2e",
                    "lane_sweep",
                    "derivation",
                    "delegations",
                    "storage",
                    "merkle",
                    "reassign_sizes",
                    "reassign",
                    "domains",
                    "accumulating"
                ]
                .contains(&head),
                "{}: {key}",
                c.id
            );
        }
    }
    assert!(seen > 0);
}

#[test]
fn every_size_claim_equals_the_thresholds() {
    let mut seen = 0;
    for c in claims().iter().filter(|c| c.kind == "size") {
        seen += 1;
        let keys = keys_of(&c.evidence);
        assert_eq!(keys.len(), 1, "{}: a size claim cites one bench key", c.id);
        assert!(c.evidence.starts_with("bench: "), "{}", c.id);
        let want = number_in(&["sizes"], &keys[0])
            .unwrap_or_else(|| panic!("{}: {} is not in [sizes]", c.id, keys[0]));
        assert_eq!(c.value.parse::<f64>().unwrap(), want, "{}", c.id);
    }
    assert!(seen > 0);
}

#[test]
fn every_measurement_claim_matches_its_median() {
    let mut seen = 0;
    for c in claims().iter().filter(|c| c.kind == "measurement") {
        seen += 1;
        let keys = keys_of(&c.evidence);
        let claimed: f64 = c.value.parse().unwrap();
        let precision = sig_digits(&c.value);
        let measured = if c.evidence.starts_with("ratio: ") {
            assert_eq!(keys.len(), 2, "{}", c.id);
            let a = number_in(&["full", "timings", "sizes"], &keys[0])
                .unwrap_or_else(|| panic!("{}: {}", c.id, keys[0]));
            let b = number_in(&["full", "timings", "sizes"], &keys[1])
                .unwrap_or_else(|| panic!("{}: {}", c.id, keys[1]));
            a / b
        } else {
            assert_eq!(
                keys.len(),
                1,
                "{}: a measurement cites a bench key or a ratio",
                c.id
            );
            number_in(&["full", "timings"], &keys[0])
                .unwrap_or_else(|| panic!("{}: {} is not in [full] or [timings]", c.id, keys[0]))
        };
        assert!(
            close(round_sig(measured, precision), claimed),
            "{}: claims {claimed}, the median gives {measured} ({precision} figures)",
            c.id
        );
    }
    assert!(seen > 0);
}

#[test]
fn authorization_size_claims_name_their_envelope_companion() {
    let all = claims();
    let mut seen = 0;
    for c in all.iter().filter(|c| c.kind == "size") {
        let key = keys_of(&c.evidence).remove(0);
        let parts: Vec<&str> = key.split('.').collect();
        if parts.len() == 3
            && parts[0] == "sizes"
            && (parts[2] == "authorization_bytes" || parts[2] == "core_bytes")
        {
            seen += 1;
            let companion = all
                .iter()
                .find(|o| o.id == c.companion)
                .unwrap_or_else(|| panic!("{} names no companion claim", c.id));
            assert_eq!(companion.kind, "size", "{}", c.id);
            assert_eq!(
                keys_of(&companion.evidence),
                vec![format!("sizes.{}.envelope_bytes", parts[1])],
                "{}: the companion is the same mode's envelope",
                c.id
            );
        }
    }
    assert!(seen >= 2);
}

#[test]
fn absolute_throughput_claims_carry_the_machine_and_the_caveat() {
    let cpu = thresholds()["machine"]["cpu_model"].clone();
    assert!(!cpu.is_empty());
    let mut seen = 0;
    for c in claims() {
        let throughput = c.evidence.starts_with("bench: ")
            && [
                "tps",
                "apply_per_second",
                "keys_per_second",
                "tps_per_party",
                "round_trips_per_second",
            ]
            .iter()
            .any(|s| c.evidence.ends_with(&format!(".{s}")));
        if throughput {
            seen += 1;
            assert!(c.text.contains(&cpu), "{} lacks the CPU model", c.id);
            assert!(c.text.contains("not a production number"), "{}", c.id);
        }
    }
    assert!(seen > 0);
}

#[test]
fn sign_and_verify_times_are_claimed_for_every_scheme() {
    let all = claims();
    let timings = &thresholds()["timings"];
    let mut schemes: Vec<String> = timings
        .keys()
        .filter_map(|k| k.strip_prefix("primitives."))
        .filter_map(|k| k.split('.').next())
        // The sealing sets are timed by `primitives.kem.<set>.<operation>_us`, not by sign and
        // verify.
        .filter(|s| *s != "kem")
        .map(str::to_string)
        .collect();
    schemes.dedup();
    assert!(schemes.len() >= 6, "{schemes:?}");
    for s in &schemes {
        for op in ["sign", "verify"] {
            let key = format!("primitives.{s}.{op}.median_ns");
            let claim = all
                .iter()
                .find(|c| c.evidence == format!("bench: {key}"))
                .unwrap_or_else(|| panic!("no claim for {key}"));
            assert_eq!(claim.kind, "measurement", "{key}");
            assert!(
                claim.text.contains("once per"),
                "{}: says nothing of how often the operation runs",
                claim.id
            );
        }
    }
}

/// Each topic of SPEC 6.5's second paragraph and the claims that carry it.
const TOPICS: [(&str, &[&str]); 11] = [
    ("post-quantum root identity", &["C-01"]),
    ("single-use classical keys behind commitments", &["C-02"]),
    (
        "per-transaction authorization size",
        &["C-03", "C-04", "C-05"],
    ),
    ("record time decides validity", &["C-06"]),
    ("offline evidence verification", &["C-07"]),
    ("authority from contracts", &["C-08"]),
    (
        "k-of-n control with no threshold signature",
        &["C-09", "C-10"],
    ),
    ("quantum-day cutover with an identical digest", &["C-11"]),
    ("the adversary with a recovered key fails", &["C-12"]),
    ("the ordering gap", &["C-38"]),
    (
        "bytes against the baselines",
        &["C-13", "C-14", "C-15", "C-16", "C-17", "C-18"],
    ),
];

#[test]
fn the_eleven_required_topics_are_claimed() {
    let all = claims();
    for (topic, ids) in TOPICS {
        for id in ids {
            let c = all
                .iter()
                .find(|c| c.id == *id)
                .unwrap_or_else(|| panic!("{topic}: no claim {id}"));
            assert!(!c.evidence.is_empty(), "{topic}: {id} has no evidence");
        }
    }
    // The twelfth item of the paragraph, measured throughput with its machine, is
    // covered by the throughput test; it needs a claim here too.
    assert!(
        all.iter()
            .any(|c| c.evidence == "bench: e2e.headwater-p256.tps"),
        "measured throughput with its machine"
    );
}

#[test]
fn protocol_limitations_and_the_ordering_gap_are_claims() {
    let all = claims();
    let limitations: Vec<&Claim> = all.iter().filter(|c| c.kind == "limitation").collect();
    for phrase in [
        "single ordering operator with no fault tolerance",
        "no root key rotation or recovery",
        "no payload confidentiality",
        "no way to verify a peer domain's history",
        "no recovery for a contract left in transit",
        "no rotation of a domain's ordering key",
        "no pruning of reassignment bookkeeping",
        "no formal security proof",
        "256 bits whatever the profile",
        "does not look at which classical algorithm authorized an unassignment",
        "not sent again by the participant",
    ] {
        assert!(
            limitations
                .iter()
                .any(|c| c.text.to_lowercase().contains(phrase)),
            "no limitation claim for {phrase}"
        );
    }
    assert!(
        limitations
            .iter()
            .any(|c| c.evidence == "assertion: S12-E1"),
        "the S12 gap"
    );
    assert!(limitations.len() >= 9);
}

#[test]
fn no_claim_says_the_design_is_faster() {
    let doc = read("docs/CLAIMS.md").to_lowercase();
    for word in [
        "faster",
        "quicker",
        "speed-up",
        "speedup",
        "novel",
        "invent",
        "unprecedented",
    ] {
        assert!(!doc.contains(word), "CLAIMS.md contains {word:?}");
    }
    for c in claims() {
        let t = c.text.to_lowercase();
        assert!(
            !t.contains("first to") && !t.contains("new scheme"),
            "{}",
            c.id
        );
    }
    for line in doc.lines().filter(|l| l.starts_with('#')) {
        assert!(!line.contains("headwater"), "{line}");
    }
    for word in ["bitcoin", "ethereum", "blockchain", "production ledger"] {
        assert!(!doc.contains(word), "{word}");
    }
}

#[test]
fn claim_ids_used_in_the_storyboard_exist() {
    let ids: Vec<String> = claims().into_iter().map(|c| c.id).collect();
    let storyboard = read("docs/video/storyboard.toml");
    let mut seen = 0;
    // Every `C-nn` the storyboard names, in a scene's `claims` or a placeholder.
    for word in storyboard.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        if word.len() == 4
            && word.starts_with("C-")
            && word[2..].chars().all(|c| c.is_ascii_digit())
        {
            seen += 1;
            assert!(
                ids.iter().any(|i| i == word),
                "{word} is not in docs/CLAIMS.md"
            );
        }
    }
    assert!(seen > 0, "the storyboard names no claim");
}

#[test]
fn a_superseded_claim_names_a_live_claim() {
    let all = claims();
    let mut seen = 0;
    for c in &all {
        let Some(by) = superseded_by(c) else {
            continue;
        };
        seen += 1;
        let live = all
            .iter()
            .find(|o| o.id == by)
            .unwrap_or_else(|| panic!("{}: no claim {by}", c.id));
        assert!(
            superseded_by(live).is_none(),
            "{} names {by}, which is itself superseded",
            c.id
        );
        // The retired row keeps its evidence, which the other tests still check.
        assert!(!c.evidence.is_empty(), "{}", c.id);
    }
    assert!(seen > 0);
    let reassignment = all.iter().find(|c| c.id == "C-36").unwrap();
    let by = superseded_by(reassignment).expect("C-36 is superseded");
    let live = all.iter().find(|c| c.id == by).unwrap();
    assert!(live.text.contains("reassignment"), "{}", live.id);
}

#[test]
fn every_0_3_scenario_has_a_claim() {
    let all = claims();
    for n in 13..=21 {
        let prefix = format!("assertion: S{n}-");
        assert!(
            all.iter().any(|c| c.evidence.starts_with(&prefix)),
            "no claim cites an assertion of S{n}"
        );
    }
    // And every size and measurement 0.3 added is claimed.
    let tables = thresholds();
    for table in ["sizes", "full", "timings"] {
        for key in tables[table].keys() {
            let added = ["reassign_sizes.", "reassign.", "domains.", "accumulating."]
                .iter()
                .any(|p| key.starts_with(p));
            // The `cnsa` keys are 0.4's; the 0.4 claims cover them.
            if added && !key.starts_with("reassign_sizes.cnsa.") {
                assert!(
                    all.iter().any(|c| c.evidence == format!("bench: {key}")),
                    "no claim for {key}"
                );
            }
        }
    }
}

/// Every size and measurement key that 0.4's benchmark tasks added (P3-02 to P3-06).
const KEYS_0_4: &[&str] = &[
    "sizes.cnsa.headwater-p384.core_bytes",
    "sizes.cnsa.headwater-p384.authorization_bytes",
    "sizes.cnsa.headwater-p384.envelope_bytes",
    "sizes.cnsa.headwater-static-ml-dsa-87.core_bytes",
    "sizes.cnsa.headwater-static-ml-dsa-87.authorization_bytes",
    "sizes.cnsa.headwater-static-ml-dsa-87.envelope_bytes",
    "sizes.headwater-static-ml-dsa-44.authorization_bytes",
    "sizes.headwater-static-ml-dsa-44.envelope_bytes",
    "sizes.headwater-static-ml-dsa-65.authorization_bytes",
    "sizes.headwater-static-ml-dsa-65.envelope_bytes",
    "delegations.ml-dsa-87.delegation_bytes",
    "schemes.p384.pk_bytes",
    "schemes.p384.sig_bytes",
    "schemes.ml-dsa-87.pk_bytes",
    "schemes.ml-dsa-87.sig_bytes",
    "sizes.cnsa.attestation_bytes",
    "sizes.cnsa.sealed2_overhead_bytes",
    "sizes.cnsa.evidence_bytes",
    "sizes.cnsa.genesis2_bytes",
    "reassign_sizes.cnsa.p384.unassign_bytes",
    "reassign_sizes.cnsa.p384.assign_bytes",
    "reassign_sizes.cnsa.p384.reclaim_bytes",
    "reassign_sizes.cnsa.p384.evidence_1_bytes",
    "reassign_sizes.cnsa.ml-dsa-87.unassign_bytes",
    "reassign_sizes.cnsa.ml-dsa-87.assign_bytes",
    "reassign_sizes.cnsa.ml-dsa-87.reclaim_bytes",
    "reassign_sizes.cnsa.ml-dsa-87.evidence_1_bytes",
    "primitives.p384.sign.median_ns",
    "primitives.p384.verify.median_ns",
    "primitives.ml-dsa-87.sign.median_ns",
    "primitives.ml-dsa-87.verify.median_ns",
    "primitives.kem.x25519-ml-kem-768.encapsulate_us",
    "primitives.kem.x25519-ml-kem-768.decapsulate_us",
    "primitives.kem.p384-ml-kem-1024.encapsulate_us",
    "primitives.kem.p384-ml-kem-1024.decapsulate_us",
    "derivation.p384.keys_per_second",
    "inprocess.cnsa.headwater-p384.apply_per_second",
    "inprocess.cnsa.headwater-static-ml-dsa-87.apply_per_second",
    "inprocess.direct-mldsa87.apply_per_second",
    "inprocess.direct-falcon512.apply_per_second",
    "e2e.cnsa.headwater-p384.tps",
    "e2e.cnsa.headwater-static-ml-dsa-87.tps",
];

#[test]
fn i13_and_i14_have_a_claim() {
    let evidence = "test: crates/hw-sim/tests/fixed_seeds.rs::v2_seed_list_holds_every_invariant";
    assert!(
        claims()
            .iter()
            .any(|c| c.evidence == evidence && c.text.contains("I13") && c.text.contains("I14")),
        "no claim for I13 and I14 cites the version-2 fixed seeds"
    );
}

#[test]
fn every_0_4_scenario_has_a_claim() {
    let all = claims();
    // Every built scenario from S22 on has a claim that cites one of its assertions.
    let built: Vec<&str> = registered()
        .iter()
        .map(|s| s.id)
        .filter(|id| id[1..].parse::<u32>().is_ok_and(|n| n >= 22))
        .collect();
    assert!(built.contains(&"S26"), "{built:?}");
    for id in &built {
        let prefix = format!("assertion: {id}-");
        assert!(
            all.iter().any(|c| c.evidence.starts_with(&prefix)),
            "no claim cites an assertion of {id}"
        );
    }
    // And every size and measurement 0.4 added is claimed, by bench key.
    for key in KEYS_0_4 {
        assert!(
            all.iter().any(|c| c.evidence == format!("bench: {key}")),
            "no claim for {key}"
        );
    }
    // Every gated `sizes.cnsa.` key is claimed.
    for key in thresholds()["sizes"].keys() {
        if key.starts_with("sizes.cnsa.") {
            assert!(KEYS_0_4.contains(&key.as_str()), "{key} is not listed");
        }
    }
}
