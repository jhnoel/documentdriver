#!/usr/bin/env bash
# Fails when the Rust workspace depends on anything outside this list, or
# holds unsafe code.
# Adding a line is the maintainer's decision (docs/rust-port.md).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
allowed='adler2 2.0.1
miniz_oxide 0.9.1'
bad=0
# Every locked package with a source is external; path crates have none.
got="$(awk '/^\[\[package\]\]/{n=v=""} /^name = /{n=$3} /^version = /{v=$3} /^source = /{gsub(/"/,"",n); gsub(/"/,"",v); print n, v}' Cargo.lock | sort)"
if [ "$got" != "$allowed" ]; then
  echo "deps: the locked external packages differ from the allowed ones:" >&2
  diff <(echo "$allowed") <(echo "$got") >&2 || true
  bad=1
fi
if grep -E '^source = ' Cargo.lock | grep -v 'registry+https://github.com/rust-lang/crates.io-index'; then
  echo "deps: a package comes from outside crates.io" >&2; bad=1
fi
if compgen -G 'crates/*/build.rs' >/dev/null || grep -qE '^build *=' crates/*/Cargo.toml; then
  echo "deps: a crate has a build script" >&2; bad=1
fi
# No unsafe code, tests included: they are crates of their own, which the
# attribute in lib.rs and main.rs does not reach.
for f in crates/*/src/lib.rs crates/*/src/main.rs; do
  [ ! -f "$f" ] || grep -q '^#!\[forbid(unsafe_code)\]' "$f" || { echo "deps: $f does not forbid unsafe code" >&2; bad=1; }
done
if git grep -nE '\bunsafe[[:space:]]*(\{|fn\b|impl\b|trait\b|extern\b|\()' -- 'crates/*.rs'; then
  echo "deps: unsafe code" >&2; bad=1
fi
[ "$bad" = 0 ] && echo "deps: ok"
exit "$bad"
