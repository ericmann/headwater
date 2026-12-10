// SPDX-License-Identifier: Apache-2.0

//! The machine description printed with every measurement (SPEC 6.7).

use crate::model::Machine;
use std::fs;
use std::process::Command;

const UNKNOWN: &str = "unknown";

fn read(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// The first `key : value` line of `/proc/cpuinfo` whose key is `key`.
fn cpuinfo(key: &str) -> Option<String> {
    let text = fs::read_to_string("/proc/cpuinfo").ok()?;
    text.lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Total memory in bytes from `/proc/meminfo`.
fn memory_bytes() -> Option<u64> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib.saturating_mul(1024))
}

/// One `sysctl -n` value, for hosts without `/proc` (macOS).
fn sysctl(name: &str) -> Option<String> {
    let out = Command::new("sysctl").args(["-n", name]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|v| !v.is_empty())
}

/// The CPU model: `/proc/cpuinfo` where it exists, otherwise `sysctl`.
fn cpu_model() -> Option<String> {
    // The host's own description, which `bench.sh` passes into the container because the
    // container sees no CPU model; an empty value is no value.
    std::env::var("HW_BENCH_HOST_CPU")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .or_else(|| cpuinfo("model name"))
        .or_else(|| cpuinfo("Model"))
        .or_else(|| cpuinfo("Hardware"))
        .or_else(|| sysctl("machdep.cpu.brand_string"))
}

/// The container's CPU limit from the cgroup files: v2 `cpu.max`, then v1 quota and period.
fn cpu_limit() -> String {
    if let Some(max) = read("/sys/fs/cgroup/cpu.max") {
        let mut parts = max.split_whitespace();
        return match (parts.next(), parts.next()) {
            (Some("max"), _) => "unlimited".to_string(),
            (Some(quota), Some(period)) => format!("{quota}/{period} microseconds"),
            _ => max,
        };
    }
    let quota = read("/sys/fs/cgroup/cpu/cpu.cfs_quota_us");
    let period = read("/sys/fs/cgroup/cpu/cpu.cfs_period_us");
    match (quota, period) {
        (Some(q), _) if q.starts_with('-') => "unlimited".to_string(),
        (Some(q), Some(p)) => format!("{q}/{p} microseconds"),
        _ => "no cgroup limit file".to_string(),
    }
}

/// The container's memory limit from the cgroup files: v2 `memory.max`, then v1.
fn memory_limit() -> String {
    let raw = read("/sys/fs/cgroup/memory.max")
        .or_else(|| read("/sys/fs/cgroup/memory/memory.limit_in_bytes"));
    match raw {
        Some(v) if v == "max" => "unlimited".to_string(),
        Some(v) => v.parse::<u64>().map_or(v, |b| format!("{b} bytes")),
        None => "no cgroup limit file".to_string(),
    }
}

/// Describe this machine. Every field has a value: `unknown` where the system does not say.
pub fn describe() -> Machine {
    let kernel = read("/proc/sys/kernel/osrelease").unwrap_or_else(|| UNKNOWN.to_string());
    let commit = std::env::var("HW_GIT_COMMIT")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| UNKNOWN.to_string());
    let docker_server_version = std::env::var("HW_DOCKER_VERSION")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| UNKNOWN.to_string());
    Machine {
        cpu_model: cpu_model().unwrap_or_else(|| UNKNOWN.to_string()),
        cores: std::thread::available_parallelism().map_or(1, |n| n.get() as u64),
        memory_bytes: memory_bytes()
            .or_else(|| sysctl("hw.memsize")?.parse().ok())
            .unwrap_or(0),
        kernel,
        container_cpu_limit: cpu_limit(),
        container_memory_limit: memory_limit(),
        commit,
        docker_server_version,
    }
}
