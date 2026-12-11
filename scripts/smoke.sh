#!/usr/bin/env bash
# Smoke test of the compose stack: bring it up, issue an Iou and transfer it with the
# host's `hw`, and check that all three participants end on the same state digest. Then
# bring up the network topology and check that each participant follows its domains. Then
# bring up the cnsa topology and check that each participant reports the algorithms it read
# from the genesis.
#   ./scripts/smoke.sh
#   HW_BIN=<path to hw>   use this binary instead of building one
#   SMOKE_POLLS, SMOKE_PAUSE   bound of every wait: tries, and seconds between them
# Exits non-zero on any failed step. The stack is always taken down (`down -v`) on the
# way out, whatever the exit status.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

# The bound of every wait below.
polls="${SMOKE_POLLS:-120}"
pause="${SMOKE_PAUSE:-1}"

# A project of its own beside the demo's, so a smoke run never meets a demo's containers.
base="hw-$(printf '%s' "$root" | sha256sum | cut -c1-12)"
project="${base}-smoke"
export HW_IMAGE="headwater:${base}"
# Empty means "let Docker pick a free port".
export HW_SEQ_PORT="" HW_PA_PORT="" HW_PB_PORT="" HW_PC_PORT=""

compose_file="deploy/compose.yaml"
env_file="deploy/scenarios/default.env"

compose() {
  docker compose -p "$project" -f "$compose_file" --env-file "$env_file" "$@"
}

# The network topology, under a project of its own.
network() {
  docker compose -p "${base}-smoke-net" -f deploy/compose.network.yaml --env-file "$env_file" "$@"
}

# The cnsa topology, under a project of its own.
cnsa() {
  docker compose -p "${base}-smoke-cnsa" -f deploy/compose.cnsa.yaml --env-file "$env_file" "$@"
}

started=0
network_started=0
cnsa_started=0
cleanup() {
  local status=$?
  if [ "$started" -eq 1 ]; then
    compose down -v >&2 || true
    started=0
  fi
  if [ "$network_started" -eq 1 ]; then
    network down -v >&2 || true
    network_started=0
  fi
  if [ "$cnsa_started" -eq 1 ]; then
    cnsa down -v >&2 || true
    cnsa_started=0
  fi
  exit "$status"
}
trap cleanup EXIT

fail() {
  echo "smoke: $*" >&2
  exit 1
}

hw="${HW_BIN:-}"
if [ -z "$hw" ]; then
  cargo build --locked -q -p hw-cli --bin hw >&2
  hw="${CARGO_TARGET_DIR:-$root/target}/debug/hw"
fi

echo "smoke: building the image ($HW_IMAGE)" >&2
compose build >&2 || fail "the image did not build"
started=1
compose up -d --wait >&2 || fail "the stack did not become healthy"

# The host port Docker chose for a service's container port.
host_port() {
  local line
  line="$(compose port "$1" "$2")" || fail "no published port for $1"
  [ -n "$line" ] || fail "no published port for $1"
  printf '%s' "${line##*:}"
}
seq_url="http://127.0.0.1:$(host_port sequencer 7000)"
a_url="http://127.0.0.1:$(host_port participant-a 7100)"
b_url="http://127.0.0.1:$(host_port participant-b 7100)"
c_url="http://127.0.0.1:$(host_port participant-c 7100)"
echo "smoke: sequencer $seq_url, participants $a_url $b_url $c_url" >&2

# retry <what> <command...>: run until it succeeds, print what it printed.
retry() {
  local what="$1" i out
  shift
  for ((i = 0; i < polls; i++)); do
    if out="$("$@" 2>/dev/null)"; then
      printf '%s\n' "$out"
      return 0
    fi
    sleep "$pause"
  done
  fail "$what did not succeed in $polls tries"
}

is_hex() { [[ "$1" =~ ^[0-9a-f]+$ ]] && [ "${#1}" -eq "$2" ]; }

# create_party <url> <label>: print the new party's id.
create_party() {
  local out id
  out="$("$hw" party create --participant "$1" --label "$2")" || fail "party $2 was not created"
  id="${out#party_id=}"
  is_hex "$id" 64 || fail "party $2 has an unreadable id: $out"
  printf '%s' "$id"
}

# wait_accepted <url> <submission id> <what>: poll until the participant has the outcome.
wait_accepted() {
  local i line
  for ((i = 0; i < polls; i++)); do
    line="$("$hw" submission --participant "$1" "$2")" || fail "$3: hw submission failed"
    case "$line" in
      pending*) ;;
      Accepted\ *) return 0 ;;
      *) fail "$3 was not accepted: $line" ;;
    esac
    sleep "$pause"
  done
  fail "$3 was not sequenced in $polls polls"
}

# submit <what> <url> <hw iou args...>: send without waiting, retrying while no lane is
# open yet; print the submission id.
submit() {
  local what="$1" url="$2" out sid
  shift 2
  out="$(retry "$what" "$hw" iou "$@" --participant "$url" --no-wait)"
  sid="${out#submission=}"
  is_hex "$sid" 32 || fail "$what printed no submission id: $out"
  printf '%s' "$sid"
}

id_a="$(create_party "$a_url" A)"
id_b="$(create_party "$b_url" B)"
id_c="$(create_party "$c_url" C)"
"$hw" lane create --participant "$a_url" --party "$id_a" >/dev/null || fail "no lanes for A"
"$hw" lane create --participant "$b_url" --party "$id_b" >/dev/null || fail "no lanes for B"

# Submitting is refused until the party's lane has been sequenced, so the retry is the
# wait for an open lane.
sid="$(submit "the issue" "$a_url" issue --issuer "$id_a" --owner "$id_b" --amount 100)"
wait_accepted "$a_url" "$sid" "the issue"
echo "smoke: A issued an Iou to B (submission $sid)" >&2

contract=""
for ((i = 0; i < polls; i++)); do
  lines="$("$hw" contracts --participant "$b_url" --template Iou --party "$id_b")" || fail "hw contracts failed"
  first="${lines%%$'\n'*}"
  if [ -n "$first" ]; then
    contract="${first#id=}"
    contract="${contract%% *}"
    break
  fi
  sleep "$pause"
done
is_hex "$contract" 64 || fail "B never saw the Iou"

sid="$(submit "the transfer" "$b_url" transfer --owner "$id_b" --contract "$contract" --to "$id_c")"
wait_accepted "$b_url" "$sid" "the transfer"
echo "smoke: B transferred it to C (submission $sid)" >&2

# Every participant reports the sequencer's height, and then their digests are compared.
field() { # field <name> <line>
  local w
  for w in $2; do
    case "$w" in "$1="*) printf '%s' "${w#"$1="}" ;; esac
  done
}
digest_a="" digest_b="" digest_c=""
settled=0
for ((i = 0; i < polls; i++)); do
  seq_h="$(field height "$("$hw" status --sequencer "$seq_url")")"
  line_a="$("$hw" status --participant "$a_url")"
  line_b="$("$hw" status --participant "$b_url")"
  line_c="$("$hw" status --participant "$c_url")"
  if [ -n "$seq_h" ] && [ "$(field height "$line_a")" = "$seq_h" ] \
    && [ "$(field height "$line_b")" = "$seq_h" ] \
    && [ "$(field height "$line_c")" = "$seq_h" ]; then
    digest_a="$(field state_digest "$line_a")"
    digest_b="$(field state_digest "$line_b")"
    digest_c="$(field state_digest "$line_c")"
    settled=1
    break
  fi
  sleep "$pause"
done
[ "$settled" -eq 1 ] || fail "the participants did not reach the sequencer's height in $polls polls"

[ -n "$digest_a" ] && [ -n "$digest_b" ] && [ -n "$digest_c" ] \
  || fail "a participant reported an empty state digest (a=$digest_a b=$digest_b c=$digest_c)"
[ "$digest_a" = "$digest_b" ] && [ "$digest_b" = "$digest_c" ] \
  || fail "the state digests differ (a=$digest_a b=$digest_b c=$digest_c)"

c_iou="$("$hw" contracts --participant "$c_url" --template Iou --party "$id_c")" || fail "hw contracts failed"
[ -n "$c_iou" ] || fail "C's Iou is not listed"

echo "smoke: height $seq_h, three equal digests $digest_a"

compose down -v >&2 || fail "the stack did not come down"
started=0
network_started=1
network up -d --wait >&2 || fail "the network did not become healthy"

# follows <participant letter> <labels>: it lists exactly these domains.
follows() {
  local line url labels="" i out
  line="$(network port "participant-$1" 7100)" || fail "no published port for participant-$1"
  [ -n "$line" ] || fail "no published port for participant-$1"
  url="http://127.0.0.1:${line##*:}"
  for ((i = 0; i < polls; i++)); do
    if out="$("$hw" domains --participant "$url" 2>/dev/null)"; then
      labels=""
      while IFS= read -r line; do
        case "$line" in
          label=*)
            line="${line#label=}"
            labels="${labels:+$labels,}${line%% *}"
            ;;
        esac
      done <<<"$out"
      [ "$labels" = "$2" ] && return 0
    fi
    sleep "$pause"
  done
  fail "participant-$1 follows '$labels', not '$2'"
}
follows a coop,main
follows b bank,main
follows c main
echo "smoke: the network participants follow coop,main, bank,main and main"

network down -v >&2 || fail "the network did not come down"
network_started=0
cnsa_started=1
cnsa up -d --wait >&2 || fail "the cnsa stack did not become healthy"

# The algorithms the cnsa profile names (PROTO 3), as `hw status` prints them.
cnsa_facts=(
  "genesis_version=2"
  "root_algs=ml-dsa-87"
  "chain_algs=p384"
  "static_algs=ml-dsa-87"
  "ordering_alg=ordering-ml-dsa-87"
  "governance_alg=governance-ml-dsa-87"
  "seal_alg=p384+ml-kem-1024"
)

# reports_cnsa <participant letter>: its status carries every one of the facts.
reports_cnsa() {
  local line url out i fact missing=""
  line="$(cnsa port "participant-$1" 7100)" || fail "no published port for participant-$1"
  [ -n "$line" ] || fail "no published port for participant-$1"
  url="http://127.0.0.1:${line##*:}"
  for ((i = 0; i < polls; i++)); do
    if out="$("$hw" status --participant "$url" 2>/dev/null)"; then
      missing=""
      for fact in "${cnsa_facts[@]}"; do
        grep -qxF -- "$fact" <<<"$out" || missing="${missing:+$missing, }$fact"
      done
      [ -z "$missing" ] && return 0
    fi
    sleep "$pause"
  done
  fail "participant-$1 does not report: $missing"
}
reports_cnsa a
reports_cnsa b
reports_cnsa c
echo "smoke: the cnsa participants report version 2 and the cnsa algorithms"
echo "smoke: ok"
