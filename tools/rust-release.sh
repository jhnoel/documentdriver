#!/usr/bin/env bash
# Builds the Rust program for release, one file for each target:
# OUT/documentdriver-VERSION-OS-ARCH, as `cargo run -p release -- -programs OUT`
# takes them, and for Linux and the Mac the programs of one format beside it
# (OUT/docx-VERSION-OS-ARCH). It publishes nothing.
#
# Usage: tools/rust-release.sh VERSION OUT [target...]
#
#   linux-amd64, linux-arm64
#                  use the system's glibc, 2.17 or later
#   linux-amd64-musl, linux-arm64-musl
#                  static, with musl: for systems without glibc (Alpine)
#   windows-amd64  with the import libraries of Rust's rust-mingw component
#   wasip1-wasm    the WebAssembly build, by tools/build-wasm.sh
#   darwin-arm64   on a Mac only: it needs Apple's linker and SDK
#
# PROGRAMS in the environment names the programs to build, by default
# "documentdriver docx pptx xlsx vsdx".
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
  set -- linux-amd64 linux-arm64 linux-amd64-musl linux-arm64-musl windows-amd64 wasip1-wasm
  [ "$(uname -s)" != Darwin ] || set -- "$@" darwin-arm64
fi

programs="${PROGRAMS:-documentdriver docx pptx xlsx vsdx}"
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
mingw_version=1.100.1
mingw_sha256=57952de9d26e918229a67875aac81729e18932592af6c21a2de1224594da63a6
mingw() {
  local name="rust-mingw-$mingw_version-x86_64-pc-windows-gnu"
  local dir="$target/$name" file="$target/$name.tar.xz"
  grep -q "^channel = \"$mingw_version\"" rust-toolchain.toml || { echo "rust-release: rust-mingw is $mingw_version, not the pinned compiler's" >&2; return 1; }
  [ -f "$file" ] || { curl -fsSL -o "$file.part" "https://static.rust-lang.org/dist/$name.tar.xz" && mv "$file.part" "$file"; }
  echo "$mingw_sha256  $file" | sha256 >&2 || { echo "rust-release: $file is not the pinned one" >&2; return 1; }
  [ -d "$dir" ] || tar -xf "$file" -C "$target"
  echo "$dir/rust-mingw/lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained"
}

# Unpacks, below the target directory, what a program that uses the system's
# glibc is linked with for ARCH: the libraries and start files of glibc 2.17,
# as conda-forge packs them from CentOS 7, and Ubuntu 20.04's libgcc_s. The
# linker reads the libraries' symbols; of their code only the start files and
# a few functions of libc_nonshared.a reach the program.
# Prints the directory.
glibc() {
  local arch="$1" cpu sysroot sysroot_sha256 base gcc_sha256 from l
  local dir="$target/glibc-2.17-$arch"
  case "$arch" in
    amd64)
      cpu=x86_64 sysroot=sysroot_linux-64-2.17-h4a8ded7_13.tar.bz2 base=https://archive.ubuntu.com/ubuntu
      sysroot_sha256=f09f2fea4b571dcd225f1e35bd3c851e809cd4c2f5f151438133969ab28478e5
      gcc_sha256=4aa7b9c9f3225df65a750ae0ff5c890fc6108c82a609b3c5abd45d211838bf3c
      ;;
    arm64)
      cpu=aarch64 sysroot=sysroot_linux-aarch64-2.17-h43d7e78_13.tar.bz2 base=https://ports.ubuntu.com/ubuntu-ports
      sysroot_sha256=932f7f8947c206ad4707a18c3bebbe217efdef67fd2cf9e0e94f5ccf0edeee38
      gcc_sha256=9638c0a04a540175e34314f51bc3c5709859c6f7690cb16f2deccbf8f5f1ecc6
      ;;
  esac
  rm -rf "$dir/lib"
  mkdir -p "$dir/lib"
  fetch "https://conda.anaconda.org/conda-forge/noarch/$sysroot" "$sysroot_sha256" "$dir" || return 1
  from="$cpu-conda-linux-gnu/sysroot"
  tar -xjf "$dir/$sysroot" -C "$dir" "$from/usr/lib64/"{Scrt1.o,crti.o,crtn.o,libc_nonshared.a} \
    "$from/lib64/"{libc,libm,libpthread,libdl,librt,libutil}-2.17.so || return 1
  mv "$dir/$from/usr/lib64/"* "$dir/lib/" && mv "$dir/$from/lib64/libc-2.17.so" "$dir/lib/libc.so.6" || return 1
  for l in libm libpthread libdl librt libutil; do mv "$dir/$from/lib64/$l-2.17.so" "$dir/lib/$l.so" || return 1; done
  rm -r "${dir:?}/$cpu-conda-linux-gnu"
  echo "GROUP(libc.so.6 libc_nonshared.a)" >"$dir/lib/libc.so"
  deb "$base/pool/main/g/gcc-10/libgcc-s1_10.5.0-1ubuntu1~20.04_$arch.deb" "$gcc_sha256" "$dir" "./lib/$cpu-linux-gnu/" libgcc_s.so.1 || return 1
  mv "$dir/lib/libgcc_s.so.1" "$dir/lib/libgcc_s.so"
  echo "$dir/lib"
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
        rm -rf "$dir/data"
        mkdir "$dir/data"
        dd if="$file" bs="$at" skip=1 2>/dev/null | tar -xJf - -C "$dir/data" "${members[@]}" || return 1
        mv "$dir/data/$from"* "$dir/lib/" && rm -r "$dir/data"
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
    linux-amd64-musl) triple=x86_64-unknown-linux-musl ;;
    linux-arm64-musl) triple=aarch64-unknown-linux-musl ;;
    linux-amd64 | linux-arm64)
      case "$t" in
        linux-amd64) triple=x86_64-unknown-linux-gnu loader=/lib64/ld-linux-x86-64.so.2 ;;
        linux-arm64) triple=aarch64-unknown-linux-gnu loader=/lib/ld-linux-aarch64.so.1 ;;
      esac
      libs="$(glibc "${t#linux-}")"
      # What a C compiler adds by itself.
      flags+=("-Lnative=$libs" "-Clink-arg=-dynamic-linker=$loader")
      for o in Scrt1.o crti.o crtn.o; do flags+=("-Clink-arg=$libs/$o"); done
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
  for program in $programs; do
    case "$program" in
      documentdriver) features=() ;;
      docx | pptx | xlsx | vsdx)
        [ "$t" != windows-amd64 ] || continue
        features=(--no-default-features --features "single,$program")
        ;;
      *) echo "rust-release: no program $program" >&2; exit 2 ;;
    esac
    CARGO_TARGET_DIR="$target/rust-release" DOCUMENTDRIVER_VERSION="$version" CARGO_ENCODED_RUSTFLAGS="$(encode "${flags[@]}" "${remap[@]}")" \
      cargo build --release --locked -q -p documentdriver ${features[@]+"${features[@]}"} --target "$triple"
    cp "$target/rust-release/$triple/release/$made" "$out/$program-$version-$t$suffix"
  done
done
