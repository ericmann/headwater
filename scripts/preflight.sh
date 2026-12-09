#!/usr/bin/env bash
# The single verification entry point: runs every check, in order, stopping at the first
# failure, and prints one summary line per step.
#   ./scripts/preflight.sh [--quick] [--full] [--no-docker] [--scenarios "<ids>"] [--bench]
#     --quick       nothing after the vectors step, which then checks offline
#     --full        also run the slower checks (the mutation re-check)
#     --no-docker   skip every step that needs compose
#     --scenarios   scenario ids for the demo step (default: all)
#     --bench       also run the quick benchmark step
# The last line is `preflight: PASS` or `preflight: FAIL <step>`.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

usage() {
  echo "usage: preflight.sh [--quick] [--full] [--no-docker] [--scenarios \"<ids>\"] [--bench]" >&2
}

quick=0
full=0
no_docker=0
with_bench=0
scenarios="all"
while [ "$#" -gt 0 ]; do
  case "$1" in
    --quick) quick=1 ;;
    --full) full=1 ;;
    --no-docker) no_docker=1 ;;
    --bench) with_bench=1 ;;
    --scenarios)
      if [ "$#" -lt 2 ]; then
        usage
        exit 2
      fi
      scenarios="$2"
      shift
      ;;
    *)
      usage
      exit 2
      ;;
  esac
  shift
done

# The vectors step compares against the published sources, which needs the network;
# --quick checks the committed files only.
vectors_cmd="./scripts/check-vectors.sh"
if [ "$quick" -eq 1 ]; then
  vectors_cmd="./scripts/check-vectors.sh --offline"
fi

# The docs step renders every Mermaid block. It needs the network, not compose: with
# --no-docker it uses npx instead of the container runner.
docs_cmd="./scripts/check-docs.sh"
if [ "$no_docker" -eq 1 ]; then
  docs_cmd="./scripts/check-docs.sh --runner npx"
fi

# The step table: name | command | flags. Flags: `late` (skipped by --quick),
# `docker` (skipped by --no-docker), `bench` (runs only with --bench), `tour` (skipped
# when --scenarios leaves out a scenario of the tour), `full` (runs only with --full).
# Add a row here
# when a new check joins.
steps=(
  "typecheck|cargo check --workspace --all-targets --locked|"
  "fmt|cargo fmt --all -- --check|"
  "clippy|cargo clippy --workspace --all-targets --locked -- -D warnings|"
  "headers|./scripts/check-headers.sh|"
  "deps|./scripts/check-deps.sh|"
  "test|cargo test --workspace --locked|"
  "vectors|${vectors_cmd}|"
  "docs|${docs_cmd}|late"
  "figures|./scripts/figures.sh|late docker"
  "demo|./scripts/demo.sh ${scenarios}|late docker"
  "smoke|./scripts/smoke.sh|late docker"
  "recovery|./scripts/recovery.sh|late docker"
  "soak|./scripts/soak.sh|late"
  "bench|./scripts/bench.sh --quick|late docker bench"
  "bench-check|cargo run --locked -q -p hw-bench --bin hw-bench -- check --results out/bench/quick/results.json --thresholds docs/bench/thresholds.toml|late docker bench"
  "tour|cargo run --locked -q -p hw-cli --bin hw -- tour build --storyboard docs/video/storyboard.toml --transcripts out/transcripts --bench out/bench/quick/results.json --claims docs/CLAIMS.md -o out/tour/tour.json|late docker bench tour"
  "mutants|./scripts/mutants.sh --check|late full"
)

# The scenarios the tour's storyboard shows; the tour step needs all of their transcripts.
tour_scenarios="S1 S2 S5 S6 S8 S10 S11 S12"

logdir="out/preflight"
mkdir -p "$logdir"

names=()
results=()
failed=""
ran=0

for row in "${steps[@]}"; do
  IFS='|' read -r name cmd flags <<<"$row"
  names+=("$name")
  reason=""
  case " $flags " in *" late "*) [ "$quick" -eq 1 ] && reason="--quick" ;; esac
  if [ -z "$reason" ]; then
    case " $flags " in *" docker "*) [ "$no_docker" -eq 1 ] && reason="--no-docker" ;; esac
  fi
  if [ -z "$reason" ]; then
    case " $flags " in *" bench "*) [ "$with_bench" -eq 0 ] && reason="no --bench" ;; esac
  fi
  if [ -z "$reason" ]; then
    case " $flags " in *" full "*) [ "$full" -eq 0 ] && reason="no --full" ;; esac
  fi
  if [ -z "$reason" ]; then
    case " $flags " in
      *" tour "*)
        if [ "$scenarios" != "all" ]; then
          for id in $tour_scenarios; do
            case " $scenarios " in
              *" $id "*) ;;
              *)
                reason="--scenarios lacks $id"
                break
                ;;
            esac
          done
        fi
        ;;
    esac
  fi
  if [ -z "$reason" ] && [ -n "$failed" ]; then
    reason="after failure"
  fi
  if [ -n "$reason" ]; then
    results+=("SKIPPED ($reason)")
    continue
  fi

  echo "preflight: $name: $cmd"
  start=$SECONDS
  set +e
  bash -c "$cmd" 2>&1 | tee "$logdir/$name.log"
  status=${PIPESTATUS[0]}
  set -e
  took=$((SECONDS - start))
  ran=$((ran + 1))
  if [ "$status" -eq 0 ]; then
    results+=("PASS ${took}s")
  else
    results+=("FAIL ${took}s")
    failed="$name"
  fi
done

for i in "${!names[@]}"; do
  echo "preflight: ${names[$i]} ${results[$i]}"
done

if [ -n "$failed" ]; then
  echo "preflight: FAIL $failed"
  exit 1
fi
if [ "$ran" -eq 0 ]; then
  echo "preflight: FAIL nothing ran"
  exit 1
fi
echo "preflight: PASS"
