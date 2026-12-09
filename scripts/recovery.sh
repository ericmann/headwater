#!/usr/bin/env bash
# Recovery over compose: restart participant b, then the sequencer, in the middle of a
# workload of Iou self-issues, and check that nothing was lost or doubled. Then, on the
# network topology, finish a reassignment across a restart: of the participant that started
# it (the pause of scenario S17), and of the target's sequencer.
#   ./scripts/recovery.sh
#   HW_BIN=<path to hw>           use this binary instead of building one
#   RECOVERY_BLOCK                commands per participant in each block (default 3)
#   RECOVERY_POLLS, RECOVERY_PAUSE   bound of every wait: tries, and seconds between them
#   RECOVERY_BATCH_INTERVAL_MS    batch.interval_ms of the stack (default 1000)
# Exits non-zero on any failed step. The stack is always taken down (`down -v`) on the way
# out, whatever the exit status.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

# Block size and the bound of every wait.
block="${RECOVERY_BLOCK:-3}"
polls="${RECOVERY_POLLS:-120}"
pause="${RECOVERY_PAUSE:-1}"
# While commands are unresolved after the sequencer came back, one more command is sent
# after this many polls, so that record time moves and a participant can see a lost command
# go stale (the sequencer orders nothing while its queue is empty).
nudge_every="${RECOVERY_NUDGE_EVERY:-5}"
# A batch interval long enough that commands sent just before the sequencer stops are still
# in its queue, which is not persisted: they must come back through the holder rule.
# SPEC 5: the key is varied only through its environment variable.
export HW_BATCH_INTERVAL_MS="${RECOVERY_BATCH_INTERVAL_MS:-1000}"

base="hw-$(printf '%s' "$root" | sha256sum | cut -c1-12)"
project="${base}-recovery"
export HW_IMAGE="headwater:${base}"
# Empty means "let Docker pick a free port".
export HW_SEQ_PORT="" HW_PA_PORT="" HW_PB_PORT="" HW_PC_PORT=""

compose_file="deploy/compose.yaml"
env_file="deploy/scenarios/default.env"

compose() {
  docker compose -p "$project" -f "$compose_file" --env-file "$env_file" "$@"
}

# The network topology: the project of the case in hand, with its extra env files.
network_project=""
network_env=()
network() {
  docker compose -p "$network_project" -f deploy/compose.network.yaml \
    --env-file "$env_file" ${network_env[@]+"${network_env[@]}"} "$@"
}

# The cnsa topology: the project of its case, empty until it is up.
cnsa_project=""
cnsa() {
  docker compose -p "$cnsa_project" -f deploy/compose.cnsa.yaml --env-file "$env_file" "$@"
}

started=0
cleanup() {
  local status=$?
  if [ "$started" -eq 1 ]; then
    compose down -v >&2 || true
    started=0
  fi
  if [ -n "$network_project" ]; then
    network down -v >&2 || true
    network_project=""
  fi
  if [ -n "$cnsa_project" ]; then
    cnsa down -v >&2 || true
    cnsa_project=""
  fi
  rm -rf "${scratch:-}"
  exit "$status"
}
trap cleanup EXIT

fail() {
  echo "recovery: $*" >&2
  exit 1
}

hw="${HW_BIN:-}"
if [ -z "$hw" ]; then
  cargo build --locked -q -p hw-cli --bin hw >&2
  hw="${CARGO_TARGET_DIR:-$root/target}/debug/hw"
fi

echo "recovery: building the image ($HW_IMAGE)" >&2
compose build >&2 || fail "the image did not build"
started=1
compose up -d --wait >&2 || fail "the stack did not become healthy"

# The host port Docker chose for a service's container port. A restarted container may be
# given another, so it is read again after every start.
host_port() {
  local line
  line="$(compose port "$1" "$2")" || fail "no published port for $1"
  [ -n "$line" ] || fail "no published port for $1"
  printf '%s' "${line##*:}"
}
url_of() { printf 'http://127.0.0.1:%s' "$(host_port "$1" "$2")"; }
seq_url="$(url_of sequencer 7000)"
a_url="$(url_of participant-a 7100)"
b_url="$(url_of participant-b 7100)"
c_url="$(url_of participant-c 7100)"
echo "recovery: sequencer $seq_url, participants $a_url $b_url $c_url" >&2

is_hex() { [[ "$1" =~ ^[0-9a-f]+$ ]] && [ "${#1}" -eq "$2" ]; }

field() { # field <name> <line>
  local w
  for w in $2; do
    case "$w" in "$1="*) printf '%s' "${w#"$1="}" ;; esac
  done
}

create_party() { # create_party <url> <label>
  local out id
  out="$("$hw" party create --participant "$1" --label "$2")" || fail "party $2 was not created"
  id="${out#party_id=}"
  is_hex "$id" 64 || fail "party $2 has an unreadable id: $out"
  printf '%s' "$id"
}

# Every command the workload sends, and every submission accepted so far with its height.
sent=0
accepted_log=()

# send <url> <party id>: one self-issue without waiting, retried while no lane is open.
# Prints the submission id and counts the command.
send() {
  local url="$1" party="$2" i out sid
  for ((i = 0; i < polls; i++)); do
    if out="$("$hw" iou issue --participant "$url" --issuer "$party" --owner "$party" --amount 1 --no-wait 2>/dev/null)"; then
      sid="${out#submission=}"
      is_hex "$sid" 32 || fail "an issue printed no submission id: $out"
      printf '%s' "$sid"
      return 0
    fi
    sleep "$pause"
  done
  fail "no lane opened for a command through $url in $polls tries"
}

# wait_accepted <url> <sid> <what>: poll until accepted; print the height.
wait_accepted() {
  local i line
  for ((i = 0; i < polls; i++)); do
    line="$("$hw" submission --participant "$1" "$2" 2>/dev/null)" || line="pending"
    case "$line" in
      pending*) ;;
      Accepted\ *)
        printf '%s' "$(field height "$line")"
        return 0
        ;;
      *) fail "$3 was not accepted: $line" ;;
    esac
    sleep "$pause"
  done
  fail "$3 was not sequenced in $polls polls"
}

# issue_block <url> <party id> <what>: send a block and wait for every command; record them.
issue_block() {
  local url="$1" party="$2" what="$3" n sid height
  for ((n = 0; n < block; n++)); do
    sid="$(send "$url" "$party")"
    sent=$((sent + 1))
    height="$(wait_accepted "$url" "$sid" "$what")"
    accepted_log+=("$sid $height")
  done
}

# send_block <url> <party id>: send a block without waiting; append "<url> <sid>" to pending.
pending=()
send_block() {
  local url="$1" party="$2" n sid
  for ((n = 0; n < block; n++)); do
    sid="$(send "$url" "$party")"
    sent=$((sent + 1))
    pending+=("$url $sid")
  done
}

sequencer_height() {
  field height "$("$hw" status --sequencer "$seq_url")"
}

id_a="$(create_party "$a_url" A)"
id_b="$(create_party "$b_url" B)"
id_c="$(create_party "$c_url" C)"
for pair in "$a_url $id_a" "$b_url $id_b" "$c_url $id_c"; do
  # shellcheck disable=SC2086
  set -- $pair
  "$hw" lane create --participant "$1" --party "$2" >/dev/null || fail "no lanes for $2"
done

echo "recovery: step 1, a first block through a, b and c" >&2
issue_block "$a_url" "$id_a" "a first command of A"
issue_block "$b_url" "$id_b" "a first command of B"
issue_block "$c_url" "$id_c" "a first command of C"

echo "recovery: step 2, participant b restarts" >&2
compose stop participant-b >&2 || fail "participant b did not stop"
issue_block "$a_url" "$id_a" "a command of A while b is down"
issue_block "$c_url" "$id_c" "a command of C while b is down"
compose start participant-b >&2 || fail "participant b did not start"
b_url="$(url_of participant-b 7100)"
samples=()
caught_up=0
for ((i = 0; i < polls; i++)); do
  if line="$("$hw" status --participant "$b_url" 2>/dev/null)"; then
    samples+=("$(field height "$line") $(field state_digest "$line")")
    if [ "$(field height "$line")" = "$(sequencer_height)" ]; then
      caught_up=1
      break
    fi
  fi
  sleep "$pause"
done
[ "$caught_up" -eq 1 ] || fail "participant b did not reach the sequencer's height in $polls polls"
# It has superseded its Chain lanes; a block through it needs the new ones.
issue_block "$b_url" "$id_b" "a command of B after its restart"

echo "recovery: step 3, the sequencer restarts with commands in flight" >&2
send_block "$a_url" "$id_a"
send_block "$c_url" "$id_c"
compose stop sequencer >&2 || fail "the sequencer did not stop"
compose start sequencer >&2 || fail "the sequencer did not start"
seq_url="$(url_of sequencer 7000)"
for ((i = 0; i < polls; i++)); do
  "$hw" status --sequencer "$seq_url" >/dev/null 2>&1 && break
  sleep "$pause"
done

echo "recovery: step 4, every command of step 3 resolves" >&2
# resolve <url> <sid>: accepted itself, or sent again and that one accepted.
resolve() {
  local url="$1" sid="$2" i line nudge
  for ((i = 0; i < polls; i++)); do
    line="$("$hw" submission --participant "$url" "$sid" 2>/dev/null)" || line="pending"
    case "$line" in
      Accepted\ *)
        accepted_log+=("$sid $(field height "$line")")
        return 0
        ;;
    esac
    case "$line" in
      *resubmitted_as=*) sid="${line##*resubmitted_as=}" ;;
      *)
        # Still pending, or refused and not yet signed again: give the participant time, and
        # keep record time moving so that it can see a lost command go stale.
        if [ "$nudge_every" -gt 0 ] && [ $((i % nudge_every)) -eq $((nudge_every - 1)) ]; then
          nudge="$(send "$a_url" "$id_a")"
          sent=$((sent + 1))
          accepted_log+=("$nudge $(wait_accepted "$a_url" "$nudge" "a nudge")")
        fi
        sleep "$pause"
        ;;
    esac
  done
  fail "a command of step 3 did not resolve in $polls polls (last: $line)"
}
for entry in "${pending[@]}"; do
  # shellcheck disable=SC2086
  set -- $entry
  resolve "$1" "$2"
done

echo "recovery: checking" >&2
# Every participant reports the sequencer's height, and their digests are compared.
digest_a="" digest_b="" digest_c=""
settled=0
for ((i = 0; i < polls; i++)); do
  seq_h="$(sequencer_height)"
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

# The log: heights 1 to n without a gap or a repeat, record time increasing, and the digest
# of each height is what every sample taken on b showed.
declare -A header_digest=()
expected=1
last_time=""
while IFS= read -r line; do
  [ -n "$line" ] || continue
  h="$(field height "$line")"
  t="$(field last_time "$line")"
  [ "$h" = "$expected" ] || fail "the batch log has height $h where $expected was expected"
  if [ -n "$last_time" ] && [ "$t" -le "$last_time" ]; then
    fail "last_time does not increase at height $h ($t after $last_time)"
  fi
  header_digest[$h]="$(field state_digest "$line")"
  last_time="$t"
  expected=$((expected + 1))
done < <("$hw" batches --sequencer "$seq_url")
[ "$expected" -gt 1 ] || fail "the sequencer lists no batch"
[ "$((expected - 1))" = "$seq_h" ] || fail "the batch log ends at $((expected - 1)), not at the sequencer's height $seq_h"

for sample in "${samples[@]}"; do
  # shellcheck disable=SC2086
  set -- $sample
  [ "${header_digest[$1]:-}" = "$2" ] \
    || fail "b reported digest $2 at height $1; the header says ${header_digest[$1]:-nothing}"
done

# Everything accepted before it was recorded is still accepted, at the same height.
for entry in "${accepted_log[@]}"; do
  # shellcheck disable=SC2086
  set -- $entry
  line="$("$hw" submission --participant "$a_url" "$1")" || fail "hw submission failed for $1"
  case "$line" in
    Accepted\ *) ;;
    *) fail "submission $1 was accepted and is now: $line" ;;
  esac
  [ "$(field height "$line")" = "$2" ] \
    || fail "submission $1 was accepted at height $2 and is now at $(field height "$line")"
done

# Each command was accepted exactly once: as many active Ious as commands sent.
contracts="$("$hw" contracts --participant "$a_url" --template Iou)" || fail "hw contracts failed"
count=0
if [ -n "$contracts" ]; then
  count="$(printf '%s\n' "$contracts" | wc -l)"
fi
[ "$count" -eq "$sent" ] || fail "$count active Ious for $sent commands sent"

echo "recovery: height $seq_h, $sent commands, $count Ious, three equal digests $digest_a"
compose down -v >&2 || fail "the stack did not come down"
started=0

# ---- reassignment across restarts (SPEC 6.3) -------------------------------------------

scratch="$(mktemp -d)"
net_url() { # net_url <participant letter>
  local line
  line="$(network port "participant-$1" 7100 2>/dev/null)" || return 1
  [ -n "$line" ] || return 1
  printf 'http://127.0.0.1:%s' "${line##*:}"
}

# network_up <case>: a fresh stack, linked coop and main, with CU's Iou for M on coop.
network_up() {
  network_project="${base}-recovery-$1"
  network up -d --wait >&2 || fail "$1: the network did not become healthy"
  network run --rm -T --no-deps demo hw link --domain coop --peer main >&2 \
    || fail "$1: coop did not link main"
  network run --rm -T --no-deps demo hw link --domain main --peer coop >&2 \
    || fail "$1: main did not link coop"
  pa="$(net_url a)" || fail "$1: no published port for participant-a"
  local label id
  for label in CU M; do
    id="$("$hw" party create --participant "$pa" --domain coop --label "$label")" \
      || fail "$1: party $label was not created"
    id="${id#party_id=}"
    is_hex "$id" 64 || fail "$1: party $label has an unreadable id"
    "$hw" party registration --participant "$pa" --party "$id" --out "$scratch/$label" >&2 \
      || fail "$1: no registration for $label"
    "$hw" register --participant "$pa" --domain main --relay "$scratch/$label" >&2 \
      || fail "$1: $label was not relayed to main"
    if [ "$label" = CU ]; then cu="$id"; else m="$id"; fi
  done
  "$hw" lane create --participant "$pa" --domain coop --party "$cu" >/dev/null || fail "$1: no lane for CU"
  "$hw" lane create --participant "$pa" --domain coop --party "$m" >/dev/null || fail "$1: no lane for M"
  "$hw" lane create --participant "$pa" --domain main --party "$m" >/dev/null || fail "$1: no lane for M"
  local i out sid=""
  for ((i = 0; i < polls; i++)); do
    if out="$("$hw" iou issue --participant "$pa" --domain coop --issuer "$cu" --owner "$m" --amount 100 --no-wait 2>/dev/null)"; then
      sid="${out#submission=}"
      break
    fi
    sleep "$pause"
  done
  is_hex "$sid" 32 || fail "$1: the Iou was not issued"
  contract=""
  for ((i = 0; i < polls; i++)); do
    out="$("$hw" contracts --participant "$pa" --domain coop --template Iou --party "$m")" \
      || fail "$1: hw contracts failed"
    out="${out%%$'\n'*}"
    if [ -n "$out" ]; then
      contract="${out#id=}"
      contract="${contract%% *}"
      break
    fi
    sleep "$pause"
  done
  is_hex "$contract" 64 || fail "$1: M never saw the Iou"
}

# listed <url> <domain>: how many times the domain's store lists the contract.
listed() {
  local out
  out="$("$hw" contracts --participant "$1" --domain "$2" --template Iou)" || fail "hw contracts failed"
  printf '%s\n' "$out" | grep -c "^id=$contract " || true
}

# finished <case>: wait until the journal says Assigned, then the contract is on main only
# and main decided the reassignment exactly once.
finished() {
  local i seen="" rid pb
  for ((i = 0; i < polls; i++)); do
    # A restarted container may be given another port.
    if pa="$(net_url a)" && seen="$("$hw" reassignments --participant "$pa" --domain main 2>/dev/null)"; then
      case "$seen" in
        *"contract=$contract "*"state=Assigned "*) break ;;
      esac
    fi
    seen=""
    sleep "$pause"
  done
  [ -n "$seen" ] || fail "$1: the reassignment was not Assigned in $polls polls"
  rid="$(field reassignment "$(printf '%s\n' "$seen" | grep "^journal ")")"
  is_hex "$rid" 64 || fail "$1: the journal names no reassignment"
  local decided
  decided="$(printf '%s\n' "$seen" | grep -c "^inbound reassignment=$rid decision=Assigned$" || true)"
  [ "$decided" -eq 1 ] || fail "$1: main accepted the assign $decided times, not once"
  pb="$(net_url b)" || fail "$1: no published port for participant-b"
  local on_coop on_bank on_main
  on_coop="$(listed "$pa" coop)"
  on_bank="$(listed "$pb" bank)"
  on_main="$(listed "$pa" main)"
  [ "$on_coop" -eq 0 ] && [ "$on_bank" -eq 0 ] && [ "$on_main" -eq 1 ] \
    || fail "$1: the contract is listed $on_coop times on coop, $on_bank on bank, $on_main on main"
  echo "recovery: $1: assigned once, active on main only"
}

echo "recovery: step 5, the participant stops after its unassign and comes back" >&2
network_env=(--env-file deploy/scenarios/S17.env)
network_up pause
status=0
"$hw" reassign --participant "$pa" --contract "$contract" --from coop --to main --party "$m" >&2 || status=$?
# In transit (3), or the connection dropped as the process exited (1).
[ "$status" -eq 3 ] || [ "$status" -eq 1 ] || fail "pause: hw reassign exited $status"
finished pause
network down -v >&2 || fail "pause: the network did not come down"
network_project=""

echo "recovery: step 6, the target's sequencer is down between the unassign and the assign" >&2
network_env=()
network_up target-down
network stop sequencer-main >&2 || fail "target-down: sequencer-main did not stop"
status=0
"$hw" reassign --participant "$pa" --contract "$contract" --from coop --to main --party "$m" >&2 || status=$?
[ "$status" -eq 3 ] || fail "target-down: hw reassign exited $status, not 3"
network start sequencer-main >&2 || fail "target-down: sequencer-main did not start"
finished target-down
network down -v >&2 || fail "target-down: the network did not come down"
network_project=""

echo "recovery: step 7, a participant restarts on the cnsa domain" >&2
cnsa_project="${base}-recovery-cnsa"
cnsa up -d --wait >&2 || fail "cnsa: the stack did not become healthy"
cnsa_port() { # cnsa_port <service> <container port>
  local line
  line="$(cnsa port "$1" "$2")" || fail "cnsa: no published port for $1"
  [ -n "$line" ] || fail "cnsa: no published port for $1"
  printf 'http://127.0.0.1:%s' "${line##*:}"
}
seq_url="$(cnsa_port sequencer 7000)"
a_url="$(cnsa_port participant-a 7100)"
b_url="$(cnsa_port participant-b 7100)"
id_a="$(create_party "$a_url" A)"
id_b="$(create_party "$b_url" B)"
for pair in "$a_url $id_a" "$b_url $id_b"; do
  # shellcheck disable=SC2086
  set -- $pair
  "$hw" lane create --participant "$1" --party "$2" >/dev/null || fail "cnsa: no lanes for $2"
done
issue_block "$a_url" "$id_a" "a command of A on the cnsa domain"
issue_block "$b_url" "$id_b" "a command of B on the cnsa domain"
cnsa stop participant-b >&2 || fail "cnsa: participant b did not stop"
issue_block "$a_url" "$id_a" "a command of A while b is down on the cnsa domain"
cnsa start participant-b >&2 || fail "cnsa: participant b did not start"
b_url="$(cnsa_port participant-b 7100)"
# The restarted participant replays its log to the sequencer's height and the digest A has,
# and still reads the cnsa genesis.
caught_up=0
for ((i = 0; i < polls; i++)); do
  seq_h="$(sequencer_height)"
  if line_b="$("$hw" status --participant "$b_url" 2>/dev/null)" \
    && [ "$(field height "$line_b")" = "$seq_h" ]; then
    line_a="$("$hw" status --participant "$a_url")"
    [ "$(field height "$line_a")" = "$seq_h" ] && caught_up=1 && break
  fi
  sleep "$pause"
done
[ "$caught_up" -eq 1 ] || fail "cnsa: participant b did not reach the sequencer's height in $polls polls"
[ "$(field state_digest "$line_a")" = "$(field state_digest "$line_b")" ] \
  || fail "cnsa: the digests of a and b differ after the restart"
grep -qxF -- "genesis_version=2" <<<"$line_b" \
  || fail "cnsa: the restarted participant does not report a version-2 genesis"
echo "recovery: cnsa: the restarted participant replayed to the same digest"
cnsa down -v >&2 || fail "cnsa: the stack did not come down"
cnsa_project=""

echo "recovery: ok"
