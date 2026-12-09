#!/usr/bin/env bash
# Write golden normalised transcripts under docs/transcripts/ and print the diff
# against what was there.
#   ./scripts/bless-transcripts.sh [--allow-legacy] [--from <dir>] [--root <dir>] [<id>...]
# Without --from the named scenarios run in process; with --from the files
# <dir>/<id>.norm.txt of an earlier run are copied (a compose run, say). Without
# ids every in-process scenario after S21 is blessed. S1 to S21 are the regression
# test of earlier releases and are refused unless --allow-legacy is given.
# This script is the only thing that writes under docs/transcripts/. It exits
# non-zero if the demo run fails or a scenario produced no normalised transcript.
set -euo pipefail

usage() {
  echo "usage: bless-transcripts.sh [--allow-legacy] [--from <dir>] [--root <dir>] [<id>...]" >&2
  exit 2
}

is_legacy() {
  case "$1" in
    S[1-9] | S1[0-9] | S2[01]) return 0 ;;
    *) return 1 ;;
  esac
}

root=""
from=""
allow_legacy=0
ids=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --allow-legacy) allow_legacy=1 ;;
    --from)
      [ "$#" -ge 2 ] || usage
      from="$2"
      shift
      ;;
    --root)
      [ "$#" -ge 2 ] || usage
      root="$2"
      shift
      ;;
    -*) usage ;;
    *) ids+=("$(printf '%s' "$1" | tr '[:lower:]' '[:upper:]')") ;;
  esac
  shift
done

for id in ${ids[@]+"${ids[@]}"}; do
  if [ "$allow_legacy" -eq 0 ] && is_legacy "$id"; then
    echo "bless-transcripts: refusing legacy id $id (S1 to S21 are the regression test)" >&2
    exit 2
  fi
done

if [ -n "$from" ]; then
  if [ "${#ids[@]}" -eq 0 ]; then
    echo "bless-transcripts: --from needs the ids to copy" >&2
    usage
  fi
  from="$(cd "$from" && pwd)"
fi

if [ -z "$root" ]; then
  root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fi
cd "$root"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

hw() {
  cargo run --locked -q -p hw-cli --bin hw -- "$@"
}

if [ "${#ids[@]}" -eq 0 ]; then
  if ! hw demo --list >"$tmp/list.txt" 2>"$tmp/list.log"; then
    cat "$tmp/list.log" >&2
    echo "bless-transcripts: cannot list the scenarios; nothing was written" >&2
    exit 1
  fi
  while IFS=$'\t' read -r id _title where; do
    [ -n "$id" ] || continue
    [ "${where:-}" = "compose-only" ] && continue
    if [ "$allow_legacy" -eq 0 ] && is_legacy "$id"; then
      continue
    fi
    ids+=("$id")
  done <"$tmp/list.txt"
  if [ "${#ids[@]}" -eq 0 ]; then
    echo "bless-transcripts: no scenario to bless" >&2
    exit 1
  fi
fi

source_dir="$from"
if [ -z "$source_dir" ]; then
  source_dir="$tmp"
  if ! hw demo "${ids[@]}" --in-process --transcripts "$tmp" >"$tmp/run.log" 2>&1; then
    cat "$tmp/run.log" >&2
    echo "bless-transcripts: the demo run failed; nothing was written" >&2
    exit 1
  fi
fi

for id in "${ids[@]}"; do
  if [ ! -s "$source_dir/$id.norm.txt" ]; then
    echo "bless-transcripts: $id produced no normalised transcript; nothing was written" >&2
    exit 1
  fi
done

golden="$root/docs/transcripts"
mkdir -p "$golden"
changed=0
for id in "${ids[@]}"; do
  new="$source_dir/$id.norm.txt"
  if [ -f "$golden/$id.txt" ]; then
    if ! diff -u "$golden/$id.txt" "$new"; then
      changed=$((changed + 1))
    fi
  else
    echo "bless-transcripts: $id is new"
    changed=$((changed + 1))
  fi
  cp "$new" "$golden/$id.txt"
done
echo "bless-transcripts: wrote ${#ids[@]} files, $changed changed"
