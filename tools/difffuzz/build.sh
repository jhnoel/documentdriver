#!/usr/bin/env bash
# Builds the Go side of the differential fuzz harness (crates/difffuzz).
# Usage: tools/difffuzz/build.sh <output>
#
# The program edits trees and parts directly, which only the engine's own
# packages may do in this module, so its source is laid over the build as
# cmd/difffuzz and is never a package of the module.
set -euo pipefail
[ $# = 1 ] || { echo "usage: tools/difffuzz/build.sh <output>" >&2; exit 2; }
mkdir -p "$(dirname "$1")"
out="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
cd "$(git rev-parse --show-toplevel)"
overlay="$(mktemp)"
trap 'rm -f "$overlay"' EXIT
from="$PWD/tools/difffuzz/_overlay" to="$PWD/cmd/difffuzz"
printf '{"Replace": {"%s": "%s", "%s": "%s"}}' "$to/main.go" "$from/main.go" "$to/workbook.txt" "$from/workbook.txt" >"$overlay"
CGO_ENABLED=0 go build -overlay "$overlay" -o "$out" ./cmd/difffuzz
