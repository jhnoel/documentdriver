#!/usr/bin/env bash
# Writes packaging/licenses, the notices of what a Rust build of the
# program contains besides this repository's code. Run it when Cargo.lock
# gets another crate or version, or rust-toolchain.toml another compiler;
# crates/release refuses a release until then. packaging/licenses/README.md
# says where the sources come from.
#
#   tools/licenses.sh RUST-SRC MUSL WASI-LIBC
#
# The arguments are directories: the unpacked rust-src component of the
# pinned compiler, and the unpacked sources of the C libraries.

set -euo pipefail
[ $# -eq 3 ] || { echo "usage: tools/licenses.sh RUST-SRC MUSL WASI-LIBC" >&2; exit 2; }
src="$(cd "$1" && pwd)/rust-src/lib/rustlib/src/rust" musl="$(cd "$2" && pwd)" wasi="$(cd "$3" && pwd)"
cd "$(dirname "$0")/.."

version="$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)"
docs="$(rustc --print sysroot)/share/doc/rust"
out=packaging/licenses/rust
rm -rf "$out" && mkdir -p "$out/crates" "$out/$version"

# mit copies the MIT licence of the crate in directory $1 to $2.
mit() {
  local f
  for f in LICENSE-MIT LICENSE-MIT.md LICENSE; do
    [ ! -f "$1/$f" ] || { cp "$1/$f" "$2"; return; }
  done
  echo "licenses: no MIT licence in $1" >&2
  return 1
}

cargo fetch --locked --quiet
awk '/^\[\[package\]\]/{n=v=""} /^name = /{n=$3} /^version = /{v=$3} /^source = /{gsub(/"/,"",n); gsub(/"/,"",v); print n "-" v}' Cargo.lock |
  while read -r crate; do
    mit "$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"$crate")" "$out/crates/$crate.txt"
  done

to="$out/$version"
cp "$docs/COPYRIGHT-library.html" "$to/"
# The crates in the standard library that its own notice leaves out.
for crate in "$src"/library/vendor/*/; do
  name="$(basename "$crate")"
  grep -qF "📦 $name<" "$docs/COPYRIGHT-library.html" || mit "$crate" "$to/$name.txt"
done
cp "$docs/licenses/Unicode-3.0.txt" "$to/"
cp "$src/library/compiler-builtins/LICENSE.txt" "$to/compiler-builtins.txt"
cp "$src/src/llvm-project/libunwind/LICENSE.TXT" "$to/libunwind.txt"
cp "$musl/COPYRIGHT" "$to/musl.txt"
cp "$wasi/LICENSE" "$to/wasi-libc.txt"
cp "$wasi/LICENSE-MIT" "$to/wasi-libc-MIT.txt"
cp "$wasi/libc-bottom-half/cloudlibc/LICENSE" "$to/wasi-libc-cloudlibc.txt"
chmod -R u=rwX,go=rX "$out"
