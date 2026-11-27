#!/usr/bin/env bash
# Fails if any .rs under <root>/crates lacks the SPDX header as its first line.
set -euo pipefail
root="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
want='// SPDX-License-Identifier: Apache-2.0'
count=0
bad=0
while IFS= read -r -d '' f; do
  count=$((count + 1))
  first="$(head -n 1 "$f" || true)"
  if [ "$first" != "$want" ]; then
    echo "check-headers: $f: first line must be '$want'" >&2
    bad=$((bad + 1))
  fi
done < <(find "$root/crates" -name '*.rs' -type f -print0 2>/dev/null)
if [ "$count" -eq 0 ]; then
  echo "check-headers: no .rs files found under $root/crates" >&2
  exit 1
fi
if [ "$bad" -ne 0 ]; then
  exit 1
fi
echo "check-headers: ok ($count files)"
