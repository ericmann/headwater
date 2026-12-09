#!/usr/bin/env bash
# A stand-in `hw` for the smoke.sh and recovery.sh tests: logs its arguments and answers
# as told by environment variables. Participants are told apart by the port of their URL
# (7101 a, 7102 b, 7103 c, 7000 the sequencer), as the fake `docker` publishes them.
#   FAKE_HW_LOG              file every call is appended to
#   FAKE_STATE               a directory the fake `docker` also writes markers into:
#                            `b-started` and `sequencer-restarted`
#   FAKE_HW_HEIGHT           the sequencer's height, and the participants' by default (5)
#   FAKE_HW_HEIGHT_A/B/C     one participant's height
#   FAKE_HW_DIGEST_A/B/C     one participant's state digest (default: 64 hex "d")
#   FAKE_HW_NO_IOU_C         when set, C has no contracts (a smoke.sh check)
#   FAKE_HW_DOMAINS_A/B/C    the labels `hw domains` lists for a participant
#   FAKE_HW_ALGS             `cnsa` (default) or anything else: the algorithm facts
#                            `hw status` prints after the height line
#   FAKE_HW_REASSIGN_STATUS  exit status of `hw reassign` (default 3: in transit)
#   FAKE_HW_STILL_ON_COOP    when set, `coop` still lists a contract that was moved
#   FAKE_HW_DECIDED_TWICE    when set, `main` shows the assign accepted twice
#   FAKE_HW_ISSUE_STATUS     exit status of `iou ... --no-wait` (default 0)
#   FAKE_HW_OUTCOME          what `hw submission` prints first (default Accepted)
#   FAKE_HW_BATCH_HEIGHTS    the heights `hw batches` lists (default 1 to the height)
#   FAKE_HW_BATCH_DIGEST     the digest of every listed batch (default 64 hex "d")
#   FAKE_HW_FLAT_TIMES       when set, every batch has the same last_time
#   FAKE_HW_B_BAD_SAMPLE     when set, the first `hw status` of b after it started shows
#                            a digest that is not the header's
#   FAKE_HW_VANISH           the number of the submission that is pending again once the
#                            sequencer has restarted
#   FAKE_HW_IOU_DELTA        added to the number of Ious `hw contracts` lists (default 0)
#   FAKE_HW_RESIGN           the number of the submission that is refused and re-signed as
#                            the next one
# Submission ids are the number of the `iou` call that made them, as 32 hex digits.
echo "hw $*" >> "${FAKE_HW_LOG:?}"

whose() {
  case "$1" in
    *:7101*) echo A ;;
    *:7102*) echo B ;;
    *:7103*) echo C ;;
    *) echo S ;;
  esac
}

url=""
domain=""
has_party=0
args=("$@")
for i in "${!args[@]}"; do
  case "${args[$i]}" in
    --participant | --sequencer) url="${args[$((i + 1))]}" ;;
    --domain) domain="${args[$((i + 1))]}" ;;
    --party) has_party=1 ;;
  esac
done
who="$(whose "$url")"
hex() { printf "%0${2}d" 0 | tr 0 "$1"; }
state="${FAKE_STATE:-}"
height="${FAKE_HW_HEIGHT:-5}"
issued() { grep -c '^hw iou ' "$FAKE_HW_LOG" || true; }
# The number a 32-digit submission id stands for (0 for the smoke.sh ids).
number_of() {
  case "$1" in
    [0-9a-f]*) printf '%d' "0x${1: -8}" 2>/dev/null || echo 0 ;;
    *) echo 0 ;;
  esac
}

case "${1:-}" in
  reassign)
    echo "in transit reassignment=$(hex 9 64): pending"
    exit "${FAKE_HW_REASSIGN_STATUS:-3}"
    ;;
  reassignments)
    echo "inbound reassignment=$(hex 9 64) decision=Assigned"
    [ -n "${FAKE_HW_DECIDED_TWICE:-}" ] && echo "inbound reassignment=$(hex 9 64) decision=Assigned"
    echo "journal local_id=1 reassignment=$(hex 9 64) contract=$(hex 7 64) from=coop to=main state=Assigned code=- states=Started,Unassigned,Assigned"
    ;;
  register)
    echo "party_id=$(hex a 64) submission=$(hex 1 32)"
    ;;
  domains)
    case "$who" in
      A) labels="coop main" ;;
      B) labels="bank main" ;;
      *) labels="main" ;;
    esac
    lv="FAKE_HW_DOMAINS_$who"
    for label in ${!lv-$labels}; do
      echo "label=$label domain_id=$(hex 1 64) height=0 state_digest=$(hex d 64)"
    done
    ;;
  party)
    if [ "${2:-}" = "registration" ]; then
      echo "wrote 1 bytes"
      exit 0
    fi
    label=""
    for i in "${!args[@]}"; do
      [ "${args[$i]}" = "--label" ] && label="${args[$((i + 1))]}"
    done
    case "$label" in
      A) echo "party_id=$(hex a 64)" ;;
      B) echo "party_id=$(hex b 64)" ;;
      *) echo "party_id=$(hex c 64)" ;;
    esac
    ;;
  lane)
    echo "lane=$(hex 1 64)"
    ;;
  iou)
    if [ "${FAKE_HW_ISSUE_STATUS:-0}" -ne 0 ]; then
      echo "no lane is available" >&2
      exit "$FAKE_HW_ISSUE_STATUS"
    fi
    printf 'submission=%032x\n' "$(issued)"
    ;;
  submission)
    sid="${args[$((${#args[@]} - 1))]}"
    n="$(number_of "$sid")"
    h=$((2 + n))
    if [ -n "${FAKE_HW_VANISH:-}" ] && [ "$n" = "$FAKE_HW_VANISH" ] \
      && [ -n "$state" ] && [ -e "$state/sequencer-restarted" ]; then
      echo "pending"
    elif [ -n "${FAKE_HW_RESIGN:-}" ] && [ "$n" = "$FAKE_HW_RESIGN" ]; then
      printf 'E_COMMITMENT_MISMATCH record_time=%d height=%d submission=%s resubmitted_as=%032x\n' \
        "$n" "$h" "$sid" "$((n + 1000))"
    elif [ "$n" -ge 1000 ] && [ -n "${FAKE_HW_RESIGN:-}" ]; then
      printf 'Accepted record_time=%d height=%d submission=%s\n' "$n" "$h" "$sid"
    else
      printf '%s record_time=%d height=%d submission=%s\n' "${FAKE_HW_OUTCOME:-Accepted}" "$n" "$h" "$sid"
    fi
    ;;
  contracts)
    if [ -n "$domain" ]; then
      if [ "$domain" = main ] || { [ "$domain" = coop ] && { [ "$has_party" -eq 1 ] || [ -n "${FAKE_HW_STILL_ON_COOP:-}" ]; }; }; then
        echo "id=$(hex 7 64) template=Iou args=00"
      fi
    elif [ "$has_party" -eq 1 ]; then
      if [ "$who" = C ] && [ -n "${FAKE_HW_NO_IOU_C:-}" ]; then
        exit 0
      fi
      echo "id=$(hex 7 64) template=Iou args=00"
    else
      count=$(($(issued) + ${FAKE_HW_IOU_DELTA:-0}))
      for ((k = 1; k <= count; k++)); do
        printf 'id=%064x template=Iou args=00\n' "$k"
      done
    fi
    ;;
  batches)
    heights="${FAKE_HW_BATCH_HEIGHTS:-$(seq -s ' ' 1 "$height")}"
    for h in $heights; do
      t=$((1000 + 10 * h))
      [ -n "${FAKE_HW_FLAT_TIMES:-}" ] && t=1000
      echo "height=$h count=1 first_time=$((t - 5)) last_time=$t state_digest=${FAKE_HW_BATCH_DIGEST:-$(hex d 64)}"
    done
    ;;
  status)
    case "$who" in
      S) echo "height=$height" ;;
      *)
        hv="FAKE_HW_HEIGHT_$who"
        dv="FAKE_HW_DIGEST_$who"
        digest="${!dv-$(hex d 64)}"
        if [ "$who" = B ] && [ -n "${FAKE_HW_B_BAD_SAMPLE:-}" ] && [ -n "$state" ] \
          && [ -e "$state/b-started" ] && [ ! -e "$state/b-bad-done" ]; then
          : > "$state/b-bad-done"
          digest="$(hex e 64)"
        fi
        echo "height=${!hv:-$height} state_digest=$digest"
        # The facts a domain's genesis adds (cnsa unless told otherwise).
        if [ "${FAKE_HW_ALGS:-cnsa}" = cnsa ]; then
          printf '%s\n' genesis_version=2 root_algs=ml-dsa-87 chain_algs=p384 \
            static_algs=ml-dsa-87 ordering_alg=ordering-ml-dsa-87 \
            governance_alg=governance-ml-dsa-87 'seal_alg=p384+ml-kem-1024' \
            quantum_day_effective=false
        else
          printf '%s\n' genesis_version=1 root_algs=slh-dsa-sha2-128s,ml-dsa-65 \
            chain_algs=p256,ed25519 static_algs=ml-dsa-44 ordering_alg=ordering-ml-dsa-65 \
            governance_alg=governance-ml-dsa-65 'seal_alg=x25519+ml-kem-768' \
            quantum_day_effective=false
        fi
        ;;
    esac
    ;;
esac
exit 0
