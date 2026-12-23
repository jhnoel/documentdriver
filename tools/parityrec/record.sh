#!/usr/bin/env bash
# Records the full set of parity cases for crates/parity: takes the command
# lines from the tests of the frozen Go tree (a scratch copy of it, with
# recording hooks in the commands), then has the Rust program built here
# make the expected results.
#
# Usage: tools/parityrec/record.sh <outdir> [docx|pptx|xlsx|vsdx|engine]...
#
# Without areas it records everything. JOBS (default 3) is how many
# commands run at once, GO_P (default 2) how many test packages. Set
# PARITY_WORK to keep the copy and the raw record in that directory; a
# second run then skips the tests of areas already recorded there.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
usage() { sed -n '6,13p' "$0" | cut -c3- >&2; exit 2; }
[ $# -ge 1 ] || usage
out="$1"; shift
[ $# -gt 0 ] || set -- docx pptx xlsx vsdx engine
for a in "$@"; do
  case "$a" in docx|pptx|xlsx|vsdx|engine) ;; *) usage ;; esac
done
if [ -e "$out/blobs" ]; then echo "record.sh: $out already holds cases" >&2; exit 2; fi
mkdir -p "$out"; out="$(cd "$out" && pwd)"

if [ -n "${PARITY_WORK:-}" ]; then
  mkdir -p "$PARITY_WORK"; work="$(cd "$PARITY_WORK" && pwd)"
else
  work="$(mktemp -d)"
  trap 'chmod -R u+w "$work"; rm -rf "$work"' EXIT
fi
export CGO_ENABLED=0
(cd "$root" && cargo build --release --locked -p documentdriver)
cp "${CARGO_TARGET_DIR:-$root/target}/release/documentdriver" "$work/documentdriver"

src="$work/src"
if [ ! -d "$src" ]; then
  mkdir -p "$src"
  (cd "$root" && git ls-files -z -- . ':!crates' ':!tools/parityrec' | tar --null -T - -cf -) | tar -xf - -C "$src"
  patch -s -p1 -d "$src" < "$here/hooks.patch"
  cp -R "$here/_overlay/." "$src/"
fi
cd "$src"
go build -o "$work/paritycases" ./cmd/paritycases

for a in "$@"; do
  rec="$work/rec/$a"
  [ -e "$rec/done" ] && continue
  if [ "$a" = engine ]; then
    pkgs="$(go list ./internal/... ./cmd/documentdriver | grep -vE '/internal/(docx|pptx|xlsx|vsdx|archtest|ddrec|soffice|laws)(/|$)')"
  else
    pkgs="$(go list "./internal/$a/...")"
  fi
  mkdir -p "$rec"
  # A failing test still records; the hooks are not what the tests check.
  # shellcheck disable=SC2086
  DD_RECORD="$rec" go test -count=1 -vet=off -p "${GO_P:-2}" -timeout 60m $pkgs || echo "record.sh: some $a tests failed; recording goes on" >&2
  touch "$rec/done"
done

recs=""; for a in "$@"; do recs="$recs,$work/rec/$a"; done
areas="$*"
"$work/paritycases" -rec "${recs#,}" -areas "${areas// /,}" -bin "$work/documentdriver" -eval "$src/eval/plans" -out "$out" -jobs "${JOBS:-3}"
