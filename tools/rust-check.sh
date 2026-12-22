#!/usr/bin/env bash
# The local gate of the Rust workspace. It runs every step, whatever fails
# before it, and prints one line for each step that failed; the output of a
# failed step is kept in a log that the line names.
#
# Usage: tools/rust-check.sh [step...]     (default: all, in this order)
#
#   fmt      rustfmt changes nothing
#   clippy   no warning in any target
#   test     every unit and integration test
#   recycle  tests and committed cases, with every use of a recycled tree
#            node refused (documentdriver's feature recycle-check)
#   parity   the release program replays every committed case
#   sdkgen   the generated files of the SDKs are what the tables give
#   deps     no dependency outside the allowed ones (tools/deps.sh)
#   hygiene  nothing private in what a push would publish (tools/hygiene.sh)
#   repro    two clean release builds of HEAD, in two directories, are equal,
#            and so are two WebAssembly builds that ship
#   wasip1   the program builds for wasm32-wasip1, with no warning
#   wasm     the WebAssembly build that ships (small, its fonts in files)
#            replays every committed case, in Node
#
# repro and hygiene check committed work only. wasip1 and wasm need the
# target (rustup target add wasm32-wasip1), and wasm needs Node.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

steps=(fmt clippy test recycle parity sdkgen deps hygiene repro wasip1 wasm)
target="${CARGO_TARGET_DIR:-target}"
mkdir -p "$target" || exit 1
target="$(cd "$target" && pwd)"
export CARGO_TARGET_DIR="$target"
logs="$target/rust-check"
mkdir -p "$logs" || exit 1

step_fmt() { cargo fmt --all --check; }

step_clippy() { cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings; }

# The integration test of parity runs the debug program, so build it first.
step_test() { cargo build --locked -p documentdriver && cargo test --workspace --locked --no-fail-fast; }

# A program built without the check would pass everything here.
has_recycle_check() {
  grep -qaF "use of a recycled node" "$1" || { echo "$1 does not check for recycled nodes"; return 1; }
}

# In a target directory of its own: the feature changes every crate above
# ooxml_tree.
step_recycle() (
  export CARGO_TARGET_DIR="$target/recycle"
  check=(--release --locked --features documentdriver/recycle-check)
  cargo build "${check[@]}" --workspace --bins &&
    has_recycle_check "$CARGO_TARGET_DIR/release/documentdriver" &&
    cargo test "${check[@]}" --workspace --no-fail-fast &&
    "$CARGO_TARGET_DIR/release/parity" --bin "$CARGO_TARGET_DIR/release/documentdriver" --cases crates/parity/cases
)

step_parity() {
  cargo build --release --locked -p documentdriver -p parity &&
    "$target/release/parity" --bin "$target/release/documentdriver" --cases crates/parity/cases
}

step_sdkgen() { cargo run --locked -p sdkgen -- --check; }

step_deps() { tools/deps.sh; }

step_hygiene() { tools/hygiene.sh; }

# Each build has its own sources and its own empty target directory, so a
# path that reaches the program shows as a difference.
step_repro() (
  work="$(mktemp -d)" || exit 1
  trap 'rm -rf "$work"' EXIT
  for i in one two; do
    mkdir "$work/$i" && git archive HEAD | tar -x -C "$work/$i" || exit 1
    (cd "$work/$i" && CARGO_TARGET_DIR="$work/$i/target" cargo build --release --locked -p documentdriver) || exit 1
    (cd "$work/$i" && CARGO_TARGET_DIR="$work/$i/target" tools/build-wasm.sh "$work/$i.wasm") || exit 1
    cp "$work/$i/target/release/documentdriver" "$work/$i.bin" && rm -rf "${work:?}/$i" || exit 1
  done
  shasum -a 256 "$work"/*.bin "$work"/*.wasm
  cmp "$work/one.bin" "$work/two.bin" && cmp "$work/one.wasm" "$work/two.wasm"
)

step_wasip1() { cargo build --locked -p documentdriver --target wasm32-wasip1 --config 'build.warnings="deny"'; }

# The cases run with a PATH that has no node, so the program parity starts
# names it by its path. Two cases are left out: they read a directory, which
# Node's WASI answers with "bad file descriptor"; the SDK's own gives the
# right error.
step_wasm() {
  local node program="$target/wasm32-wasip1/shipped"
  node="$(command -v node)" || { echo "node is required"; return 1; }
  mkdir -p "$target/wasm32-wasip1" && tools/build-wasm.sh "$program.wasm" &&
    cargo build --release --locked -p parity &&
    printf '#!/bin/sh\nexec "%s" --no-warnings "%s" "%s" "%s" "$@"\n' "$node" "$PWD/crates/parity/wasm.mjs" "$program.wasm" "$PWD/crates/render_fonts/fonts" >"$program.sh" &&
    chmod +x "$program.sh" &&
    "$target/release/parity" --bin "$program.sh" --cases crates/parity/cases \
      --skip pptx/read/10d4d9e9fa63 --skip vsdx/read/190624e911b3
}

[ $# -gt 0 ] || set -- "${steps[@]}"
for s in "$@"; do
  case " ${steps[*]} " in *" $s "*) ;; *) echo "rust-check: no step $s; the steps are ${steps[*]}" >&2; exit 2 ;; esac
done
bad=0
for s in "$@"; do
  if ! "step_$s" >"$logs/$s.log" 2>&1; then
    echo "rust-check: $s failed ($logs/$s.log)" >&2
    bad=1
  fi
done
[ "$bad" = 0 ] && echo "rust-check: ok"
exit "$bad"
