#!/usr/bin/env bash
# Builds the Rust program for release, one file for each target:
# OUT/documentdriver-VERSION-OS-ARCH, as `go run ./tools/release -programs OUT`
# takes them. It publishes nothing.
#
# Usage: tools/rust-release.sh VERSION OUT [target...]
#
#   linux-amd64    static, with Ubuntu 20.04's glibc
#   linux-arm64    static, with Ubuntu 20.04's glibc
#   linux-amd64-musl, linux-arm64-musl
#                  static, with musl: slower, and not part of a release
#                  (docs/rust-sdk-native.md)
#   glibc-source   not a program: the source of that glibc, three files a
#                  release must carry (packaging/licenses/linux/NOTICE.md)
#   windows-amd64  with the import libraries of Rust's rust-mingw component
#   wasip1-wasm    the WebAssembly build, by tools/build-wasm.sh
#   darwin-arm64   on a Mac only: it needs Apple's linker and SDK
#
# The default is every target this machine can build but the musl ones. The
# compiler is the one rust-toolchain.toml names; its own linker links all but the Mac program, so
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
  set -- linux-amd64 linux-arm64 glibc-source windows-amd64 wasip1-wasm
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

# Unpacks, below the target directory, the two packages a static program is
# linked with for ARCH: glibc's static library and start files, and gcc's
# unwinder. Ubuntu 20.04 gets no more updates in the archive, so the
# files stay as they are; the hashes are those of its signed index. Prints the
# directory with the files it takes from them.
glibc() {
  local arch="$1" base libc_sha256 gcc_sha256 cpu libm=libm.a start=(rcrt1.o crtbeginS.o crtendS.o)
  local dir="$target/glibc-2.31-0ubuntu9.18-$arch"
  case "$arch" in
    amd64)
      base=https://archive.ubuntu.com/ubuntu cpu=x86_64
      libm=libm-2.31.a # libm.a is a script that names this one
      libc_sha256=11029900f2315b93ce487792ae1bf15f0927e5e50880c091e6a440b14d4e164a
      gcc_sha256=f21b9daeefa0712b6c6f035face86f5ae9cef5079ae61570b84ebda0352db77e
      ;;
    arm64)
      base=https://ports.ubuntu.com/ubuntu-ports cpu=aarch64
      start=(crt1.o crtbeginT.o crtend.o) # it has no rcrt1.o
      libc_sha256=a690787a4ed5ad1bb9ce6aebe0bef3300e483e7ed97d11a6af3cdb107e642292
      gcc_sha256=d1dba58a4b1befd34d69765ef68576ac26c4bf3fc2daa9569111fa2264a54b81
      ;;
  esac
  mkdir -p "$dir/lib"
  deb "$base/pool/main/g/glibc/libc6-dev_2.31-0ubuntu9.18_$arch.deb" "$libc_sha256" "$dir" \
    "./usr/lib/$cpu-linux-gnu/" "${start[0]}" crti.o crtn.o libc.a libpthread.a libdl.a librt.a libutil.a "$libm" || return 1
  [ "$libm" = libm.a ] || mv "$dir/lib/$libm" "$dir/lib/libm.a" || return 1
  deb "$base/pool/main/g/gcc-9/libgcc-9-dev_9.4.0-1ubuntu1~20.04.2_$arch.deb" "$gcc_sha256" "$dir" \
    "./usr/lib/gcc/$cpu-linux-gnu/9/" "${start[1]}" "${start[2]}" libgcc.a libgcc_eh.a || return 1
  echo "$dir/lib"
}

# Puts the source of that glibc into the output directory.
glibc_source() {
  local base=https://archive.ubuntu.com/ubuntu/pool/main/g/glibc
  fetch "$base/glibc_2.31.orig.tar.xz" 2b22c7b04a36747d6c74796a73193a6f8856bfd1efc551b5db96baefa053fe5e "$out" &&
    fetch "$base/glibc_2.31-0ubuntu9.18.debian.tar.xz" 958d60a6e4f212f6438862b2ac2a4c45eca75891b5dc1894f62053cc775d2ea3 "$out" &&
    fetch "$base/glibc_2.31-0ubuntu9.18.dsc" b21e6952f2bb957d2c8bae40485ad94b1f6fb539b91bb3ceedce3af4a6340f13 "$out"
}

# fetch URL SHA256 DIR downloads a file to DIR, unless it is there, and
# checks it.
fetch() {
  local file="$3/${1##*/}"
  [ -f "$file" ] || { curl -fsSL -o "$file.part" "$1" && mv "$file.part" "$file"; } || return 1
  echo "$2  $file" | sha256 >&2 || { echo "rust-release: $file is not the pinned one" >&2; return 1; }
}

# deb URL SHA256 DIR FROM NAME... downloads a Debian package to DIR and puts
# the files NAME of its directory FROM into DIR/lib. A package is an ar
# archive, which not every tar reads: 60-byte headers with the name first and
# the size at 48, each member at an even offset.
deb() {
  local dir="$3" from="$4" at=8 header size
  local file="$dir/${1##*/}" members=()
  fetch "$1" "$2" "$dir" || return 1
  shift 4
  while [ $# -gt 0 ]; do members+=("$from$1") && shift; done
  while header="$(dd if="$file" bs=1 skip="$at" count=60 2>/dev/null)" && [ -n "$header" ]; do
    size="${header:48:10}" size="${size%% *}" at=$((at + 60))
    case "$header" in
      data.tar.xz*)
        rm -rf "$dir/usr"
        dd if="$file" bs="$at" skip=1 2>/dev/null | tar -xJf - -C "$dir" "${members[@]}" || return 1
        mv "$dir/$from"* "$dir/lib/" && rm -r "$dir/usr"
        return
        ;;
    esac
    at=$((at + size + size % 2))
  done
  echo "rust-release: $file has no data.tar.xz" >&2
  return 1
}

# Checks the digests on stdin.
sha256() { if command -v sha256sum >/dev/null; then sha256sum -c -; else shasum -a 256 -c -; fi; }

for t in "$@"; do
  flags=(-Cstrip=symbols -Clinker=rust-lld)
  suffix="" made=documentdriver
  case "$t" in
    glibc-source)
      glibc_source
      continue
      ;;
    linux-amd64-musl) triple=x86_64-unknown-linux-musl ;;
    linux-arm64-musl) triple=aarch64-unknown-linux-musl ;;
    linux-amd64 | linux-arm64)
      arch="${t#linux-}"
      case "$arch" in amd64) triple=x86_64-unknown-linux-gnu ;; arm64) triple=aarch64-unknown-linux-gnu ;; esac
      libs="$(glibc "$arch")"
      # What a C compiler adds by itself, the start files: of a program that
      # runs at any address or, for arm64, at a fixed one.
      flags+=(-Ctarget-feature=+crt-static "-Lnative=$libs")
      start=(rcrt1.o crti.o crtbeginS.o crtendS.o crtn.o)
      [ "$arch" = amd64 ] || { start=(crt1.o crti.o crtbeginT.o crtend.o crtn.o) && flags+=(-Crelocation-model=static); }
      for o in "${start[@]}"; do flags+=("-Clink-arg=$libs/$o"); done
      ;;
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
