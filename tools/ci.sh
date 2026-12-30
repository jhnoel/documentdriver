#!/usr/bin/env bash
# The local gate: every step of make ci, independent ones at once.
#
#   tools/ci.sh             runs all of them and records a pass
#   tools/ci.sh passed REV  succeeds when REV's tree passed with these tools
#   tools/ci.sh key REV     prints the line a pass of REV is recorded as
#   tools/ci.sh record KEY  records it (tools/ci-sprite.sh, after a pass there)
#
# Steps that share the target directory run one after another, as cargo
# locks it; recycle and repro have directories of their own. The few tests
# that hold a program to a time (timed) run last, with nothing beside them.
# Every step runs even after a failure. Logs are in target/ci. Speed is not
# judged here: make scaling does that, by hand, on an idle machine.
#
# A pass on a clean tree that is still the same afterwards is recorded as
# "<tree> <rustc version> <go version>" in documentdriver-ci-passed in the
# common git directory, which every worktree shares. The pre-push hook and
# make ship read it, so a pass on a branch covers the main it is
# fast-forwarded to. The file is local and untracked. make ci-sprite runs the
# same gate on a Linux Sprite and records its pass here.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
record="$(git rev-parse --git-common-dir)/documentdriver-ci-passed"

# key is the recorded line of a commit; it fails when a tool is missing.
key() {
  local tree rust go
  tree="$(git rev-parse "$1^{tree}")" && rust="$(rustc --version)" && go="$(go env GOVERSION)" || return 1
  echo "$tree $(echo "$rust" | cut -d' ' -f2) $go"
}

case "${1:-}" in
"") ;;
passed)
  line="$(key "${2:?a commit}")" && [ -f "$record" ] && grep -qxF "$line" "$record"
  exit ;;
key) key "${2:?a commit}"; exit ;;
record) echo "${2:?a key}" >>"$record"; exit ;;
*) echo "usage: tools/ci.sh [passed REV | key REV]" >&2; exit 2 ;;
esac

before=""
[ -n "$(git status --porcelain)" ] || before="$(key HEAD)" || exit 1
logs="${CARGO_TARGET_DIR:-target}/ci"
# The names of the steps that failed in this run.
bad="$logs/failed"
mkdir -p "$logs" && : >"$bad" || exit 1

# step runs a command, logs it under a name and says how it went.
step() {
  local name="$1" start=$SECONDS
  shift
  if "$@" >"$logs/$name.log" 2>&1; then
    echo "ok     $name ($((SECONDS - start)) s)"
  else
    echo "$name" >>"$bad"
    echo "FAILED $name ($((SECONDS - start)) s); the end of $logs/$name.log:"
    tail -n 25 "$logs/$name.log"
  fi
}
# A step of rust-check.sh prints only where its own log is: show its end.
one_rust() { tools/rust-check.sh "$1" || { tail -n 20 "${CARGO_TARGET_DIR:-target}/rust-check/$1.log"; return 1; }; }
rust() { for s in "$@"; do step "$s" one_rust "$s"; done; }
targets() { for t in "$@"; do step "$t" make --no-print-directory "$t"; done; }

(rust fmt clippy test parity fuzz sdkgen wasip1 wasm; targets pysdk jssdk) &
(rust recycle single) &
(rust repro) &
(targets recipes go-tools; rust deps hygiene) &
wait
rust timed timed_recycle

if [ -s "$bad" ]; then echo "make ci FAILED: $(tr '\n' ' ' <"$bad")"; exit 1; fi
echo "make ci OK ($SECONDS s)"
if [ -n "$before" ] && [ -z "$(git status --porcelain)" ] && [ "$(key HEAD)" = "$before" ]; then
  echo "$before" >>"$record"
  echo "make ci: recorded this tree as passed"
else
  echo "make ci: the tree was not clean (or changed during the run), so this pass is not recorded for git push"
fi
