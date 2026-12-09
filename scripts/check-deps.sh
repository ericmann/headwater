#!/usr/bin/env bash
# Checks workspace dependency direction and the cryptographic-crate rule.
set -euo pipefail
root="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
rootman="$root/Cargo.toml"
fail=0
err() { echo "check-deps: $1: $2" >&2; fail=1; }

if [ ! -f "$rootman" ]; then
  err "$rootman" "root manifest missing"
  exit 1
fi

# Member paths listed in the root manifest.
members="$(awk '
  /^\[workspace\]/ { inws = 1; next }
  /^\[/ { inws = 0 }
  inws && /^members[[:space:]]*=/ { inm = 1 }
  inm { print; if ($0 ~ /\]/) inm = 0 }
' "$rootman" | grep -o '"[^"]*"' | tr -d '"' || true)"

allowed() {
  case "$1" in
    hw-types) echo "" ;;
    hw-crypto) echo "hw-types" ;;
    hw-contracts) echo "hw-types" ;;
    hw-ledger) echo "hw-types hw-crypto hw-contracts" ;;
    hw-sequencer | hw-participant | hw-cli | hw-adversary | hw-bench | hw-sim) echo "ANY" ;;
    *) echo "" ;;
  esac
}
workspace_crates="hw-types hw-crypto hw-contracts hw-ledger hw-sequencer hw-participant hw-cli hw-adversary hw-bench hw-sim"
crypto_crates="ml-dsa slh-dsa ml-kem p256 p384 ed25519-dalek x25519-dalek fn-dsa sha3 sha2 chacha20poly1305 aes-gcm"

# Dependency names declared in a manifest.
dep_names() {
  awk '
    /^\[/ {
      sec = $0
      gsub(/[[:space:]]/, "", sec)
      indeps = 0
      if (sec ~ /^\[(.*\.)?(dependencies|dev-dependencies|build-dependencies)\]$/) { indeps = 1; next }
      if (match(sec, /(dependencies|dev-dependencies|build-dependencies)\.[^]]+\]$/)) {
        n = substr(sec, RSTART, RLENGTH)
        sub(/^[a-z-]+\./, "", n)
        sub(/\]$/, "", n)
        print n
      }
      next
    }
    indeps && /^[A-Za-z0-9_-]+[[:space:]]*(=|\.)/ {
      n = $0
      sub(/[[:space:]]*(=|\.).*/, "", n)
      print n
    }
  ' "$1"
}

found=0
for m in $members; do
  man="$root/$m/Cargo.toml"
  if [ ! -f "$man" ]; then
    continue
  fi
  found=$((found + 1))
  crate="$(basename "$m")"
  allow="$(allowed "$crate")"
  for d in $(dep_names "$man" | sort -u); do
    for w in $workspace_crates; do
      if [ "$d" = "$w" ] && [ "$allow" != "ANY" ]; then
        ok=0
        for a in $allow; do [ "$a" = "$d" ] && ok=1; done
        if [ "$ok" -eq 0 ]; then
          err "$man" "$crate may not depend on workspace crate $d (dependency direction)"
        fi
      fi
    done
    for c in $crypto_crates; do
      if [ "$d" = "$c" ]; then
        if [ "$crate" = "hw-crypto" ]; then continue; fi
        if [ "$crate" = "hw-bench" ] && [ "$c" = "fn-dsa" ]; then continue; fi
        err "$man" "cryptographic crate $c is allowed only in crates/hw-crypto"
      fi
    done
  done
done

# The root manifest never lists a cryptographic crate either.
for d in $(dep_names "$rootman" | sort -u); do
  for c in $crypto_crates; do
    if [ "$d" = "$c" ]; then err "$rootman" "cryptographic crate $c must not appear in the root manifest"; fi
  done
done

listed="$(printf '%s\n' "$members" | grep -c . || true)"
if [ "$found" -lt "$listed" ]; then
  err "$rootman" "lists $listed members but only $found member Cargo.toml files exist"
fi

if [ "$fail" -ne 0 ]; then
  exit 1
fi
echo "check-deps: ok ($found members)"
