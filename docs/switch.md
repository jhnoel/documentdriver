# From the Go program to the Rust one

The program is the Rust one (`crates/`): it alone is built, tested, released
and changed. The Go program it was ported from (`cmd/`, `internal/`) is
deprecated and frozen. `tools/frozen-go.txt` holds the state it is frozen
in, as the git trees of both directories. It gets no fixes and no features,
and nothing compares the two any more.

- A change of behaviour goes into `crates/` only.
- `tools/rust-check.sh frozen`, in `make ci` and the pre-commit hook, fails
  when a file of the Go program changes. Removing the trees passes.
- Only a merge of work that was finished in both programs before the freeze
  moves it: `git add` the merged trees, run `make freeze` and commit
  `tools/frozen-go.txt` with the merge.
- The expected results of the recorded cases are the Rust program's own
  (`crates/parity/README.md`).

## For users

The packages keep their names and what they need, and carry the licences of
what they contain. A plan the Go program took gives the same result, but for
what `docs/rust-port.md` lists and every change since the freeze. Hashing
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

Used by the gate or a release, without the Go program:

| Tool | For |
| --- | --- |
| `tools/release` | packs the wheels, npm packages and `SHA256SUMS`; `make ci` tests it |
| `tools/word-smoke`, `tools/excel-smoke`, `tools/pptoracle` | open outputs in Office, by hand |
| `tools/corpusdir`, `tools/unicodegen` | finds the corpora; writes the Unicode tables of `gostd` |
| `eval` | the evaluation harness |

Some of them, and `tools/parityrec` and `make conformance`, still use
packages or test files of the Go program, which is why its trees are here:
they go when nothing does. The tools that made the tables of content types,
schemas, presets and drawing order (`tools/ctypesgen`, `tools/vsdorder`,
`internal/ooxml/schema`, `internal/pptx/derive`) and the docx plan reference
(`tools/schemagen`) write Go or read Go types, so the crates' tables are
edited by hand until there is a generator for them.

## The Go program itself

To build, test or compare with it, check out the commit that froze it. Its
make targets (`make go-check`, `make go-corpus`) are in the Makefile of
`b317c589`, the last commit before the gate was Rust only:

```sh
git worktree add ../documentdriver-go "$(git log -1 --format=%h -- tools/frozen-go.txt)"
cd ../documentdriver-go
git restore --source=b317c589 -- Makefile .golangci.yml eval/coverage
make tools go-check
```
