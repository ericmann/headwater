#!/usr/bin/env bash
# Run demo scenarios over compose, one fresh environment per scenario and one topology up
# at a time: a `single` scenario on deploy/compose.yaml, a `network` or `compose-only`
# one on deploy/compose.network.yaml, a `cnsa` one on deploy/compose.cnsa.yaml (the third
# column of `hw demo --list`). A scenario with deploy/scenarios/<id>.compose.yaml adds that
# file after its topology file.
#   ./scripts/demo.sh <id>... | all
# Exits 0 only if at least one scenario ran and every one passed; otherwise with the
# first failing demo status (or 1). Values in the host environment override the
# scenario env files, which is how a tuning run varies a key.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

project="hw-$(printf '%s' "$root" | sha256sum | cut -c1-12)"
export HW_IMAGE="headwater:${project}"
# Empty means "let Docker pick a free port", so two checkouts never collide.
export HW_SEQ_PORT="${HW_SEQ_PORT-}"
export HW_PA_PORT="${HW_PA_PORT-}"
export HW_PB_PORT="${HW_PB_PORT-}"
export HW_PC_PORT="${HW_PC_PORT-}"

compose_file="deploy/compose.yaml"
network_file="deploy/compose.network.yaml"
cnsa_file="deploy/compose.cnsa.yaml"
# The compose file of the cycle that is up.
cycle_file="$compose_file"
scenario_dir="deploy/scenarios"
transcripts="out/transcripts"
container_transcripts="/work/out/transcripts"
# The golden normalised transcripts each scenario's compose run is compared with.
golden_dir="${HW_GOLDEN_DIR:-docs/transcripts}"

if [ "$#" -eq 0 ]; then
  echo "usage: demo.sh <scenario-id>... | all" >&2
  exit 2
fi

# Flags shared by every compose call of one cycle.
compose_args() {
  local id="${1:-}"
  local args=(-p "$project" -f "$cycle_file")
  # A scenario that changes the topology adds its own file after the topology file.
  if [ -n "$id" ] && [ -f "$scenario_dir/$id.compose.yaml" ]; then
    args+=(-f "$scenario_dir/$id.compose.yaml")
  fi
  args+=(--env-file "$scenario_dir/default.env")
  if [ -n "$id" ] && [ -f "$scenario_dir/$id.env" ]; then
    args+=(--env-file "$scenario_dir/$id.env")
  fi
  printf '%s\n' "${args[@]}"
}

compose() {
  local id="$1"
  shift
  local args=()
  while IFS= read -r line; do args+=("$line"); done < <(compose_args "$id")
  docker compose "${args[@]}" "$@"
}

active_cycle=""
cleanup() {
  local status=$?
  if [ -n "$active_cycle" ]; then
    compose "$active_cycle" down -v >/dev/null 2>&1 || true
    active_cycle=""
  fi
  exit "$status"
}
trap cleanup EXIT

echo "demo: building the image ($HW_IMAGE)" >&2
docker compose -p "$project" -f "$compose_file" build >&2

# The registered scenario ids, as the demo binary knows them.
listing="$(docker compose -p "$project" -f "$compose_file" --env-file "$scenario_dir/default.env" \
  run --rm -T --no-deps demo hw demo --list 2>/dev/null)" || {
  echo "demo: could not list the scenarios" >&2
  exit 1
}
mapfile -t known < <(printf '%s\n' "$listing" | cut -f1 | sed '/^[[:space:]]*$/d')
declare -A topology=()
while IFS=$'\t' read -r listed _title where; do
  [ -n "$listed" ] || continue
  topology["$listed"]="${where:-single}"
done <<<"$listing"

# Resolve the requested ids before starting anything.
selected=()
for want in "$@"; do
  if [ "$want" = "all" ]; then
    selected+=("${known[@]}")
    continue
  fi
  found=""
  for k in "${known[@]}"; do
    if [ "${k,,}" = "${want,,}" ]; then
      found="$k"
    fi
  done
  if [ -z "$found" ]; then
    echo "demo: unknown scenario id $want" >&2
    exit 1
  fi
  selected+=("$found")
done

mkdir -p "$transcripts"
run=0
passed=0
first_failure=0
for id in "${selected[@]}"; do
  run=$((run + 1))
  echo "demo: $id" >&2
  active_cycle="$id"
  case "${topology[$id]:-single}" in
    single) cycle_file="$compose_file" ;;
    network | compose-only) cycle_file="$network_file" ;;
    cnsa) cycle_file="$cnsa_file" ;;
    *)
      echo "demo: $id: unknown topology ${topology[$id]}" >&2
      exit 1
      ;;
  esac
  if ! compose "$id" up -d --wait >&2; then
    echo "demo: $id: the environment did not become healthy" >&2
    exit 1
  fi
  # A stale normalised transcript from an earlier run must not be compared.
  rm -f "$transcripts/$id.norm.txt"
  # Capture the demo's own status before any cleanup can change it.
  set +e
  compose "$id" run --rm -T \
    --user "$(id -u):$(id -g)" \
    -v "$root/$transcripts:$container_transcripts" \
    demo hw demo "$id" --transcripts "$container_transcripts"
  status=$?
  set -e
  compose "$id" down -v >&2 || true
  active_cycle=""
  if [ "$status" -eq 0 ]; then
    # The scenario passed its own expectations; its normalised transcript must also
    # equal the golden.
    norm="$transcripts/$id.norm.txt"
    golden="$golden_dir/$id.txt"
    if [ ! -f "$golden" ]; then
      echo "demo: $id: transcript differs from the golden (there is no golden $golden)" >&2
      status=1
    elif [ ! -f "$norm" ] || ! cmp -s "$norm" "$golden"; then
      echo "demo: $id: transcript differs from the golden" >&2
      diff -u "$golden" "$norm" >&2 || true
      status=1
    fi
  fi
  if [ "$status" -eq 0 ]; then
    passed=$((passed + 1))
  elif [ "$first_failure" -eq 0 ]; then
    first_failure="$status"
  fi
done

echo "$run scenarios run, $passed passed"
if [ "$run" -eq 0 ]; then
  echo "demo: no scenario ran" >&2
  exit 1
fi
if [ "$passed" -ne "$run" ]; then
  exit "$first_failure"
fi
exit 0
