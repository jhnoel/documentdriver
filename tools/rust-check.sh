#!/usr/bin/env bash
# The local gate of the Rust workspace. It runs every step, whatever fails
# before it, and prints one line for each step that failed; the output of a
# failed step is kept in a log that the line names.
#
# Usage: tools/rust-check.sh [step...]     (default: all, in this order)
#
#   fmt      rustfmt changes nothing
#   clippy   no warning in any target
#   test     every unit and integration test but those of timed
#   recycle  tests and committed cases, with every use of a recycled tree
#            node refused (documentdriver's feature recycle-check)
#   timed    the tests that hold a program to a time, which a busy machine
#            fails: one after the other, and in make ci with nothing beside
#   timed_recycle  the same tests in the build of recycle
#   parity   the release program replays every committed case
#   single   the programs of one format replay the committed cases of theirs
#   fuzz     a short run of crates/fuzz: no panic, abort, hang or runaway
#            memory in the parsers and the program (make fuzz runs longer)
#   sdkgen   the generated files of the SDKs are what the tables give
#   deps     no dependency outside the allowed ones (tools/deps.sh)
#   hygiene  nothing private in what a push would publish (tools/hygiene.sh)
#   repro    two clean release builds of HEAD, native and WebAssembly, in two
#            directories and with two cargo homes, are equal
#   wasip1   the program builds for wasm32-wasip1, with no warning
#   wasm     the WebAssembly build that ships (small, its fonts in files)
#            replays every committed case, in Node
#
# repro and hygiene check committed work only. wasip1 and wasm need the
# target (rustup target add wasm32-wasip1), and wasm needs Node.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

steps=(fmt clippy test timed recycle timed_recycle parity single fuzz sdkgen deps hygiene repro wasip1 wasm)
target="${CARGO_TARGET_DIR:-target}"
mkdir -p "$target" || exit 1
target="$(cd "$target" && pwd)"
export CARGO_TARGET_DIR="$target"
logs="$target/rust-check"
mkdir -p "$logs" || exit 1

step_fmt() { cargo fmt --all --check; }

step_clippy() { cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings; }

# The tests of the steps timed and timed_recycle, by their full names, in the
# test programs limits and faults. The other steps skip these names exactly.
timed=(part_size every_kind_of_fault_is_found)
skip_timed=(--exact)
for t in "${timed[@]}"; do skip_timed+=(--skip "$t"); done

# timed_tests runs them with the options given to cargo test. A name that
# matches no test would pass, so count.
timed_tests() {
  local out rc
  out="$(cargo test "$@" --workspace --locked --no-fail-fast --test limits --test faults -- --exact "${timed[@]}" 2>&1)"
  rc=$?
  echo "$out"
  [ "$rc" = 0 ] || return 1
  [ "$(grep -c '^test .* ok$' <<<"$out")" = "${#timed[@]}" ] || { echo "not every test of ${timed[*]} ran"; return 1; }
}

# The integration test of parity runs the debug program, so build it first.
step_test() { cargo build --locked -p documentdriver && cargo test --workspace --locked --no-fail-fast -- "${skip_timed[@]}"; }

step_timed() { timed_tests; }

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
    cargo test "${check[@]}" --workspace --no-fail-fast -- "${skip_timed[@]}" &&
    "$CARGO_TARGET_DIR/release/parity" --bin "$CARGO_TARGET_DIR/release/documentdriver" --cases crates/parity/cases
)

step_timed_recycle() { CARGO_TARGET_DIR="$target/recycle" timed_tests --release --features documentdriver/recycle-check; }

step_parity() {
  cargo build --release --locked -p documentdriver -p parity &&
    "$target/release/parity" --bin "$target/release/documentdriver" --cases crates/parity/cases
}

# In a target directory of its own: these programs have the name of the one
# with all formats. A parity that selects nothing would pass, so count.
step_single() (
  cargo build --release --locked -p parity || exit 1
  parity="$target/release/parity"
  export CARGO_TARGET_DIR="$target/single"
  for f in docx pptx xlsx vsdx; do
    cargo test --release --locked -p documentdriver --no-default-features --features "single,$f" --test single || exit 1
    [ "$("$parity" --cases crates/parity/cases --single "$f" --list | wc -l)" -gt 50 ] || { echo "too few $f cases"; exit 1; }
    "$parity" --bin "$CARGO_TARGET_DIR/release/documentdriver" --cases crates/parity/cases --single "$f" || exit 1
  done
)

# FUZZ_COUNT cases from FUZZ_SEED on for each parser, and half as many for
# each target that runs the program.
step_fuzz() {
  local count="${FUZZ_COUNT:-1000}" seed="${FUZZ_SEED:-1}"
  cargo build --release --locked -p documentdriver -p fuzz &&
    "$target/release/fuzz" --seed "$seed" --count "$count" &&
    "$target/release/fuzz" --seed "$seed" --count "$((count / 2))" --program "$target/release/documentdriver"
}

step_sdkgen() { cargo run --locked -p sdkgen -- --check; }

step_deps() { tools/deps.sh; }

step_hygiene() { tools/hygiene.sh; }

# Each build has its own sources and its own empty target directory, so a
# path that reaches the program shows as a difference.
# One program of a single format stands for the four, which differ in that name only.
# The directories have a space in their names, and no program may name them.
step_repro() (
  work="$(mktemp -d)" || exit 1
  trap 'rm -rf "$work"' EXIT
  case "$(uname -sm)" in
    "Linux x86_64") native=linux-amd64 ;;
    "Linux aarch64") native=linux-arm64 ;;
    "Darwin arm64") native=darwin-arm64 ;;
    *) echo "no release is built for $(uname -sm)"; exit 1 ;;
  esac
  cargo fetch --locked || exit 1
  for i in one two; do
    src="$work/$i src" home="$work/$i cargo"
    mkdir "$src" "$home" && git archive HEAD | tar -x -C "$src" || exit 1
    cp -R "${CARGO_HOME:-$HOME/.cargo}/registry" "$home/" || exit 1
    (cd "$src" && CARGO_HOME="$home" CARGO_TARGET_DIR="$src/target" PROGRAMS="documentdriver docx" tools/rust-release.sh 0.0.0 "$work/$i" "$native" wasip1-wasm) || exit 1
    rm -rf "$src" "$home"
  done
  shasum -a 256 "$work"/one/* "$work"/two/*
  diff -r "$work/one" "$work/two" || exit 1
  if grep -rqaF "$work" "$work/one"; then echo "a program names the directory it was built in"; exit 1; fi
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
