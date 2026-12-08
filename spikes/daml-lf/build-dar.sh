#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail
# Compile daml/ to dar/<name>.dar with the pinned upstream Daml compiler, inside a
# container with no network. Writes the DAR, <name>.dar.sha256 and a transcript.
#
# DAML_SDK_CACHE: where the release tarball is kept (default: out/daml-sdk-cache at
# the repository root, which is git-ignored).

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"

version="3.4.11"
name="ledger-templates-0.1.0"
image="debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e"
case "$(uname -m)" in
  arm64 | aarch64)
    arch="aarch64"
    tarball_sha="3bd09d97003aa266b85d72fa1825dc3ea0fa814be8755a2d3c3356987909cc30"
    ;;
  x86_64 | amd64)
    arch="x86_64"
    tarball_sha="607562a3aca62501bb2595a628e548651672186087384f60cb9fae999ba1c62d"
    ;;
  *)
    echo "build-dar: no pinned compiler for $(uname -m)" >&2
    exit 1
    ;;
esac

if ! compgen -G "$here/daml/*.daml" >/dev/null; then
  echo "build-dar: no Daml sources under $here/daml" >&2
  exit 1
fi

cache="${DAML_SDK_CACHE:-$root/out/daml-sdk-cache}"
tarball="daml-sdk-$version-linux-$arch.tar.gz"
mkdir -p "$cache" "$here/dar"
if [ ! -f "$cache/$tarball" ]; then
  curl -fsSL -o "$cache/$tarball.part" \
    "https://github.com/digital-asset/daml/releases/download/v$version/$tarball"
  mv "$cache/$tarball.part" "$cache/$tarball"
fi
if command -v sha256sum >/dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi
got="$("${sum[@]}" "$cache/$tarball")"
if [ "${got%% *}" != "$tarball_sha" ]; then
  echo "build-dar: $tarball has SHA-256 ${got%% *}, expected $tarball_sha" >&2
  exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
log="$work/transcript.txt"
{
  echo "compiler release: $version ($tarball)"
  echo "compiler tarball sha256: $tarball_sha"
  echo "image: $image"
} >"$log"

docker image inspect "$image" >/dev/null 2>&1 || docker pull --quiet "$image" >/dev/null

status=0
docker run --rm --network none --user "$(id -u):$(id -g)" \
  -e HOME=/tmp -e LANG=C.UTF-8 -e SDK="sdk-$version" -e NAME="$name" \
  -v "$cache/$tarball:/sdk.tar.gz:ro" \
  -v "$here/daml:/src:ro" \
  -v "$work:/result" \
  "$image" bash -c '
    set -euo pipefail
    if command -v java >/dev/null; then echo "java: present"; else echo "java: not present"; fi
    mkdir -p /tmp/sdk /tmp/project
    tar -xzf /sdk.tar.gz -C /tmp/sdk "$SDK/damlc"
    echo "extracted from the release: $SDK/damlc only"
    cp /src/daml.yaml /src/*.daml /tmp/project/
    cd /tmp/project
    echo "\$ damlc build -o $NAME.dar"
    /tmp/sdk/"$SDK"/damlc/damlc build -o "/result/$NAME.dar"
    echo "\$ damlc inspect-dar $NAME.dar"
    /tmp/sdk/"$SDK"/damlc/damlc inspect-dar "/result/$NAME.dar"
  ' >>"$log" 2>&1 || status=$?

if [ "$status" -ne 0 ] || [ ! -s "$work/$name.dar" ]; then
  cat "$log"
  echo "build-dar: FAIL (compiler status $status)" >&2
  exit 1
fi

cp "$work/$name.dar" "$here/dar/$name.dar"
(cd "$here/dar" && "${sum[@]}" "$name.dar" >"$name.dar.sha256")
{
  echo "dar sha256: $(cat "$here/dar/$name.dar.sha256")"
  echo "dar bytes: $(wc -c <"$here/dar/$name.dar" | tr -d ' ')"
} >>"$log"
cp "$log" "$here/dar/build-transcript.txt"
cat "$log"
