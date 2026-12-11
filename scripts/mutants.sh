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
#   MUTANTS_SCOPE=reassign     mutate only the 0.3 ledger and contract code: links.rs,
#                              reassign.rs, swap.rs and the reassigners, Renew and fetch
#                              functions
#   MUTANTS_SCOPE=algorithms   mutate only the 0.4 ledger code: quantum_day.rs, identity.rs
#                              and links.rs, the rule-11 and step-6 functions of
#                              submission.rs and reassign.rs, genesis_state_params in
#                              state.rs, and the DomainParams conversions of hw-types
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
re_args=()
if [ "${MUTANTS_SCOPE:-}" = "reassign" ]; then
  names=(hw-ledger hw-contracts)
  globs=(
    "crates/hw-ledger/src/{links,reassign}.rs"
    "crates/hw-contracts/src/{swap,interpreter,iou,treasury,proposal}.rs"
  )
  # Whole files for links, reassign and swap; by function in the others.
  re_args=(--re '(links|reassign|swap)\.rs:|reassigners|Renew|fetch')
elif [ "${MUTANTS_SCOPE:-}" = "algorithms" ]; then
  names=(hw-ledger hw-types)
  globs=(
    "crates/hw-ledger/src/{quantum_day,identity,links,submission,reassign,state}.rs"
    "crates/hw-types/src/genesis.rs"
  )
  # Whole files for three, and by function in the rest.
  re_args=(--re '(quantum_day|identity|links)\.rs:|(submission|reassign)\.rs:.*(quantum_day_check|lane_retired|assign)|state\.rs:.*genesis_state_params|genesis\.rs:.*(DomainParams|ParamsError|row_of|rows_of)')
elif [ "${MUTANTS_SCOPE:-}" = "restricted" ]; then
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
    n="$(cargo mutants --list --line-col false -f "${globs[$i]}" ${re_args[@]+"${re_args[@]}"} 2>/dev/null | grep -c . || true)"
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
  # One cargo-mutants run for every row: a regex per row (any line and column, the
  # file and the mutation text literal), joined by `|`, so the build and the baseline
  # test run happen once.
  mkdir -p out/mutants
  outdir="out/mutants/check"
  rm -rf "$outdir"
  combined=""
  check_files=()
  for row in "${rows[@]}"; do
    file="${row%%$'\t'*}"
    mutation="${row#*$'\t'}"
    esc_file="$(printf '%s' "$file" | sed 's/[][\.*^$+?(){}|/]/\\&/g')"
    esc_mut="$(printf '%s' "$mutation" | sed 's/[][\.*^$+?(){}|/]/\\&/g')"
    combined="${combined:+$combined|}(${esc_file}:[0-9]+:[0-9]+: ${esc_mut}\$)"
    case " ${check_files[*]:-} " in
      *" $file "*) ;;
      *) check_files+=("$file") ;;
    esac
  done
  check_file_args=()
  for f in "${check_files[@]}"; do
    check_file_args+=(-f "$f")
  done
  set +e
  cargo mutants --timeout "$timeout_secs" --jobs "$jobs" -o "$outdir" "${check_file_args[@]}" -F "$combined" "${test_args[@]}" >/dev/null 2>&1
  set -e
  # `file:line:col: mutation` becomes `file: mutation`.
  normalise() {
    if [ -f "$1" ]; then sed -E 's/^([^:]+):[0-9]+:[0-9]+: /\1: /' "$1"; fi
  }
  normalise "$outdir/mutants.out/caught.txt" >"$outdir/caught.norm"
  { normalise "$outdir/mutants.out/missed.txt"; normalise "$outdir/mutants.out/timeout.txt"; } >"$outdir/not-caught.norm"
  status=0
  for row in "${rows[@]}"; do
    file="${row%%$'\t'*}"
    mutation="${row#*$'\t'}"
    want="$file: $mutation"
    if grep -Fxq -- "$want" "$outdir/not-caught.norm"; then
      echo "mutants: not caught (missed or timed out): $file: $mutation" >&2
      status=1
    elif grep -Fxq -- "$want" "$outdir/caught.norm"; then
      echo "mutants: caught: $file: $mutation"
    else
      echo "mutants: not caught (no such mutant was generated): $file: $mutation" >&2
      status=1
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
cargo mutants --timeout "$timeout_secs" --jobs "$jobs" -o out/mutants "${file_args[@]}" ${re_args[@]+"${re_args[@]}"} "${test_args[@]}"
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
