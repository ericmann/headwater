#!/usr/bin/env bash
# A stand-in `docker` for the demo.sh tests: logs its arguments and answers as told
# by environment variables.
#   FAKE_DOCKER_LOG       file every call is appended to (one line per call)
#   FAKE_SCENARIOS        what `hw demo --list` prints (default: two scenarios)
#   FAKE_BUILD_STATUS     exit status of `compose build` (default 0)
#   FAKE_UP_STATUS        exit status of `compose up` (default 0)
#   FAKE_DEMO_STATUS      exit status of a demo run (default 0)
#   FAKE_DEMO_STATUS_<ID> exit status of the demo run for one scenario id
echo "docker $*" >> "${FAKE_DOCKER_LOG:?}"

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
    for a in "${args[@]}"; do
      if [ "$a" = "--list" ]; then
        if [ -n "${FAKE_SCENARIOS+x}" ]; then
          printf '%b' "$FAKE_SCENARIOS"
        else
          printf 'S1\tfirst\nS2\tsecond\n'
        fi
        exit 0
      fi
    done
    id=""
    for i in "${!args[@]}"; do
      if [ "${args[$i]}" = "hw" ] && [ "${args[$((i + 1))]:-}" = "demo" ]; then
        id="${args[$((i + 2))]:-}"
      fi
    done
    var="FAKE_DEMO_STATUS_${id}"
    exit "${!var:-${FAKE_DEMO_STATUS:-0}}"
    ;;
esac
exit 0
