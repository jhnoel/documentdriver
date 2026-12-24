#!/usr/bin/env bash
# make ci on a Linux Sprite, for a machine too busy to run it.
#
#   tools/ci-sprite.sh   runs it for HEAD on the Sprite CI_SPRITE (dd-ci)
#
# HEAD is sent as a git bundle and checked out there by its hash. The pass is
# recorded here (tools/ci.sh) only when every step passed there and the line
# recorded there, the tree and the Rust and Go versions, is the one of HEAD
# here. Nothing is pushed, and what is not committed is not tested.
#
# The Sprite needs what make ci needs. ~/documentdriver-ci.env there, when it
# is there, is read first: it may set PATH, CI_DIR (where the sources and the
# builds are kept, ~/documentdriver-ci) and the caches.
set -uo pipefail

if [ "${1:-}" = there ]; then
  sha="$2" bundle="$3"
  [ ! -f "$HOME/documentdriver-ci.env" ] || . "$HOME/documentdriver-ci.env"
  dir="${CI_DIR:-$HOME/documentdriver-ci}"
  mkdir -p "$dir" && cd "$dir" || exit 1
  exec 9>lock && flock -n 9 || { echo "another run is using $dir"; exit 1; }
  [ -d src/.git ] || git clone -q "$4" src || exit 1
  cd src && git fetch -q origin || exit 1
  [ ! -s "$bundle" ] || git fetch -q "$bundle" HEAD || exit 1
  rm -f "$bundle"
  git checkout -q --detach "$sha" && [ "$(git rev-parse HEAD)" = "$sha" ] || exit 1
  [ -z "$(git status --porcelain)" ] || { echo "the checkout is not clean"; exit 1; }
  export CARGO_TARGET_DIR="$dir/target"
  cargo fetch --locked -q || exit 1
  tools/ci.sh 9>&- && tools/ci.sh passed "$sha" && echo "passed: $(tools/ci.sh key "$sha")"
  exit
fi

[ $# = 0 ] || { echo "usage: tools/ci-sprite.sh" >&2; exit 2; }
cd "$(git rev-parse --show-toplevel)" || exit 1
sprite="${CI_SPRITE:-dd-ci}"
# The public address: the one of origin may be an SSH alias of this machine.
url="${CI_URL:-https://github.com/jhnoel/documentdriver.git}"
sha="$(git rev-parse HEAD)" && want="$(tools/ci.sh key "$sha")" || exit 1
[ -z "$(git status --porcelain)" ] || echo "ci-sprite: what is not committed is not tested"
work="$(mktemp -d)" || exit 1
trap 'rm -rf "$work"' EXIT
# Only what the remote lacks; there is no bundle of nothing.
: >"$work/bundle"
if [ -n "$(git rev-list -n 1 "$sha" --not --remotes=origin)" ]; then
  git bundle create -q "$work/bundle" HEAD --not --remotes=origin || exit 1
fi
cp tools/ci-sprite.sh "$work/run.sh" || exit 1
home="$(sprite exec -s "$sprite" --no-stdin -- sh -c 'echo "$HOME"' | tr -d '\r')" && [ -n "$home" ] || exit 1
for f in bundle run.sh; do
  sprite file push -s "$sprite" "$work/$f" "$sprite:$home/ci-$sha.$f" >/dev/null || exit 1
done
sprite exec -s "$sprite" --no-stdin -- bash "$home/ci-$sha.run.sh" there "$sha" "$home/ci-$sha.bundle" "$url" |
  tr -d '\r' | tee "$work/log"
rc=${PIPESTATUS[0]}
sprite exec -s "$sprite" --no-stdin -- rm -f "$home/ci-$sha.run.sh" "$home/ci-$sha.bundle"
if [ "$rc" != 0 ] || [ "$(tail -n 1 "$work/log")" != "passed: $want" ]; then
  echo "ci-sprite: no pass of $want; nothing is recorded" >&2
  exit 1
fi
tools/ci.sh record "$want" && echo "ci-sprite: recorded this tree as passed"
