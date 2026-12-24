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
| `rust-src` 1.100.1 | `static.rust-lang.org/dist/rust-src-1.100.1.tar.xz` | `7fa2b6310c255785f6567c5745b38a7c75070703f777d0c8c53a867019b31128` |
| musl 1.2.5, the version Rust links | `musl.libc.org/releases/musl-1.2.5.tar.gz` | `a9a118bbe84d8764da0ea0d28b3ab3fae8477fc7e4085d90102b8596fc7c75e4` |
| wasi-libc | Ubuntu's source package `wasi-libc_0.0~git20250726.3f7eb4c.orig.tar.xz` | `8809e165ae9f9198136b86d0394d579534ac93db115c1b76433660fa7401345d` |

Rust links the wasi-libc of wasi-sdk 34 (commit `2e6fb9d8ee0c`), which is newer
than Ubuntu's; its three licence files are the same. Of the parts `wasi-libc.txt`
lists, the musl part has musl's own notice (`musl.txt`), dlmalloc is in the
public domain, and `emmalloc` and `fts` are not in the program.
