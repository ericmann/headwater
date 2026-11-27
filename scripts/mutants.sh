#!/usr/bin/env bash
# Mutation testing over the pure crates.
#   ./scripts/mutants.sh            a full pass; output under out/mutants/
#   ./scripts/mutants.sh --list     the mutant count per package, nothing run
#   ./scripts/mutants.sh --check    re-run only the mutants listed under
#                                   "## Killed by new tests" in docs/testing/mutants.md
# Environment:
#   MUTANTS_TIMEOUT_SECS   per-mutant test timeout (default 120)
#   MUTANTS_JOBS           parallel jobs (default 2)
#   MUTANTS_SCOPE=restricted   mutate only crates/hw-ledger/ and hw-types' canon.rs
# Installs cargo-mutants at the pinned version when it is absent. Not a verify command.
set -euo pipefail

version="27.1.0"
timeout_secs="${MUTANTS_TIMEOUT_SECS:-120}"
jobs="${MUTANTS_JOBS:-2}"

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

mode="run"
case "${1:-}" in
  "") ;;
  --list) mode="list" ;;
  --check) mode="check" ;;
  *)
    echo "usage: mutants.sh [--list|--check]" >&2
    exit 2
    ;;
esac
if [ "$#" -gt 1 ]; then
  echo "usage: mutants.sh [--list|--check]" >&2
  exit 2
fi

if ! cargo mutants --version 2>/dev/null | grep -q "cargo-mutants $version"; then
  echo "mutants: installing cargo-mutants $version" >&2
  cargo install cargo-mutants --version "$version" --locked
fi

# The files each package contributes, as globs; the same table drives --list.
if [ "${MUTANTS_SCOPE:-}" = "restricted" ]; then
  names=(hw-ledger hw-types)
  globs=("crates/hw-ledger/src/**/*.rs" "crates/hw-types/src/canon.rs")
else
  names=(hw-types hw-ledger hw-contracts hw-crypto)
  globs=(
    "crates/hw-types/src/**/*.rs"
    "crates/hw-ledger/src/**/*.rs"
    "crates/hw-contracts/src/**/*.rs"
    "crates/hw-crypto/src/lane_key.rs"
  )
fi
# The tests that judge a mutant: the four library packages, not the binaries.
test_args=(--test-package hw-types --test-package hw-contracts --test-package hw-ledger --test-package hw-crypto)
file_args=()
for g in "${globs[@]}"; do
  file_args+=(-f "$g")
done

count_lines() {
  if [ -f "$1" ]; then grep -c . "$1" || true; else echo 0; fi
}

if [ "$mode" = "list" ]; then
  for i in "${!names[@]}"; do
    n="$(cargo mutants --list --line-col false -f "${globs[$i]}" 2>/dev/null | grep -c . || true)"
    echo "${names[$i]}: $n"
  done
  exit 0
fi

if [ "$mode" = "check" ]; then
  table="docs/testing/mutants.md"
  if [ ! -f "$table" ]; then
    echo "mutants: $table is missing" >&2
    exit 1
  fi
  # Rows `| <file> | <mutation> | <test> |` under the heading, up to the next heading.
  # A mutation may itself contain `|` (replace || with &&), so the middle cells are
  # joined back together. Tab separates file and mutation.
  rows=()
  while IFS= read -r line; do rows+=("$line"); done < <(
    awk -F'|' '
      /^## / { in_table = ($0 == "## Killed by new tests"); next }
      in_table && /^\|/ {
        file = $2; gsub(/^ +| +$/, "", file)
        if (file ~ /^-+$/ || tolower(file) == "file" || NF < 5) next
        mutation = $3
        for (i = 4; i <= NF - 2; i++) mutation = mutation "|" $i
        gsub(/^ +| +$/, "", mutation)
        if (file != "" && mutation != "") print file "\t" mutation
      }
    ' "$table"
  )
  if [ "${#rows[@]}" -eq 0 ]; then
    echo "mutants: no rows under '## Killed by new tests' in $table" >&2
    exit 1
  fi
  mkdir -p out/mutants
  status=0
  n=0
  for row in "${rows[@]}"; do
    n=$((n + 1))
    file="${row%%$'\t'*}"
    mutation="${row#*$'\t'}"
    # Any line and column; the file path and the mutation text are literal.
    esc_file="$(printf '%s' "$file" | sed 's/[][\.*^$+?(){}|/]/\\&/g')"
    esc_mut="$(printf '%s' "$mutation" | sed 's/[][\.*^$+?(){}|/]/\\&/g')"
    re="${esc_file}:[0-9]+:[0-9]+: ${esc_mut}\$"
    outdir="out/mutants/check-$n"
    rm -rf "$outdir"
    set +e
    cargo mutants --timeout "$timeout_secs" --jobs "$jobs" -o "$outdir" -f "$file" -F "$re" "${test_args[@]}" >/dev/null 2>&1
    set -e
    caught="$(count_lines "$outdir/mutants.out/caught.txt")"
    missed="$(count_lines "$outdir/mutants.out/missed.txt")"
    timed_out="$(count_lines "$outdir/mutants.out/timeout.txt")"
    if [ "$caught" -eq 0 ] || [ "$missed" -ne 0 ] || [ "$timed_out" -ne 0 ]; then
      echo "mutants: not caught: $file: $mutation (caught $caught, missed $missed, timeout $timed_out)" >&2
      status=1
    else
      echo "mutants: caught: $file: $mutation"
    fi
  done
  if [ "$status" -ne 0 ]; then
    echo "mutants: FAIL" >&2
    exit 1
  fi
  echo "mutants: ok (${#rows[@]} mutants caught)"
  exit 0
fi

mkdir -p out/mutants
set +e
cargo mutants --timeout "$timeout_secs" --jobs "$jobs" -o out/mutants "${file_args[@]}" "${test_args[@]}"
st=$?
set -e
# 0 all caught, 2 some missed, 3 some timed out are results; anything else is a failure.
case "$st" in
  0 | 2 | 3) ;;
  *)
    echo "mutants: cargo mutants failed with status $st" >&2
    exit "$st"
    ;;
esac
dir="out/mutants/mutants.out"
caught="$(count_lines "$dir/caught.txt")"
missed="$(count_lines "$dir/missed.txt")"
timed_out="$(count_lines "$dir/timeout.txt")"
unviable="$(count_lines "$dir/unviable.txt")"
echo "mutants: $caught caught, $missed missed, $timed_out timeout, $unviable unviable"
if [ $((caught + missed + timed_out + unviable)) -eq 0 ]; then
  echo "mutants: no mutant was generated" >&2
  exit 1
fi
