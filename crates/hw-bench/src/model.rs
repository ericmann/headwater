// SPDX-License-Identifier: Apache-2.0

//! The results file: `out/bench/results.json` (SPEC 6.7). One optional section per
//! measurement, so a run may fill only the measurements it made; the report marks a
//! missing section as not measured.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The modes of SPEC 6.7.
pub const MODE_HEADWATER_P256: &str = "headwater-p256";
pub const MODE_HEADWATER_ED25519: &str = "headwater-ed25519";
pub const MODE_DIRECT_ECDSA: &str = "direct-ecdsa";
pub const MODE_DIRECT_MLDSA44: &str = "direct-mldsa44";
pub const MODE_DIRECT_FALCON512: &str = "direct-falcon512";
/// A direct ML-DSA-87 lane: every transaction signed with the post-quantum key.
pub const MODE_DIRECT_MLDSA87: &str = "direct-mldsa87";

/// All five modes, in report order.
pub const MODES: [&str; 5] = [
    MODE_HEADWATER_P256,
    MODE_HEADWATER_ED25519,
    MODE_DIRECT_ECDSA,
    MODE_DIRECT_MLDSA44,
    MODE_DIRECT_FALCON512,
];

/// The profile whose rows carry one more object level in the results (PLAN, benchmark keys).
pub const PROFILE_CNSA: &str = "cnsa";
/// The `Chain` lane and the `Static` lane of the `cnsa` profile, as sized modes.
pub const MODE_CNSA_P384: &str = "headwater-p384";
pub const MODE_CNSA_STATIC_MLDSA87: &str = "headwater-static-ml-dsa-87";
/// The post-quantum `Static` lanes of the other profiles, sized for the after-quantum-day table.
pub const MODE_STATIC_MLDSA44: &str = "headwater-static-ml-dsa-44";
pub const MODE_STATIC_MLDSA65: &str = "headwater-static-ml-dsa-65";

/// How a row's numbers were obtained: `measured` unless a section says otherwise.
pub const KIND_ARITHMETIC: &str = "arithmetic";

/// The machine description printed with every measurement.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    pub cpu_model: String,
    pub cores: u64,
    pub memory_bytes: u64,
    pub kernel: String,
    pub container_cpu_limit: String,
    pub container_memory_limit: String,
    /// From `HW_GIT_COMMIT`, or `unknown`.
    pub commit: String,
    /// The Docker server's version, from `HW_DOCKER_VERSION`, or `unknown`. Files written
    /// before this field existed read as `unknown`.
    #[serde(default = "unknown")]
    pub docker_server_version: String,
}

fn unknown() -> String {
    "unknown".to_string()
}

/// Measurement 1: bytes per transaction, per mode.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeRow {
    pub mode: String,
    /// The canonical `Authorization`.
    pub authorization_bytes: u64,
    /// The revealed key, signature and next commitment inside it.
    pub core_bytes: u64,
    /// The whole canonical `Envelope` of one `Iou` transfer.
    pub envelope_bytes: u64,
    /// Measured for size and cost only; the ledger has no such lane.
    pub not_wired_into_ledger: bool,
}

/// Measurement 1 for a domain of a named profile: one lane mode, as `SizeRow` but keyed by
/// the profile too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSizeRow {
    pub profile: String,
    pub mode: String,
    pub authorization_bytes: u64,
    pub core_bytes: u64,
    pub envelope_bytes: u64,
}

/// Sizes of the records of one profile that belong to no lane mode (SPEC 6.5), measured
/// from real records in a domain of that profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileTotalsRow {
    pub profile: String,
    /// The ordering key's attestation over one batch header.
    pub attestation_bytes: u64,
    /// What sealing adds to the canonical envelope: the `Sealed2` bytes less the envelope.
    pub sealed2_overhead_bytes: u64,
    /// The evidence bundle of one entry in a one-entry batch.
    pub evidence_bytes: u64,
    /// The canonical `Genesis2` with the default number of governance members.
    pub genesis2_bytes: u64,
}

/// The sizes of the records 0.3 adds, on one kind of lane (SPEC 6.7). Bytes of the
/// canonical encoding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReassignSizeRow {
    /// Set for a domain of a named profile; absent for the default profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    pub lane: String,
    /// The `DomainLink` envelope with the threshold of approvals; the same for every lane.
    pub domain_link_bytes: u64,
    pub unassign_bytes: u64,
    /// The evidence bundle of an unassign in a batch of 1, 16 and 256 entries.
    pub evidence_1_bytes: u64,
    pub evidence_16_bytes: u64,
    pub evidence_256_bytes: u64,
    /// The `Assign` and `Reclaim` envelopes, carrying bundles from one-entry batches.
    pub assign_bytes: u64,
    pub reclaim_bytes: u64,
    /// The share of the `Assign` envelope that is the source's ML-DSA-65 attestation,
    /// in parts per million.
    pub assign_attestation_share_ppm: u64,
}

/// Reassignment round trips over one route (SPEC 6.7). Times are wall-clock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReassignRow {
    pub route: String,
    /// Contracts moved.
    pub count: u64,
    /// How many moves the driver kept under way at once.
    pub in_flight: u64,
    pub batch_interval_ms: u64,
    pub round_trips_per_second: f64,
    /// From the request that submits the unassign to the assign seen accepted.
    pub p50_ms: f64,
    pub p99_ms: f64,
}

/// Domain scaling (SPEC 6.7): `domains` independent domains on one host under the
/// end-to-end workload at once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DomainRow {
    pub domains: u64,
    pub mode: String,
    /// The parameters of each domain's driver.
    pub driver: Driver,
    pub duration_secs: u64,
    /// Accepted in the measured window, over all domains.
    pub accepted: u64,
    /// The domains' accepted transactions per second added up.
    pub tps: f64,
    pub per_domain_tps: Vec<f64>,
}

/// One complete k-of-n round of accumulating authorization (SPEC 6.4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccumulatingRow {
    /// `<k>-of-<n>`.
    pub round: String,
    /// `Propose`, k `Approve`s and `Execute`.
    pub submissions: u64,
    /// The `Treasury` create, authorized by every signatory; not part of a round.
    pub create_bytes: u64,
    /// The canonical envelopes of one round, added up.
    pub envelope_bytes: u64,
    /// Signing and applying one round, the median of the rounds run.
    pub wall_ms: f64,
}

/// Key and signature sizes of one scheme, measured from a real key and signature.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemeRow {
    /// The PROTO section 3 identifier (`falcon-512` for the baseline-only scheme).
    pub scheme: String,
    pub pk_bytes: u64,
    pub sig_bytes: u64,
}

/// Measurement 2: one operation of one scheme, single thread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrimitiveRow {
    pub scheme: String,
    /// `sign` or `verify`.
    pub operation: String,
    pub count: u64,
    pub median_ns: u64,
    pub p99_ns: u64,
}

/// Measurement 3: in-process throughput through `build_batch`, per mode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThroughputRow {
    /// Set for a domain of a named profile; absent for the default profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    pub mode: String,
    pub transactions: u64,
    pub accepted: u64,
    pub apply_per_second: f64,
    /// Validated outside the ledger, which has no such lane: the digest and the signature
    /// check only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_wired_into_ledger: bool,
}

/// Encapsulation and decapsulation time of one sealing set (SPEC 6.5), single thread.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KemRow {
    /// Always `kem`: the key of a row reads `primitives.kem.<scheme>.<operation>_us`.
    pub kind: String,
    /// The set's identifier with `-` where PROTO section 3 writes `+`.
    pub scheme: String,
    pub count: u64,
    /// The median of one seal, microseconds: the classical exchange, the KEM encapsulation
    /// and the AEAD of a small plaintext.
    pub encapsulate_us: f64,
    /// The median of one open, microseconds.
    pub decapsulate_us: f64,
}

/// Measurement 4: end-to-end through compose, per mode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct E2eRow {
    /// Set for a domain of a named profile; absent for the default profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// What drove the load. Files written before this field existed have none.
    #[serde(default)]
    pub driver: Option<Driver>,
    pub mode: String,
    pub parties: u64,
    pub duration_secs: u64,
    pub accepted: u64,
    pub tps: f64,
    pub p50_ms: f64,
    pub p99_ms: f64,
}

/// The concurrency of one end-to-end run (SPEC 6.8): the same for every mode, so that
/// the rows can be compared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Driver {
    /// Worker threads submitting commands, one per participant that hosts a party.
    pub client_tasks: u64,
    /// The most submissions a party can have unpublished.
    pub in_flight_per_party: u64,
    pub lanes_per_party: u64,
    pub parties: u64,
    /// How the next submission is scheduled.
    pub schedule: String,
}

impl Driver {
    /// The parameters on one line, as the report prints them.
    pub fn summary(&self) -> String {
        format!(
            "{} client tasks, {} parties, {} lanes and {} in flight per party, {}",
            self.client_tasks,
            self.parties,
            self.lanes_per_party,
            self.in_flight_per_party,
            self.schedule
        )
    }
}

/// Measurement 5: throughput per party against the lane count, with the re-anchors
/// observed during it (measurement 7, last clause).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LaneSweepRow {
    pub mode: String,
    pub lanes: u64,
    pub tps_per_party: f64,
    pub reanchors: u64,
}

/// Measurement 6: single-use key derivations per second, per lane algorithm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DerivationRow {
    pub alg: String,
    pub count: u64,
    pub keys_per_second: f64,
}

/// Measurement 7 (static part): one delegation, per root algorithm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DelegationRow {
    pub root_alg: String,
    /// The canonical `Delegation`.
    pub delegation_bytes: u64,
    pub verify_count: u64,
    pub verify_median_ns: u64,
    pub verify_p99_ns: u64,
}

/// Measurement 8: bytes per day at `bench.target_tps`, per mode. Arithmetic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageRow {
    pub mode: String,
    pub envelope_bytes: u64,
    pub target_tps: u64,
    pub bytes_per_day: u64,
    /// Always `arithmetic`.
    pub kind: String,
}

/// Measurement 9: the extra bytes of a Merkle delegation variant, `32 * log2(N)`.
/// Arithmetic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MerkleRow {
    pub log2_n: u64,
    pub n: u64,
    pub extra_bytes: u64,
    /// Always `arithmetic`.
    pub kind: String,
}

/// The whole results file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Results {
    pub machine: Machine,
    /// Every `Config` key and its value for the run, as text.
    pub config: BTreeMap<String, String>,
    /// The run used the quick counts.
    #[serde(default)]
    pub quick: bool,
    #[serde(default)]
    pub sizes: Option<Vec<SizeRow>>,
    #[serde(default)]
    pub schemes: Option<Vec<SchemeRow>>,
    #[serde(default)]
    pub primitives: Option<Vec<PrimitiveRow>>,
    #[serde(default)]
    pub inprocess: Option<Vec<ThroughputRow>>,
    /// In-process throughput in a `cnsa` domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cnsa_inprocess: Option<Vec<ThroughputRow>>,
    /// Sealing sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kem: Option<Vec<KemRow>>,
    #[serde(default)]
    pub e2e: Option<Vec<E2eRow>>,
    /// End-to-end rows measured against a `cnsa` domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cnsa_e2e: Option<Vec<E2eRow>>,
    #[serde(default)]
    pub lane_sweep: Option<Vec<LaneSweepRow>>,
    #[serde(default)]
    pub derivation: Option<Vec<DerivationRow>>,
    #[serde(default)]
    pub delegations: Option<Vec<DelegationRow>>,
    #[serde(default)]
    pub storage: Option<Vec<StorageRow>>,
    #[serde(default)]
    pub merkle: Option<Vec<MerkleRow>>,
    #[serde(default)]
    pub reassign_sizes: Option<Vec<ReassignSizeRow>>,
    /// The after-quantum-day `Static` lanes of the other profiles, plain mode keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub static_lane_sizes: Option<Vec<SizeRow>>,
    /// Lane sizes in a `cnsa` domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cnsa_sizes: Option<Vec<ProfileSizeRow>>,
    /// Attestation, sealing, evidence and genesis sizes of a `cnsa` domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cnsa_totals: Option<Vec<ProfileTotalsRow>>,
    /// The reassignment record sizes in a `cnsa` domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cnsa_reassign_sizes: Option<Vec<ReassignSizeRow>>,
    #[serde(default)]
    pub reassign: Option<Vec<ReassignRow>>,
    /// One row per domain count.
    #[serde(default)]
    pub domains: Option<Vec<DomainRow>>,
    #[serde(default)]
    pub accumulating: Option<Vec<AccumulatingRow>>,
}

impl Results {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(text: &str) -> Result<Results, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}
