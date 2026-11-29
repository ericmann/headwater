#!/usr/bin/env bash
# Regenerate the golden normalised transcripts under docs/transcripts/ from an
# in-process run of every scenario, and print the diff against what was there.
#   ./scripts/bless-transcripts.sh [<root>]
# This script is the only thing that writes under docs/transcripts/. It exits
# non-zero if the demo run fails or produces no normalised transcript.
set -euo pipefail

root=""
for arg in "$@"; do
  case "$arg" in
    -*)
      echo "usage: bless-transcripts.sh [<root>]" >&2
      exit 2
      ;;
    *) root="$arg" ;;
  esac
done
if [ -z "$root" ]; then
  root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fi
cd "$root"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

if ! cargo run --locked -q -p hw-cli --bin hw -- demo all --in-process --transcripts "$tmp" >"$tmp/run.log" 2>&1; then
  cat "$tmp/run.log" >&2
  echo "bless-transcripts: the demo run failed; nothing was written" >&2
  exit 1
fi

norms=()
for f in "$tmp"/*.norm.txt; do
  [ -e "$f" ] && norms+=("$f")
done
if [ "${#norms[@]}" -eq 0 ]; then
  echo "bless-transcripts: the demo run produced no normalised transcript" >&2
  exit 1
fi

golden="$root/docs/transcripts"
mkdir -p "$golden"
changed=0
for f in "${norms[@]}"; do
  id="$(basename "$f" .norm.txt)"
  if [ -f "$golden/$id.txt" ]; then
    if ! diff -u "$golden/$id.txt" "$f"; then
      changed=$((changed + 1))
    fi
  else
    echo "bless-transcripts: $id is new"
    changed=$((changed + 1))
  fi
  cp "$f" "$golden/$id.txt"
done
echo "bless-transcripts: wrote ${#norms[@]} files, $changed changed"
