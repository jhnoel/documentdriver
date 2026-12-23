# Notices of what a Rust build contains

Every package that carries the program carries these files too: the wheels,
the native npm packages and `@documentdriver/wasm`. All get the same set,
though `musl` is only in the static Linux programs and the WebAssembly one,
`wasi-libc` only in the latter, and `libunwind` only in the former. The other
Linux programs use the system's glibc and libgcc; of glibc they contain only
its start-up code, whose sources permit linking it without conditions.

- `go/LICENSE`, from `crates/gostd/LICENSE-GO`: Go's licence, for the
  crate that follows Go's standard library.
- `rust/crates/`: the crates `Cargo.lock` takes from crates.io, each under
  the MIT licence, as the crate ships it.
- `rust/<version>/`: Rust's standard library, of the compiler in
  `rust-toolchain.toml`. `COPYRIGHT-library.html` and `Unicode-3.0.txt` are
  the compiler distribution's. The first leaves out some crates the library
  contains, its compiler support and the C libraries linked with it, so
  their licences are here as files of their own.

`tools/licenses.sh` writes `rust/`; do not edit it. `crates/release` and its
tests fail when a crate or the compiler has no notice here.

| Source | From | SHA-256 |
| --- | --- | --- |
| `rust-src` 1.97.0 | `static.rust-lang.org/dist/rust-src-1.97.0.tar.xz` | `f2530acd6b4da25a21151e3560d908b31f082edd6968f96d2682c8c2c15c66b7` |
| musl 1.2.5, the version Rust links | Ubuntu's source package `musl_1.2.5.orig.tar.gz` | `a9a118bbe84d8764da0ea0d28b3ab3fae8477fc7e4085d90102b8596fc7c75e4` |
| wasi-libc | Ubuntu's source package `wasi-libc_0.0~git20250726.3f7eb4c.orig.tar.xz` | `8809e165ae9f9198136b86d0394d579534ac93db115c1b76433660fa7401345d` |

Rust links the wasi-libc of wasi-sdk 33, which is newer than Ubuntu's; that
its licence files are the same was not checked. Of the parts `wasi-libc.txt`
lists, the musl part has musl's own notice (`musl.txt`), dlmalloc is in the
public domain, and `emmalloc` and `fts` are not in the program.
