#!/usr/bin/env bash
# A stand-in `cargo` for the preflight tests: logs its arguments and fails when the
# subcommand (check, fmt, clippy, test) is the value of FAKE_CARGO_FAIL.
#   FAKE_STEP_LOG     file every call is appended to
#   FAKE_CARGO_FAIL   the cargo subcommand that exits 1
echo "cargo $*" >> "${FAKE_STEP_LOG:?}"
if [ "${1:-}" = "${FAKE_CARGO_FAIL:-}" ]; then
  echo "fake cargo: $1 failed" >&2
  exit 1
fi
exit 0
