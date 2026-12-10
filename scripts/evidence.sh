#!/usr/bin/env bash
# Export everything the owner's documents quote, into out/evidence/ (SPEC 6.12):
#   ./scripts/evidence.sh [--runs n] [--write-baselines]
# Runs every scenario over compose (stopping if one fails), renders the figures into
# out/evidence/figures/, runs the full benchmark n times
# (default three) keeping each results.json, reduces the runs to a median, regenerates
# docs/bench/RESULTS.md with the runs side by side, writes the two comparison tables
# (profiles and after-quantum-day) as Markdown and CSV, and resolves the twenty evidence slots.
# With --write-baselines it also writes the full-run baselines, and the sizes, of
# docs/bench/thresholds.toml from the median; without it that file is never touched.
# Exits non-zero if any step fails or a slot is empty. Not a verify command, not a preflight
# step: a full run takes about forty minutes.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

usage() {
  echo "usage: evidence.sh [--runs n] [--write-baselines]" >&2
}

runs=3
write_baselines=0
while [ "$#" -gt 0 ]; do
  case "$1" in
    --runs)
      if [ "$#" -lt 2 ]; then
        usage
        exit 2
      fi
      runs="$2"
      shift
      ;;
    --write-baselines) write_baselines=1 ;;
    *)
      usage
      exit 2
      ;;
  esac
  shift
done
if ! [[ "$runs" =~ ^[0-9]+$ ]] || [ "$runs" -lt 1 ]; then
  echo "evidence: --runs must be a whole number of at least one (got '$runs')" >&2
  exit 2
fi

out="out/evidence"
hw_bench() {
  cargo run --locked -q -p hw-bench --bin hw-bench -- "$@"
}

rm -rf "$out"
mkdir -p "$out/bench" "$out/transcripts"

echo "evidence: running every scenario" >&2
./scripts/demo.sh all

copied=0
for f in out/transcripts/*.txt out/transcripts/*.json; do
  [ -e "$f" ] || continue
  case "$f" in *.norm.txt) continue ;; esac
  cp "$f" "$out/transcripts/"
  copied=$((copied + 1))
done
if [ "$copied" -eq 0 ]; then
  echo "evidence: the scenarios left no transcript in out/transcripts" >&2
  exit 1
fi

echo "evidence: rendering the figures" >&2
./scripts/figures.sh
cp -R out/figures "$out/figures"

run_files=()
for ((i = 1; i <= runs; i++)); do
  echo "evidence: full benchmark $i of $runs" >&2
  ./scripts/bench.sh
  cp out/bench/results.json "$out/bench/run-$i.json"
  run_files+=("$out/bench/run-$i.json")
done

echo "evidence: median of $runs runs" >&2
hw_bench median --runs "${run_files[@]}" -o "$out/bench/median.json"
hw_bench report --median "$out/bench/median.json" --runs "${run_files[@]}" --out docs/bench/RESULTS.md

# The two comparison tables, from the median only, as Markdown and as CSV.
hw_bench profiles --median "$out/bench/median.json" --runs "${run_files[@]}" --out "$out"

commit="${HW_GIT_COMMIT:-$(git rev-parse --short HEAD 2>/dev/null || echo unknown)}"
docker_version="$(docker version --format '{{.Server.Version}}' 2>/dev/null || true)"
docker_version="${docker_version:-unknown}"
hw_bench evidence \
  --transcripts "$out/transcripts" \
  --median "$out/bench/median.json" \
  --commit "$commit" \
  --uname "$(uname -srm)" \
  --docker-version "$docker_version" \
  -o "$out"

if [ "$write_baselines" -eq 1 ]; then
  hw_bench thresholds --median "$out/bench/median.json" --out docs/bench/thresholds.toml
fi
echo "evidence: wrote $out"
