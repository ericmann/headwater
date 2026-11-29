#!/usr/bin/env bash
# Run the simulation soak: many seeds on a pool of threads, release build.
#   ./scripts/soak.sh [--seeds n] [--from u64]
# Without --seeds the binary takes sim.soak_seeds from Config (HW_SIM_SOAK_SEEDS shortens
# it); this script holds no seed count. Exits with the binary's status, and non-zero when
# the binary's last line does not report at least one seed.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

args=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --seeds | --from)
      if [ "$#" -lt 2 ]; then
        echo "usage: soak.sh [--seeds n] [--from u64]" >&2
        exit 2
      fi
      args+=("$1" "$2")
      shift
      ;;
    *)
      echo "usage: soak.sh [--seeds n] [--from u64]" >&2
      exit 2
      ;;
  esac
  shift
done

log="$(mktemp)"
trap 'rm -f "$log"' EXIT

set +e
cargo run --release --locked -q -p hw-sim --bin hw-sim -- soak ${args[@]+"${args[@]}"} 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
set -e

last="$(tail -n 1 "$log")"
if [[ "$last" =~ ^soak:\ ([0-9]+)\ seeds,\ [0-9]+\ failed$ ]] && [ "${BASH_REMATCH[1]}" -ge 1 ]; then
  exit "$status"
fi
echo "soak: the simulation did not report a seed count of at least one (last line: '$last')" >&2
if [ "$status" -ne 0 ]; then
  exit "$status"
fi
exit 1
