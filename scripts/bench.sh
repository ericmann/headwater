#!/usr/bin/env bash
# Run the benchmarks (measurements 1 to 9, domain scaling and the reassignment round
# trips) over compose and write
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
# The container sees no CPU model, so the host's goes into the machine description: the
# brand string on macOS, the `model name` of /proc/cpuinfo on Linux.
if [ -z "${HW_BENCH_HOST_CPU:-}" ]; then
  if command -v sysctl >/dev/null 2>&1 && sysctl -n machdep.cpu.brand_string >/dev/null 2>&1; then
    HW_BENCH_HOST_CPU="$(sysctl -n machdep.cpu.brand_string)"
  elif [ -r /proc/cpuinfo ]; then
    HW_BENCH_HOST_CPU="$(sed -n 's/^model name[[:space:]]*:[[:space:]]*//p' /proc/cpuinfo | head -n 1)"
  fi
fi
export HW_BENCH_HOST_CPU="${HW_BENCH_HOST_CPU:-}"

out_dir="out/bench"
step_flags=()
if [ "$quick" -eq 1 ]; then
  out_dir="out/bench/quick"
  step_flags=(--quick)
  # Short runs: a few seconds of load and a two-point lane sweep.
  export HW_BENCH_DURATION_SECS="${HW_BENCH_DURATION_SECS:-3}"
  export HW_BENCH_WARMUP_SECS="${HW_BENCH_WARMUP_SECS:-1}"
  export HW_BENCH_LANE_SWEEP="${HW_BENCH_LANE_SWEEP:-1,2}"
  export HW_BENCH_DOMAIN_SWEEP="${HW_BENCH_DOMAIN_SWEEP:-1,2}"
fi
container_out="/work/out/bench"

compose() {
  docker compose -p "$project" -f deploy/compose.yaml -f deploy/compose.bench.yaml "$@"
}

# The two domains and the participant of the reassignment step are behind one profile,
# the second and third domain of the scaling step behind another, and the `cnsa` domain
# of the cnsa end-to-end steps behind a third.
network() {
  compose --profile network "$@"
}
domains() {
  compose --profile domains "$@"
}
cnsa() {
  compose --profile cnsa "$@"
}

started=0
# Once a profile has been used, only a `down` that names it removes all its volumes.
profiles_used=0
cleanup() {
  local status=$?
  if [ "$profiles_used" -eq 1 ]; then
    compose --profile network --profile domains --profile cnsa down -v >/dev/null 2>&1 || true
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

# The `cnsa` profile: the static and in-process steps above measure both profiles in one
# invocation (the profile is a level of the results keys); the end-to-end step needs a
# domain of its own, with a version-2 genesis, brought up for these steps only and each
# mode on an empty ledger. The one load driver and its parameters are the default's.
# HW_BENCH_CNSA_HALVE_DURATION=1 runs these steps for half of bench.duration_secs, read
# from the configuration through `hw-bench duration`.
cnsa_services=(sequencer-cnsa participant-cnsa-a participant-cnsa-b participant-cnsa-c)
cnsa_run_env=(
  -e HW_ALGS_PROFILE=cnsa
  -e HW_SEQUENCER_URL=http://sequencer-cnsa:7000
  -e HW_PARTICIPANT_A_URL=http://participant-cnsa-a:7100
  -e HW_PARTICIPANT_B_URL=http://participant-cnsa-b:7100
  -e HW_PARTICIPANT_C_URL=http://participant-cnsa-c:7100
)
if [ "${HW_BENCH_CNSA_HALVE_DURATION:-0}" = 1 ]; then
  configured="$(compose run --rm -T --no-deps bench hw-bench duration)"
  halved=$((configured / 2))
  [ "$halved" -ge 1 ] || halved=1
  cnsa_run_env+=(-e "HW_BENCH_DURATION_SECS=$halved")
fi
for mode in headwater-p384 headwater-static-ml-dsa-87; do
  echo "bench: e2e cnsa $mode" >&2
  profiles_used=1
  cnsa down -v >&2
  cnsa up -d --wait "${cnsa_services[@]}" >&2
  cnsa run --rm -T --no-deps \
    --user "$(id -u):$(id -g)" \
    "${cnsa_run_env[@]}" \
    -v "$root/$out_dir:$container_out" \
    bench hw-bench e2e ${step_flags[@]+"${step_flags[@]}"} --out "$container_out" --mode "$mode"
done
cnsa down -v >&2

# Domain scaling: the same driver against one, two and three domains at once, each count
# on empty ledgers. The counts are `bench.domain_sweep`.
echo "bench: domain scaling" >&2
sweep="$(compose run --rm -T --no-deps bench hw-bench domain-scaling --list)"
[ -n "$sweep" ] || {
  echo "bench: the domain sweep is empty" >&2
  exit 1
}
for count in $sweep; do
  case "$count" in
    1) services=(participant-a participant-b participant-c) ;;
    2) services=(participant-a participant-b participant-c participant-2-a participant-2-b participant-2-c) ;;
    3) services=(participant-a participant-b participant-c participant-2-a participant-2-b participant-2-c participant-3-a participant-3-b participant-3-c) ;;
    *)
      echo "bench: compose.bench.yaml has no topology of $count domains" >&2
      exit 1
      ;;
  esac
  echo "bench: domain scaling, $count" >&2
  profiles_used=1
  domains down -v >&2
  domains up -d --wait "${services[@]}" >&2
  domains run --rm -T --no-deps \
    --user "$(id -u):$(id -g)" \
    -v "$root/$out_dir:$container_out" \
    bench hw-bench domain-scaling ${step_flags[@]+"${step_flags[@]}"} --out "$container_out" --domains "$count"
done
domains down -v >&2

# Reassignment needs two domains: the one-domain topology goes, and only the services of
# the network profile that the measurement uses are started.
echo "bench: reassign" >&2
compose down -v >&2
profiles_used=1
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
