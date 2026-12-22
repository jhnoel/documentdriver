#!/usr/bin/env bash
# Builds the Go side of the differential fuzz harness (crates/difffuzz).
# Usage: tools/difffuzz/build.sh <output>
#
# The program edits trees and parts directly, which only the engine's own
# packages may do in this module, so its source is laid over the build as
# cmd/difffuzz and is never a package of the module.
set -euo pipefail
[ $# = 1 ] || { echo "usage: tools/difffuzz/build.sh <output>" >&2; exit 2; }
out="$(realpath -m "$1")"
cd "$(git rev-parse --show-toplevel)"
overlay="$(mktemp)"
trap 'rm -f "$overlay"' EXIT
printf '{"Replace": {"%s": "%s"}}' "$PWD/cmd/difffuzz/main.go" "$PWD/tools/difffuzz/_overlay/main.go" >"$overlay"
CGO_ENABLED=0 go build -overlay "$overlay" -o "$out" ./cmd/difffuzz
