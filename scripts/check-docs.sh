#!/usr/bin/env bash
# Parse every Mermaid diagram of the documentation (SPEC 6.11):
#   ./scripts/check-docs.sh [--runner container|npx] [<file>...]
# Without files it takes every .md under docs/ (not docs/flights/), README.md and every
# figure source docs/figures/*.mmd, and fails if there is no figure source. It extracts
# each fenced `mermaid` block (a .mmd file is one diagram as a whole) to a temporary
# directory and renders it with @mermaid-js/mermaid-cli, which fails on a block that does not parse. The default runner
# is a container image pinned by digest, so the host needs no Node or browser; if that
# image cannot be pulled or run, it falls back to `npx` at the same version and says so.
# --runner forces one path. Exits non-zero if any block fails and if it finds no block.
# Needs the network (the image, or the npm package).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

# One version of mermaid-cli, for both runners. The image holds exactly this version.
MERMAID_CLI_VERSION="11.4.2"
MERMAID_IMAGE="ghcr.io/mermaid-js/mermaid-cli/mermaid-cli@sha256:99c983b3ab4e14033f2880bc1b9de17e5090b4515dabd63fe9cf8c0ae6130956"

usage() {
  echo "usage: check-docs.sh [--runner container|npx] [<file>...]" >&2
}

runner=""
files=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --runner)
      if [ "$#" -lt 2 ]; then
        usage
        exit 2
      fi
      runner="$2"
      shift
      case "$runner" in
        container | npx) ;;
        *)
          usage
          exit 2
          ;;
      esac
      ;;
    -*)
      usage
      exit 2
      ;;
    *) files+=("$1") ;;
  esac
  shift
done

defaults=0
figures=0
if [ "${#files[@]}" -eq 0 ]; then
  defaults=1
  while IFS= read -r f; do files+=("$f"); done < <(find docs -name '*.md' -not -path 'docs/flights/*' | sort)
  [ -f README.md ] && files+=("README.md")
  for f in docs/figures/*.mmd; do
    [ -f "$f" ] || continue
    files+=("$f")
    figures=$((figures + 1))
  done
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# The container writes its output here as another user.
chmod 777 "$work"

# Extract: one $work/<n>.mmd per block, and a label for each.
labels=()
count=0
for f in "${files[@]}"; do
  if [ ! -f "$f" ]; then
    echo "check-docs: $f does not exist" >&2
    exit 1
  fi
  if [[ "$f" == *.mmd ]]; then
    count=$((count + 1))
    cat "$f" >"$work/$count.mmd"
    labels+=("$f")
    continue
  fi
  block=0
  inside=0
  while IFS= read -r line || [ -n "$line" ]; do
    trimmed="${line#"${line%%[![:space:]]*}"}"
    if [ "$inside" -eq 0 ]; then
      if [ "$trimmed" = '```mermaid' ]; then
        inside=1
        block=$((block + 1))
        count=$((count + 1))
        : >"$work/$count.mmd"
        labels+=("$f block $block")
      fi
    elif [ "${trimmed:0:3}" = '```' ]; then
      inside=0
    else
      printf '%s\n' "$line" >>"$work/$count.mmd"
    fi
  done <"$f"
done

if [ "$count" -eq 0 ]; then
  echo "check-docs: no mermaid block found in ${files[*]}" >&2
  exit 1
fi
if [ "$defaults" -eq 1 ] && [ "$figures" -eq 0 ]; then
  echo "check-docs: no figure source found in docs/figures" >&2
  exit 1
fi

# Choose the runner.
puppeteer_config="$work/puppeteer.json"
echo '{"args": ["--no-sandbox"]}' >"$puppeteer_config"
if [ -z "$runner" ]; then
  if docker run --rm --entrypoint sh "$MERMAID_IMAGE" -c true >/dev/null 2>&1; then
    runner="container"
  else
    echo "check-docs: the container image cannot be run; falling back to npx" >&2
    runner="npx"
  fi
fi
if [ "$runner" = "container" ]; then
  echo "check-docs: runner: container $MERMAID_IMAGE" >&2
else
  echo "check-docs: runner: npx @mermaid-js/mermaid-cli@$MERMAID_CLI_VERSION" >&2
fi

render() {
  local n="$1"
  if [ "$runner" = "container" ]; then
    docker run --rm --user "$(id -u):$(id -g)" -v "$work":/data "$MERMAID_IMAGE" \
      -i "/data/$n.mmd" -o "/data/$n.svg" -q
  else
    npx --yes "@mermaid-js/mermaid-cli@$MERMAID_CLI_VERSION" \
      -p "$puppeteer_config" -i "$work/$n.mmd" -o "$work/$n.svg" -q
  fi
}

failed=0
for ((n = 1; n <= count; n++)); do
  label="${labels[$((n - 1))]}"
  if out="$(render "$n" 2>&1)"; then
    echo "check-docs: ok: $label"
  else
    failed=$((failed + 1))
    echo "check-docs: FAIL: $label does not render" >&2
    printf '%s\n' "$out" | head -6 | sed 's/^/  /' >&2
  fi
done

echo "check-docs: $count block(s), $failed failed" >&2
if [ "$failed" -gt 0 ]; then
  exit 1
fi
