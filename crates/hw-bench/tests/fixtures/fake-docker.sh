#!/usr/bin/env bash
# A stand-in `docker` for the bench.sh tests: logs its arguments and answers as told
# by environment variables.
#   FAKE_DOCKER_LOG     file every call is appended to (one line per call)
#   FAKE_BUILD_STATUS   exit status of `compose build` (default 0)
#   FAKE_UP_STATUS      exit status of `compose up` (default 0)
#   FAKE_FAIL_STEP      name of an hw-bench step (static, inprocess, e2e, report) that fails
#   FAKE_DOMAIN_SWEEP   what `hw-bench domain-scaling --list` prints (default "1 2")
#   FAKE_DURATION       what `hw-bench duration` prints (default 10)
# A `report` step writes RESULTS.md into the directory bind-mounted with -v, as the
# real one does.
echo "docker $*" >> "${FAKE_DOCKER_LOG:?}"
# The host CPU description bench.sh passes into the container, as `run` would see it.
case " $* " in *" run "*) echo "env HW_BENCH_HOST_CPU=${HW_BENCH_HOST_CPU-unset}" >> "$FAKE_DOCKER_LOG.env" ;; esac

args=("$@")
sub=""
for a in "${args[@]}"; do
  case "$a" in
    build | up | run | down)
      sub="$a"
      break
      ;;
  esac
done

case "$sub" in
  build)
    exit "${FAKE_BUILD_STATUS:-0}"
    ;;
  up)
    exit "${FAKE_UP_STATUS:-0}"
    ;;
  down)
    exit 0
    ;;
  run)
    step=""
    host=""
    for i in "${!args[@]}"; do
      if [ "${args[$i]}" = "hw-bench" ]; then
        step="${args[$((i + 1))]:-}"
      fi
      if [ "${args[$i]}" = "-v" ]; then
        host="${args[$((i + 1))]%%:*}"
      fi
    done
    if [ -n "${FAKE_FAIL_STEP:-}" ] && [ "$step" = "$FAKE_FAIL_STEP" ]; then
      exit 3
    fi
    if [ "$step" = "duration" ]; then
      echo "${FAKE_DURATION:-10}"
      exit 0
    fi
    for a in "${args[@]}"; do
      if [ "$a" = "--list" ]; then
        printf '%s\n' "${FAKE_DOMAIN_SWEEP-1 2}"
      fi
    done
    if [ "$step" = "report" ] && [ -n "$host" ]; then
      printf '# fake report\n' > "$host/RESULTS.md"
    fi
    exit 0
    ;;
esac
exit 0
