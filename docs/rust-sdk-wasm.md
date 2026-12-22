# The Rust program as the SDK's WebAssembly build

Status: findings and a recommendation, 2026-12-22; the owner decides. Go is
still what is released. The native side of the SDKs is a separate question.

## Recommendation

1. When the Rust port is released, build `@documentdriver/wasm` from it,
   with the `wasm` profile and the fonts in files of their own. The
   download falls from 11.1 to 3.5 MB (gzip), a small read from about 30 to
   2 ms, a large one to about a sixth, and peak memory to a fifth.
2. Keep one instance per call. With the fonts out of the program a new
   instance costs about 1 ms, too little to give up statelessness for.
3. Offer builds of one format (1.0 to 1.6 MB gzip) only if someone has a
   page that needs it: they cost a package each.

What is left to do for 1: the SDK must fetch the fonts for `vsdx` calls
and pass them as files (3.3 MB gzip or 2.1 brotli more, once, and only there), and
`tools/release` must build and pack both.

## 1. The SDK's tests

All 65 pass with the Rust build, and still with Go's. Of the 1,494
committed parity cases, 1,493 pass in WebAssembly; the other needs an
environment variable the SDK does not pass on. Every fix is on the Rust
side, because `lib/wasi.js` was right each time:

| Symptom | Cause | Fix |
| --- | --- | --- |
| `cannot write /doc/out` | WASI has no permissions, and setting them fails | `opc` skips it there, as Go does |
| `logo.png` not found | WASI starts a program in the root | the program enters `$PWD`, as Go's runtime does |
| `unreachable` | `std::env::temp_dir` panics on WASI | `gostd::os::temp_dir`, used in all places |
| a panic is a trap without words | WASI does not unwind | a hook exits with code 2 after the message |

Documents nested to the parsers' limits give the native program's results
on V8's default stack (984 KB), and down to 300 KB.

## 2. Size and speed

The Rust build is 23.8 MB: 13.2 code, 8.1 data and 2.5 function names. Of
the data, 6.3 MB are the fonts that only `vsdx` uses. A new instance copies
all data, so the fonts were also most of the time of a small call (4.6 of
6 ms). Panics already abort on this target.

| Build | MB | gzip -9 | brotli 11 | Compile | First call | Read small | Read large | Edit large |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Go | 39.5 | 11.1 | 7.5 | 64 | 185 | 31 | 783 | 2153 |
| Rust, release profile | 23.8 | 8.5 | 5.3 | 44 | 57 | 8.2 | 152 | 313 |
| stripped | 21.3 | 8.1 | 5.0 | 39 | 39 | 6.7 | 122 | 252 |
| and fat LTO, one codegen unit | 19.7 | 7.9 | 5.1 | 31 | 36 | 5.5 | 110 | 246 |
| and opt-level 2 | 19.0 | 7.7 | 4.9 | 32 | 35 | 5.4 | 119 | 248 |
| and opt-level s | 16.1 | 6.8 | 4.5 | 25 | 30 | 5.3 | 141 | 304 |
| and opt-level z | 14.7 | 6.3 | 4.2 | 25 | 30 | 7.9 | 211 | 453 |
| stripped, fonts outside | 14.6 | 4.9 | 2.9 | 36 | 37 | 2.2 | 108 | 229 |
| **`wasm` profile, fonts outside** | **9.4** | **3.5** | **2.3** | 20 | 28 | 2.0 | 137 | 336 |
| docx alone, `wasm` profile | 4.3 | 1.6 | 1.1 | 9 | 24 | 1.7 | 132 | 291 |
| pptx alone | 2.7 | 1.0 | 0.75 | 6 | | | | |
| xlsx alone | 3.1 | 1.2 | 0.83 | 8 | | | | |
| vsdx alone, fonts outside | 3.0 | 1.2 | 0.84 | 8 | | | | |

Times are milliseconds in Node 22. Four single formats are together 3.5 MB
in brotli against 2.3 for the build of all: worth it for one or two.
Opt-level s costs about a quarter on large documents, z about 80%. No gain:
`panic=abort` (2 KB), overflow checks off (1%, and different
behaviour), SIMD (same times), `wasm-opt -O3` (4% in gzip, none in brotli).

Chromium 159, headless, on a page; in a Web Worker the times are alike:

| Build | Compile (streaming) | First call | Read small | Read large | Edit large |
| --- | --- | --- | --- | --- | --- |
| Go | 126 | 227 | 24 | 721 | 1749 |
| Rust, stripped | 89 | 37 | 8.5 | 193 | 369 |
| `wasm` profile, fonts outside | 61 | 32 | 2.2 | 122 | 248 |
| docx alone | 31 | 25 | 1.6 | 113 | 251 |

At 20 Mbit/s the brotli download is 3.0 s for Go and 0.9 s for the
recommended build. Peak memory of the large read: 79 MiB for Go, 15 for Rust.

How measured: Linux x64, 4 cores, medians; compile and first call in five
fresh processes or browsers, the rest over 3 to 60 calls in one, through
`lib/wasi.js`. The large document has 5,000 paragraphs (227 KB), the edit
inserts one with tracking. The same build differs by up to 40% between
runs, so read small differences as none. `packaging/js/bench/wasm.mjs`
measures any build again, with documents of its own.

## 3. One instance for many calls

The toolchain already exports `__main_void`, so a host can run `main`
again in the same instance with new arguments and files: no unsafe code and
no export of ours. `lib/wasi.js` can do this (third parameter of `execute`);
the package does not use it.

| | Fresh instance | Kept | Kept, memory restored from a clean copy |
| --- | --- | --- | --- |
| Read small, fonts inside | 5.9 ms | 0.75 ms | 2.8 ms |
| Read small, fonts outside | 2.2 ms | 0.8 ms | not measured |
| Read large | 114 ms | 128 ms (noise) | 138 ms (noise) |

- Memory grows by 8 KB with each small read and 2.3 MB with each large one.
  The parity cases, all through one instance of a test harness with the same
  method, passed as with fresh ones (1,493) and ended at 19 MiB. So a host can keep an instance until it passes a limit
  (64 MiB in the prototype) and then make a new one.
- Restoring a clean copy is worse. It needs the stack pointer exported,
  and works only while the memory has not grown, so the memory must start
  large (32 MiB here), and it costs more than a new instance without fonts.
- `main` used to end in an exit, which left 64 bytes of stack behind each
  time and broke the instance after some 16,000 calls. It now returns.

The gain is about 1.4 ms a call. Against it: a document's content stays in
memory after its call, and the SDK would hold state, which decision 1 of
`js-sdk-design.md` rules out. A host with thousands of small calls can do it
itself.

## 4. Bytes in, bytes out, without a file system

Exports of our own need `#[no_mangle]`, which `forbid(unsafe_code)`
refuses, so the command form is what there is. It is enough:

- A read makes 17 calls to WASI, whatever the document's size, and prints
  its result in one write. The file system costs no time, and
  `lib/wasi.js` is 4.7 KB compressed.
- Requests framed over stdin and stdout would need a layer in place of
  `std::fs` in every crate that opens a file. They would also not make a
  loop possible: a program that waits on stdin blocks its thread, and
  JavaScript cannot feed it from there. `__main_void` is that loop.
- wasm-bindgen would add crates and generated `unsafe` code, and is made for
  a target on which std has no files, so the layer above would be needed
  too. Not measured: 17 calls leave it nothing to win.

## 5. What Rust makes possible

- **Large documents in a page**: 0.1 to 0.2 s instead of 0.7 s, so many
  need no worker.
- **Edge platforms**: Cloudflare allows 64 MiB of code uncompressed, 128 MB
  of memory and one second to start. Go's build fits the first but its
  79 MiB for one document of 227 KB leaves little of the second. Not tried
  there.
- **Other hosts**: wasmtime 51 runs the program as it is. From Python, in a
  sandbox that sees one directory: small read 2.2 ms (a native process:
  4.7), large 220 ms (native: 135), same output. Compiling takes 4 s, once:
  the compiled file (27 MB) loads in 3 ms. One file could so serve platforms
  without a wheel, at the price of a dependency on wasmtime.
- **`timeout`**: still without effect on a page's own thread, because
  nothing can interrupt a running call there. In a worker the application
  can end the worker. wasmtime can stop a call: asked to at 20 ms, it did at 20.5.
  Untested idea: the parsers call `std::thread::yield_now` now and then,
  which is an import of WASI, and the SDK ends the call there once its time
  is up. `signal` cannot work that way, since no event is delivered during
  a call.
- **LibreOffice** stays out of reach: there are no processes.

## Prototypes on this branch

- `external-fonts`, a feature of `crates/documentdriver`: the program reads
  the fonts from `/fonts`, and a missing one ends it with a message. Off by
  default, as are builds of fewer formats (`--no-default-features
  --features docx`).
- `[profile.wasm]` in `Cargo.toml`:
  `cargo build --locked --profile wasm -p documentdriver --target wasm32-wasip1 --features external-fonts`
- The kept instance in `lib/wasi.js`, and the script that measures.

A build of one format answers a document of another with `internal` ("no
application for the recognised format"): before a release that needs an
answer of its own in the contract.

## Not tested

Firefox, Safari, Deno, Bun, a real edge platform, phones, and slow
networks. The page was measured through `lib/wasi.js`, not through the
whole package or a bundler. Workers for parallel calls were not measured.
