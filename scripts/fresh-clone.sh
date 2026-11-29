#!/usr/bin/env bash
# Run preflight in a fresh clone of the current commit (SPEC 7):
#   ./scripts/fresh-clone.sh [preflight arguments...]
# Clones this repository's HEAD into a temporary directory, so nothing untracked or ignored
# in the working tree can make a run pass, runs ./scripts/preflight.sh there with the
# arguments given, prints the last line of its output and exits with its status. The
# directory is removed on exit. Compose project names derive from the checkout path, so the
# clone's containers do not collide with the working tree's.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

commit="$(git rev-parse HEAD)"
echo "fresh-clone: commit $commit"
if [ -n "$(git status --porcelain)" ]; then
  echo "fresh-clone: warning: the working tree has uncommitted or untracked changes; they are not in the clone" >&2
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/fresh-clone.XXXXXX")"
cleanup() {
  rm -rf "$work"
}
trap cleanup EXIT

clone="$work/clone"
git clone --quiet --no-hardlinks --no-checkout "$root" "$clone"
if ! git -C "$clone" checkout --quiet "$commit" 2>/dev/null; then
  # A commit that no branch reaches is not cloned; fetch it by hash.
  git -C "$clone" fetch --quiet "$root" "$commit"
  git -C "$clone" checkout --quiet "$commit"
fi

if [ ! -f "$clone/scripts/preflight.sh" ]; then
  echo "fresh-clone: the clone of $commit has no scripts/preflight.sh" >&2
  exit 1
fi

log="$work/preflight.out"
set +e
(cd "$clone" && ./scripts/preflight.sh "$@") 2>&1 | tee "$log"
status="${PIPESTATUS[0]}"
set -e
echo "fresh-clone: last preflight line: $(grep -v '^[[:space:]]*$' "$log" | tail -n 1)"
exit "$status"
