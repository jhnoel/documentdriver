#!/usr/bin/env bash
# Builds the WebAssembly program that @documentdriver/wasm ships (the
# wasm profile, its fonts in files) into the file named. The version is
# DOCUMENTDRIVER_VERSION from the environment. The bytes are a function
# of the source, the version and the pinned compiler: settings that change
# a build are dropped, and the place of cargo's downloads, which panic
# messages name, is replaced.
#
#   tools/build-wasm.sh documentdriver.wasm
#
# It needs the target: rustup target add wasm32-wasip1.

set -euo pipefail
[ $# -eq 1 ] || { echo "usage: tools/build-wasm.sh FILE" >&2; exit 2; }
case "$1" in /*) out="$1" ;; *) out="$PWD/$1" ;; esac
cd "$(dirname "$0")/.."

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
for name in $(compgen -e); do
  case "$name" in
    RUSTFLAGS | RUSTC* | RUSTUP_TOOLCHAIN | CARGO_BUILD_* | CARGO_PROFILE_* | CARGO_TARGET_WASM32_* | CARGO_INCREMENTAL) unset "$name" ;;
  esac
done
# The compiler's own sources, where rust-src is installed, get the name they
# have without it.
library="$(rustc --print sysroot)/lib/rustlib/src/rust=/rustc/$(rustc -vV | sed -n 's/^commit-hash: //p')"
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"$'\x1f'"--remap-path-prefix=$library"
cargo build --locked --profile wasm --features external-fonts -p documentdriver --target wasm32-wasip1
cp "$CARGO_TARGET_DIR/wasm32-wasip1/wasm/documentdriver.wasm" "$out"
