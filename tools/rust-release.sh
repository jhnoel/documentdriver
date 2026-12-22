#!/usr/bin/env bash
# Builds the Rust program for release, one file for each target:
# OUT/documentdriver-VERSION-OS-ARCH, as `go run ./tools/release -programs OUT`
# takes them. It publishes nothing.
#
# Usage: tools/rust-release.sh VERSION OUT [target...]
#
#   linux-amd64    static, with musl
#   linux-arm64    static, with musl
#   windows-amd64  with the import libraries of Rust's rust-mingw component
#   wasip1-wasm    the WebAssembly build, by tools/build-wasm.sh
#   darwin-arm64   on a Mac only: it needs Apple's linker and SDK
#
# The default is every target this machine can build. The compiler is the one
# rust-toolchain.toml names; its own linker links all but the Mac program, so
# no C toolchain is needed. Two builds of a commit give the same bytes,
# wherever the sources and the cargo directory are.
set -euo pipefail
[ $# -ge 2 ] || { echo "usage: tools/rust-release.sh VERSION OUT [target...]" >&2; exit 2; }
version="$1" out="$2"
shift 2
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-(dev|a|b|rc)[0-9]*)?$ ]] || { echo "rust-release: no version: $version" >&2; exit 2; }
mkdir -p "$out"
out="$(cd "$out" && pwd)"
cd "$(dirname "$0")/.."
if [ $# = 0 ]; then
  set -- linux-amd64 linux-arm64 windows-amd64 wasip1-wasm
  [ "$(uname -s)" != Darwin ] || set -- "$@" darwin-arm64
fi

target="${CARGO_TARGET_DIR:-target}"
mkdir -p "$target"
target="$(cd "$target" && pwd)"
src="$(pwd -P)"
# Nothing of this machine reaches the program: neither its paths nor what
# the caller's environment asks of the compiler.
for v in $(compgen -e | grep -E '^(RUSTFLAGS|RUSTC.*|RUSTUP_TOOLCHAIN|CARGO_ENCODED_RUSTFLAGS|CARGO_INCREMENTAL|CARGO_(BUILD|PROFILE|TARGET)_.*)$' || true); do [ "$v" = CARGO_TARGET_DIR ] || unset "$v"; done
# The last is what the compiler writes itself when it has no rust-src.
remap=(
  "--remap-path-prefix=$src=/src"
  "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
  "--remap-path-prefix=$(rustc --print sysroot)/lib/rustlib/src/rust=/rustc/$(rustc -vV | sed -n 's/^commit-hash: //p')"
)

# Joins the arguments by the separator of CARGO_ENCODED_RUSTFLAGS: unlike
# RUSTFLAGS, it takes a path with a space in it.
encode() { local IFS=$'\x1f'; echo "$*"; }

# Rust publishes, beside the compiler, what a Windows program is linked
# with; rustup installs it on Windows only. The hash is that of the release
# manifest of the version rust-toolchain.toml names.
mingw_version=1.97.0
mingw_sha256=5d0bb89c6652df6dd759247c3c5c92d8d681f0fe1d7650bc5db9f31f179844ee
mingw() {
  local name="rust-mingw-$mingw_version-x86_64-pc-windows-gnu"
  local dir="$target/$name" file="$target/$name.tar.xz"
  grep -q "^channel = \"$mingw_version\"" rust-toolchain.toml || { echo "rust-release: rust-mingw is $mingw_version, not the pinned compiler's" >&2; return 1; }
  [ -f "$file" ] || { curl -fsSL -o "$file.part" "https://static.rust-lang.org/dist/$name.tar.xz" && mv "$file.part" "$file"; }
  echo "$mingw_sha256  $file" | sha256 >&2 || { echo "rust-release: $file is not the pinned one" >&2; return 1; }
  [ -d "$dir" ] || tar -xf "$file" -C "$target"
  echo "$dir/rust-mingw/lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained"
}

# Checks the digests on stdin.
sha256() { if command -v sha256sum >/dev/null; then sha256sum -c -; else shasum -a 256 -c -; fi; }

for t in "$@"; do
  flags=(-Cstrip=symbols -Clinker=rust-lld)
  suffix="" made=documentdriver
  case "$t" in
    linux-amd64) triple=x86_64-unknown-linux-musl ;;
    linux-arm64) triple=aarch64-unknown-linux-musl ;;
    windows-amd64)
      triple=x86_64-pc-windows-gnu suffix=.exe made=documentdriver.exe
      rustup target add "$triple"
      libs="$(mingw)"
      flags+=("-Lnative=$libs" "-Clink-arg=$(rustc --print sysroot)/lib/rustlib/$triple/lib/self-contained/crt2.o" -Clink-arg=--no-insert-timestamp)
      ;;
    wasip1-wasm) triple=wasm32-wasip1 suffix=.wasm made=documentdriver.wasm ;;
    darwin-arm64)
      [ "$(uname -s)" = Darwin ] || { echo "rust-release: darwin-arm64 is built on a Mac" >&2; exit 1; }
      triple=aarch64-apple-darwin flags=(-Cstrip=symbols)
      export MACOSX_DEPLOYMENT_TARGET=11.0
      ;;
    *) echo "rust-release: no target $t" >&2; exit 2 ;;
  esac
  echo "build $t" >&2
  rustup target add "$triple"
  if [ "$t" = wasip1-wasm ]; then
    CARGO_TARGET_DIR="$target/rust-release" DOCUMENTDRIVER_VERSION="$version" tools/build-wasm.sh "$out/documentdriver-$version-$t$suffix"
    continue
  fi
  CARGO_TARGET_DIR="$target/rust-release" DOCUMENTDRIVER_VERSION="$version" CARGO_ENCODED_RUSTFLAGS="$(encode "${flags[@]}" "${remap[@]}")" \
    cargo build --release --locked -q -p documentdriver --target "$triple"
  cp "$target/rust-release/$triple/release/$made" "$out/documentdriver-$version-$t$suffix"
done
