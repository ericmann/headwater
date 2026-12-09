#!/usr/bin/env bash
# Render the standalone figures for print (SPEC 6.10):
#   ./scripts/figures.sh [<file.mmd>...]
# Without files it takes every docs/figures/*.mmd. Each source becomes out/figures/<name>.pdf
# (vector) and out/figures/<name>.png (white background, at least 2000 pixels wide), rendered
# with the mermaid-cli image that check-docs.sh pins by digest. Exits non-zero if it finds no
# source, if a source yields no output, if an output is smaller than one kilobyte and if a
# PNG is narrower than that. Needs Docker, and the network the first time.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

# The print requirements of SPEC 6.10.
MIN_BYTES=1024
MIN_PNG_WIDTH=2000

# One pin for both scripts.
image="$(sed -n 's/^MERMAID_IMAGE="\(.*\)"$/\1/p' scripts/check-docs.sh)"
if [ -z "$image" ]; then
  echo "figures: scripts/check-docs.sh pins no MERMAID_IMAGE" >&2
  exit 1
fi

out="out/figures"
files=("$@")
if [ "${#files[@]}" -eq 0 ]; then
  for f in docs/figures/*.mmd; do
    [ -f "$f" ] && files+=("$f")
  done
  if [ "${#files[@]}" -eq 0 ]; then
    echo "figures: no figure source found in docs/figures" >&2
    exit 1
  fi
  # A full run leaves nothing of a figure that no longer exists.
  rm -f "${out:?}"/*.pdf "${out:?}"/*.png
fi
for f in "${files[@]}"; do
  if [ ! -f "$f" ]; then
    echo "figures: $f does not exist" >&2
    exit 1
  fi
done

mkdir -p "$out"
work="$(mktemp -d)"
trap 'rm -rf "${work:?}"' EXIT
# The container writes its output here as another user.
chmod 777 "$work"

render() {
  docker run --rm --user "$(id -u):$(id -g)" -v "$work":/data "$image" \
    -b white -q "$@"
}

# The width field of a PNG header: four big-endian bytes at offset 16.
png_width() {
  local b
  read -r -a b < <(od -An -j16 -N4 -tu1 "$1")
  echo $(((b[0] << 24) | (b[1] << 16) | (b[2] << 8) | b[3]))
}

# Render one source into $work, and say what is wrong with the result.
figure() {
  local source="$1" name="$2" kind width size
  cp "$source" "$work/$name.mmd"
  chmod a+r "$work/$name.mmd"
  if ! render -i "/data/$name.mmd" -o "/data/$name.pdf" --pdfFit; then
    echo "figures: FAIL: $source does not render to PDF" >&2
    return 1
  fi
  if ! render -i "/data/$name.mmd" -o "/data/$name.png"; then
    echo "figures: FAIL: $source does not render to PNG" >&2
    return 1
  fi
  # A diagram has its own width: render again, scaled up, if that is too narrow.
  if [ -s "$work/$name.png" ]; then
    width="$(png_width "$work/$name.png")"
    if [ "$width" -gt 0 ] && [ "$width" -lt "$MIN_PNG_WIDTH" ]; then
      if ! render -i "/data/$name.mmd" -o "/data/$name.png" \
        -s $(((MIN_PNG_WIDTH + width - 1) / width)); then
        echo "figures: FAIL: $source does not render to PNG" >&2
        return 1
      fi
    fi
  fi
  for kind in pdf png; do
    if [ ! -f "$work/$name.$kind" ]; then
      echo "figures: FAIL: $source yields no $name.$kind" >&2
      return 1
    fi
    size="$(($(wc -c <"$work/$name.$kind")))"
    if [ "$size" -lt "$MIN_BYTES" ]; then
      echo "figures: FAIL: $name.$kind is $size bytes, under $MIN_BYTES" >&2
      return 1
    fi
  done
  width="$(png_width "$work/$name.png")"
  if [ "$width" -lt "$MIN_PNG_WIDTH" ]; then
    echo "figures: FAIL: $name.png is $width pixels wide, under $MIN_PNG_WIDTH" >&2
    return 1
  fi
  cp "$work/$name.pdf" "$work/$name.png" "$out/"
  echo "figures: ok: $source ($width pixels wide)"
}

failed=0
for f in "${files[@]}"; do
  name="$(basename "$f" .mmd)"
  rm -f "${out:?}/${name:?}.pdf" "${out:?}/${name:?}.png"
  figure "$f" "$name" || failed=$((failed + 1))
done

echo "figures: ${#files[@]} source(s), $failed failed" >&2
if [ "$failed" -gt 0 ]; then
  exit 1
fi
