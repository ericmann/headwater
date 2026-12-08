#!/usr/bin/env bash
# Run the benchmarks (measurements 1 to 9 and the reassignment round trips) over compose
# and write
# out/bench/results.json and docs/bench/RESULTS.md.
#   ./scripts/bench.sh            a full run, about ten minutes at the defaults
#   ./scripts/bench.sh --quick    short runs into out/bench/quick/; docs/bench is untouched
# Values in the host environment (HW_BENCH_*, HW_BATCH_*, ...) override the defaults.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

quick=0
if [ "${1:-}" = "--quick" ]; then
  quick=1
  shift
fi
if [ "$#" -ne 0 ]; then
  echo "usage: bench.sh [--quick]" >&2
  exit 2
fi

project="hw-$(printf '%s' "$root" | sha256sum | cut -c1-12)-bench"
export HW_IMAGE="headwater:${project}"
# Empty means "let Docker pick a free port", so two checkouts never collide.
export HW_SEQ_PORT="${HW_SEQ_PORT-}"
export HW_PA_PORT="${HW_PA_PORT-}"
export HW_PB_PORT="${HW_PB_PORT-}"
export HW_PC_PORT="${HW_PC_PORT-}"
HW_GIT_COMMIT="${HW_GIT_COMMIT:-$(git -C "$root" rev-parse --short HEAD 2>/dev/null || echo unknown)}"
export HW_GIT_COMMIT
# The Docker server's version goes into the machine description of every results file.
HW_DOCKER_VERSION="${HW_DOCKER_VERSION:-$(docker version --format '{{.Server.Version}}' 2>/dev/null || true)}"
HW_DOCKER_VERSION="${HW_DOCKER_VERSION:-unknown}"
export HW_DOCKER_VERSION

out_dir="out/bench"
step_flags=()
if [ "$quick" -eq 1 ]; then
  out_dir="out/bench/quick"
  step_flags=(--quick)
  # Short runs: a few seconds of load and a two-point lane sweep.
  export HW_BENCH_DURATION_SECS="${HW_BENCH_DURATION_SECS:-3}"
  export HW_BENCH_WARMUP_SECS="${HW_BENCH_WARMUP_SECS:-1}"
  export HW_BENCH_LANE_SWEEP="${HW_BENCH_LANE_SWEEP:-1,2}"
fi
container_out="/work/out/bench"

compose() {
  docker compose -p "$project" -f deploy/compose.yaml -f deploy/compose.bench.yaml "$@"
}

# The two domains and the participant of the reassignment step are behind a profile.
network() {
  compose --profile network "$@"
}

started=0
# Once the profile has been used, only a `down` that names it removes all its volumes.
network_used=0
cleanup() {
  local status=$?
  if [ "$network_used" -eq 1 ]; then
    network down -v >/dev/null 2>&1 || true
  elif [ "$started" -eq 1 ]; then
    compose down -v >/dev/null 2>&1 || true
  fi
  exit "$status"
}
trap cleanup EXIT

mkdir -p "$out_dir"

echo "bench: building the image ($HW_IMAGE)" >&2
compose build >&2

started=1
compose up -d --wait >&2

bench() {
  compose run --rm -T \
    --user "$(id -u):$(id -g)" \
    -v "$root/$out_dir:$container_out" \
    bench "$@"
}

for step in static inprocess; do
  echo "bench: $step" >&2
  bench hw-bench "$step" ${step_flags[@]+"${step_flags[@]}"} --out "$container_out"
done

# Every end-to-end mode, and the lane sweep, starts from an empty ledger: the cost of a
# batch grows with the contracts already on it, so a shared ledger would compare the
# order the modes ran in (docs/bench/e2e-parity.md).
fresh() {
  compose down -v >&2
  compose up -d --wait >&2
}

for mode in headwater-p256 headwater-ed25519 direct-ecdsa direct-mldsa44; do
  echo "bench: e2e $mode" >&2
  fresh
  bench hw-bench e2e ${step_flags[@]+"${step_flags[@]}"} --out "$container_out" --mode "$mode"
done
echo "bench: e2e lane sweep" >&2
fresh
bench hw-bench e2e ${step_flags[@]+"${step_flags[@]}"} --out "$container_out" --lane-sweep

# Reassignment needs two domains: the one-domain topology goes, and only the services of
# the network profile that the measurement uses are started.
echo "bench: reassign" >&2
compose down -v >&2
network_used=1
network up -d --wait participant-net >&2
network run --rm -T --no-deps \
  --user "$(id -u):$(id -g)" \
  -e HW_PARTICIPANT_A_URL=http://participant-net:7100 \
  -v "$root/$out_dir:$container_out" \
  bench hw-bench reassign ${step_flags[@]+"${step_flags[@]}"} --out "$container_out"
network down -v >&2

echo "bench: report" >&2
compose run --rm -T --no-deps \
  --user "$(id -u):$(id -g)" \
  -v "$root/$out_dir:$container_out" \
  bench hw-bench report --in "$container_out/results.json" --out "$container_out/RESULTS.md"

if [ "$quick" -eq 0 ]; then
  mkdir -p docs/bench
  cp "$out_dir/RESULTS.md" docs/bench/RESULTS.md
  echo "bench: wrote docs/bench/RESULTS.md" >&2
fi
echo "bench: results in $out_dir/results.json"
