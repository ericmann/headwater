#!/usr/bin/env bash
# A stand-in `hw` for the smoke.sh and recovery.sh tests: logs its arguments and answers
# as told by environment variables. Participants are told apart by the port of their URL
# (7101 a, 7102 b, 7103 c, 7000 the sequencer), as the fake `docker` publishes them.
#   FAKE_HW_LOG            file every call is appended to
#   FAKE_HW_HEIGHT         the sequencer's height, and the participants' by default (5)
#   FAKE_HW_HEIGHT_A/B/C   one participant's height
#   FAKE_HW_DIGEST_A/B/C   one participant's state digest (default: 64 hex "d")
#   FAKE_HW_NO_IOU_C       when set, C has no contracts
#   FAKE_HW_ISSUE_STATUS   exit status of `iou ... --no-wait` (default 0)
#   FAKE_HW_OUTCOME        what `hw submission` prints first (default Accepted)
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
args=("$@")
for i in "${!args[@]}"; do
  case "${args[$i]}" in
    --participant | --sequencer) url="${args[$((i + 1))]}" ;;
  esac
done
who="$(whose "$url")"
hex() { printf "%0${2}d" 0 | tr 0 "$1"; }

case "${1:-}" in
  party)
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
    echo "submission=$(hex 5 32)"
    ;;
  submission)
    echo "${FAKE_HW_OUTCOME:-Accepted} record_time=1 height=2 submission=$(hex 5 32)"
    ;;
  contracts)
    if [ "$who" = C ] && [ -n "${FAKE_HW_NO_IOU_C:-}" ]; then
      exit 0
    fi
    echo "id=$(hex 7 64) template=Iou args=00"
    ;;
  status)
    h="${FAKE_HW_HEIGHT:-5}"
    case "$who" in
      S) echo "height=$h" ;;
      *)
        hv="FAKE_HW_HEIGHT_$who"
        dv="FAKE_HW_DIGEST_$who"
        echo "height=${!hv:-$h} state_digest=${!dv-$(hex d 64)}"
        ;;
    esac
    ;;
esac
exit 0
