#!/usr/bin/env bash
# Produce out/tour/tour.json from a real run (SPEC 6.6):
#   ./scripts/tour.sh
# Runs the tour's scenarios over compose, in the order of the storyboard (S5 is added
# because scene four shows it), then a benchmark unless a full run of the current commit is
# already in out/bench/results.json (then that file is used; otherwise the quick benchmark
# runs and out/bench/quick/results.json is used), then `hw tour build`. Exits non-zero if
# any part fails or the tour file is missing or empty.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if [ "$#" -gt 0 ]; then
  echo "usage: tour.sh" >&2
  exit 2
fi

tour_scenarios="S1 S2 S5 S6 S10 S8 S11 S12"
tour_file="out/tour/tour.json"

echo "tour: running the scenarios: $tour_scenarios" >&2
# shellcheck disable=SC2086
./scripts/demo.sh $tour_scenarios

commit="${HW_GIT_COMMIT:-$(git rev-parse --short HEAD 2>/dev/null || echo unknown)}"
results="out/bench/results.json"
if [ -s "$results" ] \
  && grep -Eq '"quick": *false' "$results" \
  && grep -Eq "\"commit\": *\"$commit\"" "$results"; then
  echo "tour: using the full benchmark of commit $commit in $results" >&2
else
  echo "tour: running the quick benchmark" >&2
  ./scripts/bench.sh --quick
  results="out/bench/quick/results.json"
fi

rm -f "$tour_file"
cargo run --locked -q -p hw-cli --bin hw -- tour build \
  --storyboard docs/video/storyboard.toml \
  --transcripts out/transcripts \
  --bench "$results" \
  --claims docs/CLAIMS.md \
  -o "$tour_file"

if [ ! -s "$tour_file" ]; then
  echo "tour: $tour_file was not written" >&2
  exit 1
fi
echo "tour: wrote $tour_file" >&2
