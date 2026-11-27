#!/usr/bin/env bash
# Check that every committed test vector is the published one.
#   ./scripts/check-vectors.sh [--offline] [<root>]
# Online: downloads every `url` of every SOURCE.toml under
# <root>/crates/hw-crypto/tests/vectors/, checks its SHA-256, re-extracts with
# extract.py and compares with the committed file byte for byte.
# --offline: no download; every file beside a SOURCE.toml has an entry and matches its
# committed sha256. Exits non-zero, naming the file and the reason, when it finds no
# SOURCE.toml, an empty one, a vector directory without one, or any mismatch.
set -euo pipefail

offline=0
root=""
for arg in "$@"; do
  case "$arg" in
    --offline) offline=1 ;;
    -*)
      echo "usage: check-vectors.sh [--offline] [<root>]" >&2
      exit 2
      ;;
    *) root="$arg" ;;
  esac
done
if [ -z "$root" ]; then
  root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fi

vectors="$root/crates/hw-crypto/tests/vectors"
extract="$vectors/extract.py"
if [ ! -f "$extract" ]; then
  echo "check-vectors: $extract is missing" >&2
  exit 1
fi

sources=()
while IFS= read -r f; do sources+=("$f"); done < <(find "$vectors" -name SOURCE.toml | sort)
if [ "${#sources[@]}" -eq 0 ]; then
  echo "check-vectors: no SOURCE.toml under $vectors" >&2
  exit 1
fi

status=0
for dir in "$vectors"/*/; do
  if [ ! -f "${dir}SOURCE.toml" ]; then
    echo "check-vectors: ${dir%/}: vector directory has no SOURCE.toml" >&2
    status=1
  fi
done

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

for source in "${sources[@]}"; do
  if [ "$offline" -eq 1 ]; then
    python3 -I "$extract" --check "$source" --offline >"$tmp/out" || status=1
  else
    if ! python3 -I "$extract" --list-urls "$source" >"$tmp/urls" 2>"$tmp/err"; then
      cat "$tmp/err" >&2
      status=1
      continue
    fi
    mkdir -p "$tmp/up"
    while read -r sha url; do
      if [ ! -f "$tmp/up/$sha" ]; then
        echo "check-vectors: downloading $url"
        if ! curl -fsSL -o "$tmp/up/$sha" "$url"; then
          echo "check-vectors: $url: download failed" >&2
          status=1
        fi
      fi
    done <"$tmp/urls"
    python3 -I "$extract" --check "$source" --upstream-dir "$tmp/up" >"$tmp/out" || status=1
  fi
  cat "$tmp/out" >&2
done

if [ "$status" -ne 0 ]; then
  echo "check-vectors: FAIL" >&2
  exit 1
fi
if [ "$offline" -eq 1 ]; then
  echo "check-vectors: ok (offline, ${#sources[@]} sources)"
else
  echo "check-vectors: ok (${#sources[@]} sources)"
fi
