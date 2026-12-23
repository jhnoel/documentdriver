# The Rust program under the Python and Node SDKs

Status: exploration, 2026-12-22. The owner has accepted `crates/sdkgen` and
one static program per processor for Linux, linked with glibc; both take effect when the
Rust program is released. Until then the Go generators stay, and both must
give the same files. The program in `crates/` is the one `tools/release` packages now; it gives the same output. The
WebAssembly side of the JavaScript SDK is looked at elsewhere.

## Recommendation

1. **Keep one process per call.** Swapping the program is most of the gain:
   the bare program takes under half of Go's time on small documents and
   about half on longer ones, with no SDK change. Both SDKs' tests pass on it.
2. **Generate both SDKs with `crates/sdkgen`** at switch-over. It reproduces
   the 21 generated files byte for byte and leaves the contract alone.
3. **Before switch-over, stop `apply` hashing the same bytes repeatedly.** With
   large pictures the Rust program is now slower than Go, and this is why.
4. **Ship one static binary per processor on Linux, with glibc in it.** It serves
   glibc and musl systems, as the Go one does, and the packages keep their
   shape. One with musl is slower, on some reads slower than Go (section 5).
5. **Build no worker and no in-process module.** The one case for more is a
   Node or old Python host that holds a lot of memory (section 3).

## How it was measured

Linux x86-64, 4 cores, Node 22, Python 3.13 unless named. Medians, in
milliseconds, one call at a time on an idle machine. Documents: *small*, one
paragraph, 3 KB; *medium*, 3,000 paragraphs, 77 KB; *long*, 20,000 paragraphs,
494 KB; *picture*, the small one plus a stored 20 MiB image. `apply` sets the
title. The scripts and the worker were experiments and are not kept; they are
in commit `b4bbf16b`, in `eval/sdkbench` and `crates/sdkworker`.
Medium timings vary by about 15% between runs, so smaller differences there
mean nothing. Times marked † are from before the faster SHA-256 in `gostd`.

## 1. Generators

| Option | Shipped program | For | Against |
|---|---|---|---|
| **A Rust tool over the tables** (built: `crates/sdkgen`) | unchanged | reads what help and the decoders read; no format between the two | the tool must build the format crates |
| The program describes itself as JSON | a new command, or a hidden one | anyone can generate from it | a visible command changes `docs/contract.md`, and its JSON is then a promise |
| Keep the Go generators | unchanged | no work | keeps the Go tables alive only for this, and they drift |

`cargo run -p sdkgen` writes the files, `-- --check` compares them, and
`-- --json` prints the tables, so the second option's use is there without a
command. 1,864 lines against 2,581 in Go, tests left out of both. The check
runs as a cargo test and as a step of `tools/rust-check.sh`, and it failed as it should when a file was altered.
A second test holds the plan-wide settings to the four plan decoders.
Not ported: the Go generators' other unit tests.

## 2. Where the time of a call goes

Python, scratch files on a disk:

| Phase | small read | small apply | medium read | picture open | picture read | picture apply |
|---|---:|---:|---:|---:|---:|---:|
| **whole call** | **3.5** | **6.9** | **30.5** | **19.3** | **152** | **558** |
| waiting for the program | 2.6 | 5.6 | 28.4 | – | 151 | 533 |
| starting it (caller blocked) | 0.23 | 0.26 | 0.32 | – | 0.33 | 0.33 |
| make and remove directories | 0.40 | 0.58 | 0.54 | 1.0 | 0.7 | 5.2 |
| copy and hash in; hash the output | – | 0.02 | – | 18.1 | – | 16.5 |
| read output, parse JSON | 0.12 | 0.13 | 0.71 | – | 0.24 | 0.24 |

Node, `docx.read` from bytes: small 4.4 (bare process 3.8), medium 31.0
(30.8), picture 154 (149, plus 5.9 to write the file; `sha256` of the bytes,
where it is asked for, 18.9). So the SDKs themselves cost under 1 ms unless
the file is large.

The programs alone, started from Python:

| | `--version` | small read | small apply | medium read | medium apply | long read | picture read | picture apply |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Go | 5.3 | 6.6 | 18.5 | 55 | 153 | 332 | **129** | **491** |
| Rust | 2.0 | 2.9 | 6.8 | 28 | 84 | 190 | 146 | 535 |

**Hashing is the picture's cost.** Go uses the processor's SHA
instructions; safe Rust without a new crate cannot, and does about 0.3 GB/s.
A read of the picture document hashes 42 MB, an apply 126 MB, six times the
file. Counted in the program, that was 146 of 178 ms and 530 of 640 ms†.

What can shrink, none of it changing the public API:

| Change | Gain | Cost |
|---|---|---|
| Hash the input once in `docx apply`. It is hashed in `docx_cli::run_apply` and again in `docx_apply::run`; a plan with a `base` adds a third pass in `check_base` | about 60 ms per pass per 20 MB | small; output unchanged |
| Hash the output while it is written rather than reading it back, and keep a picture's digest from input to output | about 60 ms each per 20 MB | moderate; output unchanged |
| Static, non-PIE Linux build | 0.8 per call† | none: section 5 does it anyway |
| Python and Node default scratch on `/dev/shm` | small read 3.5 → 2.9, small apply 6.9 → 4.8 | documents in memory; containers often give it 64 MB. The `scratch` setting already allows it, so document it rather than change the default |
| Skip the disk sync of an output only the SDK will read | part of the row above | a hidden flag |
| The SDK passes the hash it already has | one pass, about 60 ms per 20 MB | the program would report a hash it did not take. Not advised |
| Document on stdin, output on stdout | at most the 0.4–0.6 of directories | the package reader needs a seekable file, so memory instead; pictures and fragments need a directory anyway. Not advised |

With the first two rows an apply would hash about three times the file, not
six. By the rate above that is near 370 ms for the picture document, below
Go; an estimate, not measured.

## 3. A long-lived worker

The experiment answered command lines over pipes. "Ahead" is a fresh process started before the call.

| | process | ahead | worker | worker, one thread |
|---|---:|---:|---:|---:|
| small read | 2.9 | 0.7 | 0.7 | 0.3 |
| small apply | 5.7 | 3.2 | 3.2 | 2.7 |
| medium read | 30 | 30 | 27 | 22 |
| medium apply | 93 | 79 | 89 | 77 |
| picture read | 150 | 142 | 130 | 123 |
| picture apply | 523 | 528 | 479 | 498 |

**Memory grows and does not come back**, because the crates keep a
document's nodes and text for the life of the process: 13 to 130 KB for each
small call, 0.6 to 2 MB for each medium one. 200 medium reads left a worker
at 242 MB (166 MB on one thread)†. Speed did not fall over 3,000 calls. A
worker would have to be replaced every so many calls.

**The decision to have none still holds.** 2 to 3 ms per call is what
remains, less than it was with Go, for restart rules, memory limits, and a
timeout that takes other calls down. A process started ahead gives most of
the same without growth, but holds an idle process and guesses the next call.

**The exception is a host with much memory.** Node copies its own memory
map to start a process, with the event loop stopped, and so does Python before
3.10:

| Host | small read | host blocked per start |
|---|---:|---:|
| Node, 46 MB | 4.4 | 1.3 |
| Node, 1.1 GB | 25.2 | 19.6 |
| Python 3.8, 1 GB | – | 22–23† |
| Python 3.13, 1 GB | – | 0.25† |
| Node, 1.1 GB, through a *launcher* | 2.6 | not measured apart |

The launcher is a small process that starts the
program once for each request. It keeps what matters of today's design: a
process per call, so no growth, and a call can be killed. It would be one
opt-in setting and a few hundred lines, but it is state between calls, which
the owner ruled out for the JavaScript SDK. An application can get the same by
calling the SDK from a small child process of its own. Suggest documenting
that, and building the launcher only when a user meets the problem.

## 4. In process (PyO3, C API, napi): not built

A call inside the host would save, over a process, the same 2 to 3 ms the
worker shows on a small document and nothing that matters on a larger one;
over the worker, at most its 0.3 ms. Against that: a stack overflow, an abort or
running out of memory takes the host down, where today it is an exception; a
call cannot be stopped, so `timeout` could not be kept; each call needs a
thread with the program's 256 MB stack reservation; and the memory section 3
measured would stay in the host for its lifetime, unless the crates gave up
keeping nodes and text, which is a redesign of the tree. It needs `unsafe`
and new crates, both ruled out. And one Linux file per processor becomes
separate glibc and musl builds, for Python and for Node. Not worth it.

## 5. Shipping

`tools/rust-release.sh VERSION OUT` builds the programs, and
`go run ./tools/release -version VERSION -programs OUT` puts them in the wheels
and npm packages. Neither publishes anything. `make release` does both on a
Mac; `-programs` is for programs built on several machines.

| Target | Go, MB (compressed) | Rust, MB (compressed) | Linked with | Built twice, same bytes | Run here | Needs another machine |
|---|---:|---:|---|---|---|---|
| Linux x86-64 | 25.1 (10.5) | 28.4 (12.1) | `rust-lld` and Ubuntu 20.04's static glibc | yes | yes: all parity cases, wheel and npm packages installed and used | no |
| Linux arm64 | 23.2 (9.7) | 24.1 (11.3) | the same | yes | under emulation: all parity cases | a run and a timing on arm64 |
| macOS arm64 | 23.7 (9.9) | 24.1 (11.0) | here only with a hand-written library stub | no | no | **a Mac, to build and to run** |
| Windows x86-64 | not released | 26.7 (11.8) | `rust-lld` and Rust's `rust-mingw` libraries | yes | under Wine 9 | **Windows, to run** |
| WebAssembly | | 21.3 (8.1) | Rust's own linker | yes | in Node: `rust-check.sh wasm`, npm package used | no |

Compressed is DEFLATE, which is nearly all of a wheel or npm package. The
packages grow by about 1.6 MB; 6.6 MB of the program is fonts. Nothing but the
pinned Rust toolchain and the pinned files the script fetches is needed for the
targets built here: `rust-toolchain.toml`
names compiler 1.97.0, whose pinned and unpinned builds are the same file.

**macOS.** The script builds this target on a Mac only, with Apple's linker. The
file it makes goes into the `-programs` directory beside the others. Linking it
on Linux worked with undefined symbols left to the loader, and `rust-lld` put in
the ad-hoc signature arm64 needs; that shows the size, not that it runs.
Notarising, if wanted, needs the owner's Apple account.

### Windows

**Why it did not link.** Rust's Windows target needs import libraries (`kernel32`,
`msvcrt`, `gcc_eh` and others) and a start-up object. `rustup` ships the object,
but puts the libraries only on a Windows machine. Rust publishes them for
everyone as the component `rust-mingw`, with the compiler and under the
same release manifest. The script fetches that one archive and checks its sha256.
Nothing in it is run. The program needs only DLLs that are part of Windows.

**What works, under Wine 9**: 1,496 of the 1,538 parity cases, with two fixes that
are written and tested there but not in the program, because Windows is not a
release target. The history has them as commits `7501079e` and `33e4146b`.

- **`apply` without `-o`** fails without the first: "access denied". The program
  renames the new file over its input while it still has that open. The Go
  program fails on the same 63 parity cases. The fix closes the input just before
  the rename. It must still be tried on Windows itself, also on a network drive.
- **The last bit of a power** is the second. `f64::mul_add` uses MinGW's `fma` there,
  which is not correctly rounded, and `math::pow` is built on it: 21% of 100,000
  random powers differed. Colours are rounded and hide it; a Visio formula with
  `^` may not.

The other 42 cases end with the right exit code and differ only in the system's
words for a file error.

**The SDKs**, with Windows Python 3.13 and Node 22 under Wine: the JavaScript SDK's
31 main tests pass, and 36 of the 38 format and surface tests of the Python SDK. The
other two use a shell script in LibreOffice's place, as most tests of the two
runtimes do, so those say little here (58 of 69 pass in Python, 1 of 11 in
JavaScript). LibreOffice itself was not tried.

**What a Windows release would still take**, beside those fixes:

- `targets` in `tools/release`: `win_amd64` for the wheel, and `win32` with
  `x64` for npm, as a new optional dependency of `documentdriver`.
- `documentdriver.exe` as the file's name in both packages, and in Python's
  `binary()` and JavaScript's `findBinary()`, which look for `documentdriver`.
- `python -m documentdriver` returns 0 when the program fails: Windows has no
  real `exec`, so it must run the program and pass the code on.
- Stand-ins for the shell scripts in the tests, and a Windows machine to run them.
- A decision on code signing; an unsigned program may be stopped or warned about.

### Linux: glibc or musl

**What a glibc build asks of the user's system** is set by the build
machine, not by Rust, whose own floor is 2.17.

| Built against | Oldest glibc it starts on | Left out, for example |
|---|---|---|
| Ubuntu 24.04 (glibc 2.39), as `cargo build` does here | 2.39 | Debian 12, Ubuntu 22.04, RHEL 9 |
| glibc 2.27 files, x86-64 and arm64 | 2.25 | CentOS 7, Ubuntu 16.04 |
| musl, static | none | nothing |

The 2.39 comes from two optional functions of the standard library; the
loader refuses the program all the same. The next steps down are 2.34
(threads were moved into `libc`) and 2.33 (`stat64`).

**Lowering it needs no new tool.** `rust-lld`, which comes with the
compiler, linked both processors' programs against files taken from Ubuntu
18.04's `libc6`, `libc6-dev` and `libgcc1` packages, unpacked and not
installed. That is a new input, three packages per processor to pin by sha256,
but nothing of it runs in the build. The x86-64 program ran on glibc 2.27's
own loader; the present build is refused there.

**Packages.** A wheel with the glibc program may only say
`manylinux_2_25_x86_64` or `_aarch64` (pip 20.3 or later), and a second wheel
with the musl one says `musllinux_1_1_*`: four Linux wheels, not two. On npm it
is two packages per processor with `"libc": ["glibc"]` and `["musl"]`. npm obeys
that from 9.6.3 (Node 18.17); an older one installs both, so the package must
choose at run time. A static program keeps today's two wheels
(`manylinux2014` with `musllinux_1_1`) and two npm packages.

**Where the musl time goes: copying, not the allocator.** `docx read`, whole
time in ms, and the most memory held in MB:

| Build, x86-64 | small | medium | long | long, MB |
|---|---:|---:|---:|---:|
| glibc 2.27 files, dynamic | 3.7 | 30 | 202 | 39 |
| glibc 2.39, static | 2.9 | 28 | 198 | 37 |
| musl, static | 2.8 | 40 | 257 | 30 |
| musl with a better `memcpy` (experiment) | 2.7 | 33 | 219 | 30 |
| Go | 8.8 | 61 | 341 | 55 |

- Samples of the long read put 48 ms in musl's `memcpy` and `memmove`, and 7 ms
  in glibc's. musl's is a plain `rep movsq`, slow to start, and most of
  our copies are a few bytes long.
- Replacing only `memcpy`, in a build outside the repository, won back 37 of
  the 59 ms. Replacing the allocator with one that never frees won
  nothing on the long read (264 against 263), and 4 of 44 ms on the medium.
  musl's allocator takes about 10 ms more than glibc's in the samples; that
  is the smaller part.
- That `memcpy` needs `unsafe`, so it cannot ship. What safe code can do is
  copy less often. In a medium read, seven callers make 90% of 164,000
  copies: `String::write_str` (formatting) 26%, `realloc` 17%, `css_string`
  15%, the JSON `write_string` 11%, `render_filtered` 9%, `render_parts` 7%,
  `digits_of` 6%. Reserving room first and pushing text directly would remove
  some; not tried.
- musl's arm64 `memcpy` is a different, longer one (396 bytes of code), so arm64
  should lose less. That is a guess: there was no arm64 machine, and emulation cannot time it.

| Option | For | Against |
|---|---|---|
| One static musl file | no floor, today's packages, least memory, rustup's files only | slower than glibc on longer x86-64 documents, and than Go on some reads |
| glibc and musl files | fast where most users are | twice the Linux packages, a floor, pinned system files, a choice at run time for old npm |
| **One static glibc file** | fast, no floor, today's packages | two pinned packages per processor, the LGPL's duties |

**Decision of the owner: one static glibc file per processor.** Time against the Go
program, x86-64, 5 rounds (below 1 is faster):

| | musl | static glibc |
|---|---:|---:|
| `xlsx read`, summary, many sheets | 1.35 | 0.67 |
| `xlsx read`, summary, one sheet | 1.17 | 0.64 |
| `pptx read`, list of shapes | 1.19 | 0.63 |
| `docx read`, long | 0.82 | 0.56 |

Files with much media are slower than with Go in both, as Rust's SHA-256 is
plain software. Peak memory is 8 to 18% above musl's.

All 1,538 parity cases pass on the x86-64 musl, glibc 2.27 and static glibc
programs.

### The static glibc file

It is what `tools/rust-release.sh` builds for `linux-amd64` and `linux-arm64`, and
what a release packs. The musl one is still there as `linux-amd64-musl` and
`linux-arm64-musl`, for comparing or going back; no release takes it.

**What it is linked with**: glibc 2.31-0ubuntu9.18 and the unwinder of gcc
9.4.0-1ubuntu1~20.04.2, from Ubuntu 20.04's packages `libc6-dev` and `libgcc-9-dev`.
The script downloads them (5 MB for x86-64, 3 MB for arm64), checks their sha256 and
takes 13 files. Nothing in them is run, and `rust-lld` links, so neither the build
machine's libc nor a C compiler matters.

| | musl | static glibc |
|---|---:|---:|
| x86-64, MB | 27.5 | 28.4 |
| arm64, MB | 23.5 | 24.1 |
| `docx read`, small, ms | 2.6 | 2.7 |
| medium | 45 | 32 |
| long | 290 | 219 |
| long, most memory, MB | 29 | 38 |

- **Checked**: all 1,538 parity cases on both processors (arm64 under emulation); two
  builds from different directories, one with a space, are the same bytes; no
  private path; `docx` read, create and validate in a root with nothing but the
  program, `/dev/urandom` and `/tmp`. The musl file needs `/dev/urandom` too.
- **Not checked**: Alpine itself, whose download the build environment does not allow.
  The bare root asks for more, as the file uses nothing of the system's libc. Also a
  build on a Mac, and the speed on arm64.
- **Shared files**: in a trace of the x86-64 program's commands, `render` and
  `--recalc` among them, it opened no name service, locale or character set file.
- **arm64 loads at a fixed address**: Ubuntu 20.04 has no start file for a static
  arm64 program that does not. The address space is less random, a small loss of
  hardening. A later glibc has the file, but its packages need `zstd` to unpack, and
  are still replaced in the archive by updates.
- **Security fixes**: Ubuntu 20.04 gets no more public updates. That keeps the files in
  place, but a flaw found in glibc from now on means moving to another version.

**Licences** (`packaging/licenses/linux`, in every wheel and npm package):

- glibc is LGPL-2.1-or-later. Its start files `rcrt1.o`, `crt1.o`, `crti.o` and
  `crtn.o` have an exception that allows linking them without conditions.
- `libgcc.a`, `libgcc_eh.a`, `crtbegin*.o` and `crtend*.o` are GPL-3.0-or-later with
  the GCC Runtime Library Exception 3.1, which leaves the program's own licence
  alone.
- The LGPL asks for more than a notice. `NOTICE.md` names glibc and says how
  to link the program with another one, which the public sources allow. The source
  of that glibc is part of a release: `tools/release` refuses to build one without
  it. It must be published beside the programs.
- No lawyer has read this. One should before the first release.

### At switch-over

- Done: `tools/release` compiles the Rust program. A release needs a Mac, or
  the file from one.
- Done: no program names a directory of its builder. The builds replace such
  paths, also ones with a space, `tools/release` refuses a program that has one,
  and `rust-check.sh repro` builds with two cargo homes.
- It still reads the format and command names, and the generated files it
  requires, from the Go packages. They must come from the Rust tables, for
  example from `sdkgen -- --json`, before the Go program goes.
- **Licences.** The packages carry the repository's licence and the fonts'. The
  notices of what the Rust programs hold are packed too
  (`packaging/licenses`, `crates/gostd/LICENSE-GO`), but not MinGW's: that
  is for when Windows becomes a target.
- Archive writing can stay in Go. `gostd` has Go's DEFLATE, so a port could
  give identical archives, but nothing asks for it.
- Two Python tests, `test_timeout` and `test_run_failures`, expect a 1 ms
  limit to expire. The Rust program sometimes finishes first (1 of 15 idle
  runs). They need a slow stand-in program.

## 6. What else Rust makes easy

- **Result types.** Most results are structs with `derive(ToJson)`: `docx`
  apply, create, diff, validate and xml, plan results, all of `xlsx`, most of
  `vsdx`. The derive in `godrive` could also give each struct's shape to
  `sdkgen`, for `TypedDict`s and TypeScript interfaces. `docx read` and the
  `pptx` reads are built by hand and need declared shapes with a test. Types
  must allow further keys, since the contract does. This also reverses a
  decision of `docs/python-sdk-design.md` (no result types).
- **Typed `fill` and `line`.** Their decoders already state the fields:
  "none" or a colour; "none" or `w`, `color`, `dash`, `cap`, `head`, `tail`.
  The derive could emit that for `sdkgen`. It must not go into the help
  table, as that would change what `help` prints.
- **The other facts no table states**, such as the words `--overlay` takes
  and whether a number is whole, can be fields only `sdkgen` reads.

Typed `fill` and `line` are the best first step: small, and seen by every user of
`pptx` plans. It adds to the SDKs' public types, so it is the owner's choice.

## Not tested

The macOS program was built but never run. The arm64 ones ran only under
emulation and the Windows one only under Wine, so nothing is known of their
speed. There is no measurement on a slow disk or with many calls at once, and
only `docx` was timed. Memory growth was measured on `docx read` and short runs
of `apply`. The savings in hashing are estimates.
