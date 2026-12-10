#!/usr/bin/env bash
# A stand-in `cargo` for the preflight and mutants tests: logs its arguments and fails
# when the subcommand (check, fmt, clippy, test) is the value of FAKE_CARGO_FAIL.
#   FAKE_STEP_LOG     file every call is appended to
#   FAKE_CARGO_FAIL   the cargo subcommand that exits 1
# It also plays `cargo mutants` and `cargo install`:
#   FAKE_MUTANTS_VERSION   what `cargo mutants --version` reports (unset: not installed)
#   FAKE_MUTANTS_CAUGHT    how many mutants a run writes to caught.txt (default 3)
#   FAKE_MUTANTS_MISSED    how many it writes to missed.txt (default 0)
#   FAKE_MUTANTS_CAUGHT_LIST  file whose lines a run with -F writes to caught.txt
#   FAKE_MUTANTS_MISSED_LIST  file whose lines a run with -F writes to missed.txt
#   FAKE_MUTANTS_LIST      how many lines `--list` prints (default 5)
echo "cargo $*" >> "${FAKE_STEP_LOG:?}"
if [ "${1:-}" = "install" ]; then
  exit 0
fi
if [ "${1:-}" = "mutants" ]; then
  shift
  out=""
  re=""
  list=0
  for ((i = 1; i <= $#; i++)); do
    case "${!i}" in
      --version)
        if [ -n "${FAKE_MUTANTS_VERSION:-}" ]; then
          echo "cargo-mutants $FAKE_MUTANTS_VERSION"
          exit 0
        fi
        exit 1
        ;;
      --list) list=1 ;;
      -o)
        j=$((i + 1))
        out="${!j}"
        ;;
      -F)
        j=$((i + 1))
        re="${!j}"
        ;;
    esac
  done
  if [ "$list" -eq 1 ]; then
    for ((n = 1; n <= ${FAKE_MUTANTS_LIST:-5}; n++)); do echo "crates/x/src/y.rs:$n:1: replace f with g"; done
    exit 0
  fi
  dir="$out/mutants.out"
  mkdir -p "$dir"
  : > "$dir/caught.txt"
  : > "$dir/missed.txt"
  : > "$dir/timeout.txt"
  : > "$dir/unviable.txt"
  caught="${FAKE_MUTANTS_CAUGHT:-3}"
  missed="${FAKE_MUTANTS_MISSED:-0}"
  if [ -n "$re" ]; then
    # A targeted run reports exactly the mutants the test lists.
    caught=0
    missed=0
    if [ -n "${FAKE_MUTANTS_CAUGHT_LIST:-}" ]; then cat "$FAKE_MUTANTS_CAUGHT_LIST" >> "$dir/caught.txt"; fi
    if [ -n "${FAKE_MUTANTS_MISSED_LIST:-}" ]; then
      cat "$FAKE_MUTANTS_MISSED_LIST" >> "$dir/missed.txt"
      exit 2
    fi
    exit 0
  fi
  for ((n = 1; n <= caught; n++)); do echo "mutant $n" >> "$dir/caught.txt"; done
  for ((n = 1; n <= missed; n++)); do echo "mutant $n" >> "$dir/missed.txt"; done
  if [ "$missed" -gt 0 ]; then exit 2; fi
  exit 0
fi
if [ "${1:-}" = "${FAKE_CARGO_FAIL:-}" ]; then
  echo "fake cargo: $1 failed" >&2
  exit 1
fi
# It plays `hw-bench` for the evidence.sh tests: `cargo run ... hw-bench -- <sub> ...`.
#   FAKE_HW_BENCH_FAIL   the hw-bench subcommand that exits 1
# median, report, thresholds and evidence write what they are told to (-o / --out); the
# others write nothing.
if [ "${1:-}" = "run" ] && [[ " $* " == *" hw-bench "* ]]; then
  args=("$@")
  sub=""
  dest=""
  for ((i = 0; i < ${#args[@]}; i++)); do
    case "${args[$i]}" in
      --) sub="${args[$((i + 1))]:-}" ;;
      -o | --out) dest="${args[$((i + 1))]:-}" ;;
    esac
  done
  if [ -n "${FAKE_HW_BENCH_FAIL:-}" ] && [ "$sub" = "$FAKE_HW_BENCH_FAIL" ]; then
    echo "fake hw-bench: $sub failed" >&2
    exit 1
  fi
  case "$sub" in
    median | report | thresholds)
      if [ -n "$dest" ]; then
        mkdir -p "$(dirname "$dest")"
        echo "fake $sub" > "$dest"
      fi
      ;;
    profiles)
      if [ -n "$dest" ]; then
        mkdir -p "$dest"
        for f in profiles.md profiles.csv after-quantum-day.md after-quantum-day.csv; do echo "fake $f" > "$dest/$f"; done
      fi
      ;;
    evidence)
      if [ -n "$dest" ]; then
        mkdir -p "$dest"
        for f in machine.json slots.json EVIDENCE.md; do echo "fake $f" > "$dest/$f"; done
      fi
      ;;
  esac
fi
exit 0
