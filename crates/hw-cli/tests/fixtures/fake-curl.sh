#!/usr/bin/env bash
# A stand-in `curl` for the check-vectors tests: copies a local file instead of
# fetching. Only the form `curl -fsSL -o <file> <url>` is understood.
#   FAKE_CURL_LOG   file every call is appended to
#   FAKE_CURL_DIR   directory holding the "upstream" files, by the last URL segment
echo "curl $*" >> "${FAKE_CURL_LOG:?}"
out=""
url=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    -o)
      out="$2"
      shift
      ;;
    -*) ;;
    *) url="$1" ;;
  esac
  shift
done
case "$url" in
  https://example.invalid/*) ;;
  *)
    echo "fake curl: refusing $url" >&2
    exit 6
    ;;
esac
src="${FAKE_CURL_DIR:?}/$(basename "$url")"
if [ ! -f "$src" ]; then
  echo "fake curl: no such upstream file $src" >&2
  exit 22
fi
cp "$src" "$out"
