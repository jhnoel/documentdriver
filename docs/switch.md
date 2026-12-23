# From the Go program to the Rust one

The program is the Rust one (`crates/`). The Go program it was ported from
(`cmd/`, `internal/`) was frozen on 2026-12-23 and then removed, with the
tools and tests that needed it. Commit `db990fbd` is the last one that holds
it.

The expected results of the recorded cases are the Rust program's own
(`crates/parity/README.md`); nothing compares the two any more.

## For users

The packages keep their names and what they need, and carry the licences of
what they contain. A plan the Go program took gives the same result, but for
what `docs/rust-port.md` lists and every change since it was frozen. Hashing
large media is slower (about 0.35 s for each 100 MB).

## For the maintainer

Install once on the Mac:

```sh
xcode-select --install     # Apple's linker, if it is not there
# rustup from https://rustup.rs; it installs the compiler that
# rust-toolchain.toml pins by itself
rustup target add wasm32-wasip1 x86_64-unknown-linux-musl aarch64-unknown-linux-musl
make hooks                 # the git hooks, once per clone
```

Go, Node 20 or later and `uv` are needed too: the tool that packs a release
is still Go. `cargo run -p sdkgen` generates the SDKs' modules and the skills.

| Command | What |
| --- | --- |
| `make build`, `make install` | `bin/documentdriver`; the program on `PATH` |
| `make check` | the quick gate |
| `make ci` | the whole gate; `git push` needs its pass |
| `make parity` | replays the recorded cases |
| `make fuzz` | looks for crashes, hangs and runaway memory |
| `make release`, `make ship` | on a Mac only (`RELEASING.md`, On the owner's Mac) |

## The Go code that is left

None of it is in the program, and none needs what was removed.

| Tool | For |
| --- | --- |
| `tools/release` | packs the wheels, npm packages and `SHA256SUMS` |
| `tools/word-smoke`, `tools/excel-smoke`, `tools/pptoracle` | open outputs in Office, by hand |
| `tools/unicodegen` | writes the Unicode tables of `gostd` |
| `eval/cmd/agentbench`, `eval/corpus/cmd/survey` | office tasks for agents; the manifest of the pptx corpus |
| `tools/repo`, `tools/internal` | what those share |

`make go-tools`, in `make ci`, checks them, but for the tests of
`agentbench`, which need the built program (`make build`, then
`go test ./eval/...`).

## What went with the Go program

These have no Rust equal yet:

- the laws of docx, xlsx and vsdx on their corpora (the crates have the pptx
  suite, `make corpus`);
- the generators of the tables of content types, schemas, presets and
  drawing order, and of the docx plan reference: the crates' tables and
  `docs/docx-plan.*` are edited by hand;
- the checks of the architecture rules, which `AGENTS.md` marks [review];
- the graders of `eval/tasks`, and the tool that made a full set of parity
  cases from the Go tests.

## Looking at the Go program

```sh
git worktree add ../documentdriver-go db990fbd
cd ../documentdriver-go && go build ./cmd/documentdriver
```

Its make targets (`make go-check`, `make go-corpus`) were in the Makefile of
`b317c589`; in that worktree:

```sh
git restore --source=b317c589 -- Makefile .golangci.yml eval/coverage
make tools go-check
```
